//! The Mac shell: shows a Rattle app's [`View`](rattlekit::View) as real
//! AppKit controls, and passes what the user does back to the app.
//!
//! This is ordinary, trusted Rust. It owns every AppKit object and calls the
//! app; the app never calls it. Main thread only.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;

use objc2::rc::Retained;
use objc2::{MainThreadMarker, MainThreadOnly, sel};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSBackingStoreType, NSMenu, NSMenuItem, NSWindow, NSWindowStyleMask,
};
use objc2_foundation::{NSPoint, NSProcessInfo, NSRect, NSSize, NSString};
use rattlekit::{App, Difference, Event, Node, View, difference};

pub mod checks;
mod views;

use views::Native;

/// A window's title and first size, in points.
pub struct Window<'a> {
    pub title: &'a str,
    pub width: f64,
    pub height: f64,
}

/// The app behind its boundary, whatever its type.
trait Core {
    fn update(&mut self, event: Event);
    fn view(&self) -> View;
    fn cell(&self, table: u32, row: usize, column: usize) -> String;
}

impl<A: App> Core for A {
    fn update(&mut self, event: Event) {
        App::update(self, event);
    }

    fn view(&self) -> View {
        App::view(self)
    }

    fn cell(&self, table: u32, row: usize, column: usize) -> String {
        App::cell(self, table, row, column)
    }
}

/// One window showing one app.
pub(crate) struct Shell {
    core: RefCell<Box<dyn Core>>,
    window: Retained<NSWindow>,
    shown: RefCell<View>,
    natives: RefCell<Vec<Native>>,
    waiting: RefCell<VecDeque<Event>>,
    draining: Cell<bool>,
    rebuilds: Cell<usize>,
}

thread_local! {
    static SHELL: RefCell<Option<Rc<Shell>>> = const { RefCell::new(None) };
}

pub(crate) fn shell() -> Option<Rc<Shell>> {
    // Not there while the process exits, when AppKit may still call.
    SHELL.try_with(|s| s.borrow().clone()).ok().flatten()
}

/// Passes an event to the app and shows what changed. An event that comes
/// while another is handled (AppKit calls back as its views change) waits.
pub(crate) fn send(event: Event) {
    let Some(shell) = shell() else { return };
    shell.waiting.borrow_mut().push_back(event);
    if shell.draining.replace(true) {
        return;
    }
    loop {
        // The queue isn't borrowed while the app runs.
        let next = shell.waiting.borrow_mut().pop_front();
        let Some(event) = next else { break };
        shell.core.borrow_mut().update(event);
        shell.show();
    }
    shell.draining.set(false);
}

impl Shell {
    /// Brings the window up to date. No borrow of the app is held while
    /// AppKit runs, since a table asks for its cells whenever it likes.
    fn show(&self) {
        let new = self.core.borrow().view();
        let difference = difference(&self.shown.borrow(), &new);
        self.shown.replace(new);
        match difference {
            Difference::Changes(changes) => {
                for (place, node) in changes {
                    let native = self.natives.borrow()[place].clone();
                    native.show(&node);
                }
            }
            Difference::Rebuild => self.build(),
        }
    }

    fn build(&self) {
        self.rebuilds.set(self.rebuilds.get() + 1);
        let nodes: Vec<Node> = self.shown.borrow().nodes().to_vec();
        let (content, natives) = views::build(&nodes, self.window.mtm());
        // The old views stay alive until the new ones are in place.
        let _old = self.natives.replace(natives);
        self.window.setContentView(Some(&content));
    }

    pub(crate) fn cell(&self, table: u32, row: usize, column: usize) -> String {
        self.core.borrow().cell(table, row, column)
    }
}

fn open<A: App + 'static>(window: &Window) -> (Retained<NSApplication>, Rc<Shell>) {
    let mtm = MainThreadMarker::new().expect("rattlekit-mac runs on the main thread");
    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Regular);
    app.setMainMenu(Some(&menu(mtm)));

    let style = NSWindowStyleMask::Titled | NSWindowStyleMask::Closable | NSWindowStyleMask::Miniaturizable | NSWindowStyleMask::Resizable;
    let frame = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(window.width, window.height));
    // SAFETY: a plain window; `Retained` owns it, so closing mustn't free it.
    let native = unsafe {
        let native = NSWindow::initWithContentRect_styleMask_backing_defer(NSWindow::alloc(mtm), frame, style, NSBackingStoreType::Buffered, false);
        native.setReleasedWhenClosed(false);
        native
    };
    native.setTitle(&NSString::from_str(window.title));

    let core = A::new();
    let shown = App::view(&core);
    let shell = Rc::new(Shell {
        core: RefCell::new(Box::new(core)),
        window: native,
        shown: RefCell::new(shown),
        natives: RefCell::default(),
        waiting: RefCell::default(),
        draining: Cell::new(false),
        rebuilds: Cell::new(0),
    });
    SHELL.set(Some(shell.clone()));
    shell.build();
    // Building may resize the window to fit; the app asked for a size.
    shell.window.setContentSize(frame.size);
    shell.window.center();
    shell.window.makeKeyAndOrderFront(None);
    (app, shell)
}

/// Shows `A` in a window, and runs until the user quits.
pub fn run<A: App + 'static>(window: Window) {
    let (app, _shell) = open::<A>(&window);
    app.activate();
    app.run();
}

/// The app menu with Quit, and an Edit menu: without one, ⌘C and ⌘V do
/// nothing in a text field.
fn menu(mtm: MainThreadMarker) -> Retained<NSMenu> {
    let submenu = |bar: &NSMenu, title: &str, items: &[(&str, objc2::runtime::Sel, &str)]| {
        let menu = NSMenu::initWithTitle(NSMenu::alloc(mtm), &NSString::from_str(title));
        for (title, action, key) in items {
            // SAFETY: standard actions, which AppKit sends along the responder chain.
            unsafe { menu.addItemWithTitle_action_keyEquivalent(&NSString::from_str(title), Some(*action), &NSString::from_str(key)) };
        }
        let item = NSMenuItem::new(mtm);
        item.setSubmenu(Some(&menu));
        bar.addItem(&item);
    };
    let bar = NSMenu::new(mtm);
    let name = NSProcessInfo::processInfo().processName().to_string();
    submenu(&bar, &name, &[(&format!("Quit {name}"), sel!(terminate:), "q")]);
    submenu(&bar, "Edit", &[("Undo", sel!(undo:), "z"), ("Redo", sel!(redo:), "Z"), ("Cut", sel!(cut:), "x"), ("Copy", sel!(copy:), "c"), ("Paste", sel!(paste:), "v"), ("Select All", sel!(selectAll:), "a")]);
    submenu(&bar, "Window", &[("Close", sel!(performClose:), "w"), ("Minimize", sel!(performMiniaturize:), "m")]);
    bar
}

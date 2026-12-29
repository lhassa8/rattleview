//! The Mac shell: shows a Rattle app's [`View`](rattlekit::View) as real
//! AppKit controls, and passes what the user does back to the app.
//!
//! This is ordinary, trusted Rust. It owns every AppKit object and calls the
//! app; the app never calls it. Main thread only.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;

use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSApplicationDelegate, NSBackingStoreType, NSView, NSWindow, NSWindowOrderingMode, NSWindowStyleMask,
};
use objc2_foundation::{NSNotification, NSObject, NSObjectProtocol, NSPoint, NSRect, NSSize, NSString};
use rattlekit::{App, Dialog, Difference, Event, Menu, Show, Size, View, Window, difference, place};

pub mod checks;
mod clock;
mod dialogs;
mod menus;
mod outline;
mod steps;
mod store;
mod views;

use views::{Content, Native};

/// Free space around everything in the window.
const EDGE: f64 = 20.0;

/// The app behind its boundary, whatever its type.
trait Core {
    fn update(&mut self, event: Event);
    fn view(&self) -> View;
    fn cell(&self, table: u32, row: usize, column: usize) -> String;
    fn menus(&self) -> Vec<Menu>;
    fn dialog(&self) -> Option<Dialog>;
    fn save(&self) -> Option<String>;
    fn timer(&self) -> Option<u32>;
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

    fn menus(&self) -> Vec<Menu> {
        App::menus(self)
    }

    fn dialog(&self) -> Option<Dialog> {
        App::dialog(self)
    }

    fn save(&self) -> Option<String> {
        App::save(self)
    }

    fn timer(&self) -> Option<u32> {
        App::timer(self)
    }
}

/// One window showing one app.
pub(crate) struct Shell {
    core: RefCell<Box<dyn Core>>,
    /// Starts the app anew.
    make: fn() -> Box<dyn Core>,
    store: store::Store,
    clock: clock::Clock,
    window: Retained<NSWindow>,
    content: Retained<Content>,
    shown: RefCell<View>,
    /// The control for each node of `shown`. Shared, so that none is
    /// borrowed while AppKit runs, which may call back.
    natives: RefCell<Rc<Vec<Native>>>,
    /// The size that AppKit says each control is.
    sizes: RefCell<Vec<Size>>,
    menus: RefCell<Vec<Menu>>,
    dialogs: dialogs::Dialogs,
    waiting: RefCell<VecDeque<Event>>,
    draining: Cell<bool>,
    /// How many controls were made so far.
    made: Cell<usize>,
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
        let typed_in = match &event {
            Event::Edit { id, item, .. } => Some((*id, *item)),
            _ => None,
        };
        shell.core.borrow_mut().update(event);
        shell.show();
        if let Some((id, item)) = typed_in {
            shell.correct(id, item);
        }
    }
    shell.draining.set(false);
    store::save_soon(&shell);
}

impl Shell {
    /// Brings the window up to date. No borrow of the app is held while
    /// AppKit runs, since a table asks for its cells whenever it likes.
    fn show(&self) {
        let new = self.core.borrow().view();
        let difference = difference(&self.shown.borrow(), &new);
        match difference {
            Difference::Changes(changes) => {
                self.shown.replace(new);
                let natives = self.natives.borrow().clone();
                let mut moved = false;
                for (at, node) in changes {
                    natives[at].show(&node);
                    let size = natives[at].size();
                    moved |= std::mem::replace(&mut self.sizes.borrow_mut()[at], size) != size;
                }
                if moved {
                    self.lay_out();
                }
            }
            Difference::Rearrange(plan) => self.rearrange(new, plan),
        }
        self.show_menus();
        self.show_dialog();
        let timer = self.core.borrow().timer();
        self.clock.set(timer);
    }

    /// The app may not take what was typed. Its view then needn't change at
    /// all, but the control has the typed text.
    fn correct(&self, id: u32, item: u32) {
        let Some(native) = self.native(id, item) else { return };
        let node = self.shown.borrow().nodes().iter().find(|n| n.id == id && n.item == item && matches!(n.show, Show::Field { .. } | Show::Editor { .. })).cloned();
        if let Some(node) = node {
            native.show(&node);
        }
    }

    /// Quits the app, as far as it can tell, and opens it again.
    pub(crate) fn reopen(&self) {
        self.draining.set(true);
        self.store.save(self.core.borrow().save());
        self.core.replace((self.make)());
        if let Some(text) = self.store.restore() {
            self.core.borrow_mut().update(Event::Restored { text });
        }
        // None of its controls stays either.
        for view in self.natives.borrow().iter().filter_map(Native::outer) {
            view.removeFromSuperview();
        }
        self.shown.replace(rattlekit::column(vec![]));
        self.natives.replace(Rc::new(vec![Native::Nothing]));
        self.sizes.replace(vec![Size { width: 0, height: 0 }]);
        self.show();
        self.draining.set(false);
    }

    /// Shows a view of another shape. A control that the plan keeps stays in
    /// the window all the while, so it keeps the focus, the caret and its scroll.
    fn rearrange(&self, new: View, plan: Vec<Option<usize>>) {
        let old = self.natives.borrow().clone();
        let mut kept = vec![false; old.len()];
        let (mut natives, mut sizes) = (Vec::with_capacity(plan.len()), Vec::with_capacity(plan.len()));
        for (node, from) in new.nodes().iter().zip(plan) {
            let from = from.filter(|&at| !std::mem::replace(&mut kept[at], true));
            let native = match from {
                Some(at) => {
                    if self.shown.borrow().nodes()[at] == *node {
                        // Nor has its size changed, which is slow to ask for.
                        natives.push(old[at].clone());
                        sizes.push(self.sizes.borrow()[at]);
                        continue;
                    }
                    old[at].show(node);
                    old[at].clone()
                }
                None => {
                    self.made.set(self.made.get() + 1);
                    Native::new(node, self.window.mtm())
                }
            };
            sizes.push(native.size());
            natives.push(native);
        }
        let natives = Rc::new(natives);
        self.shown.replace(new);
        self.sizes.replace(sizes);
        self.natives.replace(natives.clone());

        for (native, _) in old.iter().zip(&kept).filter(|(_, kept)| !**kept) {
            if let Some(view) = native.outer() {
                view.removeFromSuperview();
            }
        }
        self.nest(&natives);
        self.lay_out();
    }

    /// Puts each control in the scroll that holds it, or else in the window.
    /// Rows and columns are only places, not views: a control that goes from
    /// one to another isn't touched.
    fn nest(&self, natives: &[Native]) {
        let layout = place(&self.shown.borrow(), &self.sizes.borrow(), Size { width: 0, height: 0 });
        // The control before, in the same parent: new ones go in after it,
        // since VoiceOver reads them in this order.
        let mut before: Vec<(Option<usize>, Retained<NSView>)> = Vec::new();
        for (native, at) in natives.iter().zip(&layout.places) {
            let Some(view) = native.outer() else { continue };
            let parent = self.parent(natives, at.inside);
            let last = before.iter_mut().find(|(inside, _)| *inside == at.inside);
            // SAFETY: reads the view's parent, on the main thread.
            let is_there = unsafe { view.superview() }.is_some_and(|now| now == parent);
            if !is_there {
                parent.addSubview_positioned_relativeTo(&view, NSWindowOrderingMode::Above, last.as_ref().map(|(_, view)| &**view));
            }
            match last {
                Some(last) => last.1 = view,
                None => before.push((at.inside, view)),
            }
        }
    }

    fn parent(&self, natives: &[Native], inside: Option<usize>) -> Retained<NSView> {
        match inside.and_then(|at| natives.get(at)) {
            Some(Native::Scroll(_, document)) => Retained::into_super(document.clone()),
            _ => Retained::into_super(self.content.clone()),
        }
    }

    /// Gives every control its place, as the kit works it out.
    pub(crate) fn lay_out(&self) {
        let natives = self.natives.borrow().clone();
        let points = |length: f64| (length - 2.0 * EDGE).max(0.0) as u32;
        let find = || {
            let room = self.content.frame().size;
            place(&self.shown.borrow(), &self.sizes.borrow(), Size { width: points(room.width), height: points(room.height) })
        };
        let mut layout = find();

        let least = NSSize::new(f64::from(layout.least.width) + 2.0 * EDGE, f64::from(layout.least.height) + 2.0 * EDGE);
        if self.window.contentMinSize() != least {
            self.window.setContentMinSize(least);
        }
        let now = self.content.frame().size;
        if now.width < least.width || now.height < least.height {
            // This lays out too, from the content's new size.
            self.window.setContentSize(NSSize::new(now.width.max(least.width), now.height.max(least.height)));
            layout = find();
        }

        for (native, at) in natives.iter().zip(&layout.places) {
            let edge = if at.inside.is_some() { 0.0 } else { EDGE };
            let frame = NSRect::new(NSPoint::new(f64::from(at.x) + edge, f64::from(at.y) + edge), NSSize::new(f64::from(at.width), f64::from(at.height)));
            native.place(frame);
        }
        // What scrolls is as large as the view in it.
        for (at, native) in natives.iter().enumerate() {
            if let (Native::Scroll(_, document), Some(inner)) = (native, layout.places.get(at + 1)) {
                let size = NSSize::new(f64::from(inner.width), f64::from(inner.height));
                if document.frame().size != size {
                    document.setFrameSize(size);
                }
            }
        }
    }

    fn show_menus(&self) {
        let menus = self.core.borrow().menus();
        if *self.menus.borrow() != menus {
            menus::show(&menus, self.window.mtm());
            self.menus.replace(menus);
        }
    }

    fn show_dialog(&self) {
        let dialog = self.core.borrow().dialog();
        self.dialogs.show(dialog, &self.window);
    }

    pub(crate) fn cell(&self, table: u32, row: usize, column: usize) -> String {
        self.core.borrow().cell(table, row, column)
    }

    /// The control for a view, unless there is none.
    fn native(&self, id: u32, item: u32) -> Option<Native> {
        let shown = self.shown.borrow();
        let is_control = |show: &Show| !matches!(show, Show::Column { .. } | Show::Row { .. } | Show::Space);
        let at = shown.nodes().iter().position(|n| n.id == id && n.item == item && is_control(&n.show))?;
        self.natives.borrow().get(at).cloned()
    }
}

define_class!(
    // SAFETY: NSObject has no rules for subclasses, and this has no Drop.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "RattlekitAppDelegate"]
    struct AppDelegate;

    unsafe impl NSObjectProtocol for AppDelegate {}

    unsafe impl NSApplicationDelegate for AppDelegate {
        /// The app is its one window.
        #[unsafe(method(applicationShouldTerminateAfterLastWindowClosed:))]
        fn quits_with_its_window(&self, _app: &NSApplication) -> bool {
            true
        }

        #[unsafe(method(applicationWillTerminate:))]
        fn quits(&self, _notification: &NSNotification) {
            if let Some(shell) = shell() {
                shell.store.save(shell.core.borrow().save());
            }
        }
    }
);

fn open<A: App + 'static>(store: store::Store, clock: clock::Clock) -> (Retained<NSApplication>, Rc<Shell>) {
    let mtm = MainThreadMarker::new().expect("rattlekit-mac runs on the main thread");
    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Regular);
    // SAFETY: NSObject's init.
    let delegate: Retained<AppDelegate> = unsafe { msg_send![AppDelegate::alloc(mtm), init] };
    app.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
    // The app's reference is weak, and it's there until the process ends.
    std::mem::forget(delegate);

    let Window { title, width, height } = A::window();
    let style = NSWindowStyleMask::Titled | NSWindowStyleMask::Closable | NSWindowStyleMask::Miniaturizable | NSWindowStyleMask::Resizable;
    let frame = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(f64::from(width), f64::from(height)));
    // SAFETY: a plain window; `Retained` owns it, so closing mustn't free it.
    let window = unsafe {
        let window = NSWindow::initWithContentRect_styleMask_backing_defer(NSWindow::alloc(mtm), frame, style, NSBackingStoreType::Buffered, false);
        window.setReleasedWhenClosed(false);
        window
    };
    window.setTitle(&NSString::from_str(&title));
    // Tab goes through the controls by where they are.
    window.setAutorecalculatesKeyViewLoop(true);
    let content = Content::new(mtm);
    window.setContentView(Some(&content));

    let make = || Box::new(A::new()) as Box<dyn Core>;
    let mut core = make();
    if let Some(text) = store.restore() {
        core.update(Event::Restored { text });
    }
    let menus = core.menus();
    menus::show(&menus, mtm);
    let shell = Rc::new(Shell {
        core: RefCell::new(core),
        make,
        store,
        clock,
        window,
        content,
        shown: RefCell::new(rattlekit::column(vec![])),
        natives: RefCell::new(Rc::new(vec![Native::Nothing])),
        sizes: RefCell::new(vec![Size { width: 0, height: 0 }]),
        menus: RefCell::new(menus),
        dialogs: dialogs::Dialogs::default(),
        waiting: RefCell::default(),
        draining: Cell::new(false),
        made: Cell::new(0),
    });
    SHELL.set(Some(shell.clone()));
    // An event that AppKit sends meanwhile waits for the first one after.
    shell.draining.set(true);
    shell.show();
    shell.draining.set(false);
    shell.window.center();
    shell.window.makeKeyAndOrderFront(None);
    shell.store.say_trouble();
    (app, shell)
}

/// Shows `A` in a window, and runs until the user quits.
fn run<A: App + 'static>(store: store::Store) {
    let (app, _shell) = open::<A>(store, clock::Clock::default());
    app.activate();
    app.run();
}

/// What an app's `main` is: shows it in a window until the user quits, or with
/// `CHECK` set, does the app's own checks. `identifier` says whose saved data is whose.
pub fn main<A: App + 'static>(identifier: &str) {
    if std::env::var_os("CHECK").is_some() {
        checks::steps::<A>();
    }
    run::<A>(store::Store::of_user(identifier));
}

//! The Mac shell: shows a Rattle app's [`View`](rattleview::View) as real
//! AppKit controls, and passes what the user does back to the app.
//!
//! This is ordinary, trusted Rust. It owns every AppKit object and calls the
//! app; the app never calls it. Main thread only.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;

use objc2::rc::{Retained, autoreleasepool};
use objc2::runtime::ProtocolObject;
use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy, NSApplicationDelegate};
use objc2_foundation::{NSNotification, NSObject, NSObjectProtocol, NSPoint};
use rattleview::{App, Dialog, Drops, Event, Extra, Fetch, Mark, Menu, Sound, Status, Time, Tool, View};

mod canvas;
mod cells;
pub mod checks;
mod clock;
mod columns;
mod dates;
mod dialogs;
mod drags;
mod frames;
mod links;
mod live;
mod menus;
mod outline;
mod pane;
mod paper;
mod pictures;
mod shake;
mod sounds;
mod split;
mod status;
mod steps;
mod store;
mod tables;
mod toolbar;
mod views;
mod web;
#[cfg(test)]
mod widths;

use pane::Pane;
use views::Native;

/// The app behind its boundary, whatever its type.
trait Core {
    fn update(&mut self, event: Event);
    fn view(&self) -> View;
    fn cell(&self, table: u32, row: usize, column: usize) -> String;
    fn mark(&self, table: u32, row: usize, column: usize) -> Mark;
    fn menus(&self) -> Vec<Menu>;
    fn dialog(&self) -> Option<Dialog>;
    fn status(&self) -> Option<Status>;
    fn fetches(&self) -> Vec<Fetch>;
    fn save(&self) -> Option<String>;
    fn windows(&self) -> Vec<Extra>;
    fn drops(&self, window: Option<u32>) -> Drops;
    fn toolbar(&self, window: Option<u32>) -> Vec<Tool>;
    fn timer(&self) -> Option<u32>;
    fn copies(&self, id: u32, item: u32) -> Option<String>;
    fn opens(&self, id: u32, item: u32) -> Option<String>;
    fn undoes(&self) -> Option<String>;
    fn redoes(&self) -> Option<String>;
    fn sound(&self) -> Option<Sound>;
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

    fn mark(&self, table: u32, row: usize, column: usize) -> Mark {
        App::mark(self, table, row, column)
    }

    fn menus(&self) -> Vec<Menu> {
        App::menus(self)
    }

    fn dialog(&self) -> Option<Dialog> {
        App::dialog(self)
    }

    fn status(&self) -> Option<Status> {
        App::status(self)
    }

    fn fetches(&self) -> Vec<Fetch> {
        App::fetches(self)
    }

    fn save(&self) -> Option<String> {
        App::save(self)
    }

    fn windows(&self) -> Vec<Extra> {
        App::windows(self)
    }

    fn drops(&self, window: Option<u32>) -> Drops {
        App::drops(self, window)
    }

    fn toolbar(&self, window: Option<u32>) -> Vec<Tool> {
        App::toolbar(self, window)
    }

    fn timer(&self) -> Option<u32> {
        App::timer(self)
    }

    fn copies(&self, id: u32, item: u32) -> Option<String> {
        App::copies(self, id, item)
    }

    fn opens(&self, id: u32, item: u32) -> Option<String> {
        App::opens(self, id, item)
    }

    fn undoes(&self) -> Option<String> {
        App::undoes(self)
    }

    fn redoes(&self) -> Option<String> {
        App::redoes(self)
    }

    fn sound(&self) -> Option<Sound> {
        App::sound(self)
    }
}

/// The running app, and its windows.
pub(crate) struct Shell {
    core: RefCell<Box<dyn Core>>,
    /// Starts the app anew.
    make: fn() -> Box<dyn Core>,
    store: store::Store,
    clock: clock::Clock,
    pub(crate) frames: frames::Frames,
    pub(crate) columns: columns::Columns,
    /// The time that the app knows.
    time: Cell<Time>,
    pub(crate) pictures: pictures::Pictures,
    main: Rc<Pane>,
    extras: RefCell<Vec<Rc<Pane>>>,
    /// The window that the user was in last, also while they are in another app.
    pub(crate) used: Cell<Option<u32>>,
    menus: RefCell<Vec<Menu>>,
    dialogs: dialogs::Dialogs,
    pub(crate) bar: status::Bar,
    pub(crate) web: web::Web,
    waiting: RefCell<VecDeque<Event>>,
    draining: Cell<bool>,
    /// The app opens while the user is in another one, their editor.
    quiet: Cell<bool>,
    /// How many controls were made so far.
    made: Rc<Cell<usize>>,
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
    // AppKit frees what is only for one event after it, but not between the ticks of a timer.
    autoreleasepool(|_| {
        loop {
            // The queue isn't borrowed while the app runs.
            let next = shell.waiting.borrow_mut().pop_front();
            let Some(event) = next else { break };
            let used = match &event {
                Event::Edit { id, item, .. } | Event::Toggle { id, item, .. } | Event::Slide { id, item, .. } | Event::Choose { id, item, .. }
                | Event::Select { id, item, .. } | Event::SelectRows { id, item, .. } | Event::SortBy { id, item, .. } | Event::PickDay { id, item, .. } => Some((*id, *item)),
                _ => None,
            };
            shell.tell_time(&event);
            if let Event::Click { id, item } = event {
                // Before the app changes: the click may delete what it copies.
                let (text, address) = {
                    let core = shell.core.borrow();
                    (core.copies(id, item), core.opens(id, item))
                };
                if let Some(text) = text {
                    tables::copy(&text);
                }
                if let Some(address) = address {
                    links::open(&address);
                }
            }
            shell.core.borrow_mut().update(event);
            shell.show();
            if let Some((id, item)) = used {
                shell.correct(id, item);
            }
        }
    });
    shell.draining.set(false);
    store::save_soon(&shell);
}

impl Shell {
    /// Brings the windows up to date. No borrow of the app is held while
    /// AppKit runs, since a table asks for its cells whenever it likes.
    fn show(&self) {
        let (view, tools) = (self.core.borrow().view(), self.core.borrow().toolbar(None));
        self.main.bar.show(&self.main.window, &tools);
        self.main.show(view);
        self.show_extras();
        self.show_menus();
        self.show_status();
        self.show_dialog();
        let fetches = self.core.borrow().fetches();
        self.web.show(fetches, self.clock.is_stopped());
        let timer = self.core.borrow().timer();
        self.clock.set(timer);
        let sound = self.core.borrow().sound();
        sounds::hold(sound, self.is_checking());
    }

    /// Opens, changes and closes the other windows, as the app has them now.
    fn show_extras(&self) {
        let wanted = self.core.borrow().windows();
        if wanted.is_empty() && self.extras.borrow().is_empty() {
            return;
        }
        let gone: Vec<Rc<Pane>> = self.extras.borrow().iter().filter(|p| !wanted.iter().any(|w| Some(w.id) == p.id)).cloned().collect();
        for pane in gone {
            self.extras.borrow_mut().retain(|p| !Rc::ptr_eq(p, &pane));
            self.dialogs.leave(&pane.window);
            pane.window.close();
        }
        for Extra { id, window, view } in wanted {
            let there = self.extras.borrow().iter().find(|p| p.id == Some(id)).cloned();
            let tools = self.core.borrow().toolbar(Some(id));
            if let Some(pane) = there {
                pane.set_title(&window.title);
                pane.bar.show(&pane.window, &tools);
                pane.show(view);
                continue;
            }
            let pane = Rc::new(Pane::new(Some(id), &window, self.made.clone(), self.main.window.mtm()));
            self.extras.borrow_mut().push(pane.clone());
            // Before the window is put where it was: a toolbar makes it higher.
            pane.bar.show(&pane.window, &tools);
            pane.show(view);
            if !self.frames.put(Some(id), &pane.window, self.main.window.mtm()) {
                // Below the title of the one before, as the Mac's own apps do.
                let before = self.panes().into_iter().rev().nth(1).map_or_else(|| self.main.window.clone(), |p| p.window.clone());
                let corner = before.cascadeTopLeftFromPoint(NSPoint::new(0.0, 0.0));
                pane.window.cascadeTopLeftFromPoint(corner);
            }
            self.come(&pane);
            self.used.set(Some(id));
        }
    }

    /// Shows a window in front of all others.
    fn come(&self, pane: &Pane) {
        if self.bar.is_home() && !self.clock.is_stopped() {
            // Nothing else does that for an app that isn't in the Dock.
            NSApplication::sharedApplication(pane.window.mtm()).activate();
        }
        if self.quiet.get() {
            pane.window.orderFrontRegardless();
        } else {
            pane.window.makeKeyAndOrderFront(None);
        }
    }

    /// Opens the first window, which is shut at times if the app lives in the menu bar.
    pub(crate) fn come_back(&self) {
        self.come(&self.main);
    }

    fn show_status(&self) {
        let status = self.core.borrow().status();
        if self.bar.show(status, self.main.window.mtm()) && !self.main.window.isVisible() {
            self.come_back();
        }
    }

    /// Every open window, the first one first.
    pub(crate) fn panes(&self) -> Vec<Rc<Pane>> {
        std::iter::once(self.main.clone()).chain(self.extras.borrow().iter().cloned()).collect()
    }

    /// The window's part of the shell that has this control.
    pub(crate) fn pane_of(&self, id: u32, item: u32) -> Option<Rc<Pane>> {
        self.panes().into_iter().find(|p| p.native(id, item).is_some())
    }

    fn native(&self, id: u32, item: u32) -> Option<Native> {
        self.pane_of(id, item)?.native(id, item)
    }

    /// Has the app know the time that an event comes at.
    fn tell_time(&self, event: &Event) {
        if let Event::Time { now } = event {
            self.time.set(*now);
        } else if !self.clock.is_stopped() {
            let now = clock::local();
            if self.time.replace(now) != now {
                self.core.borrow_mut().update(Event::Time { now });
            }
        }
    }

    /// The app may not take what was typed or chosen. Its view then needn't change at
    /// all, but the control has what the user did.
    fn correct(&self, id: u32, item: u32) {
        if let Some(pane) = self.pane_of(id, item) {
            pane.correct(id, item);
        }
    }

    /// Puts the first window where the user left it, or in the middle.
    fn put_main(&self) {
        if !self.frames.put(None, &self.main.window, self.main.window.mtm()) {
            self.main.center();
        }
    }

    /// Whether these are checks, and nobody uses the app.
    pub(crate) fn is_checking(&self) -> bool {
        self.clock.is_stopped()
    }

    /// What the app says that Edit > Undo takes back now, or that Redo does again.
    pub(crate) fn undoes(&self, again: bool) -> Option<String> {
        let core = self.core.borrow();
        if again { core.redoes() } else { core.undoes() }
    }

    pub(crate) fn drops(&self, window: Option<u32>) -> Drops {
        self.core.borrow().drops(window)
    }

    pub(crate) fn toolbar(&self, window: Option<u32>) -> Vec<Tool> {
        self.core.borrow().toolbar(window)
    }

    fn save(&self) {
        let text = self.core.borrow().save();
        self.store.save(text);
        self.frames.save();
        self.columns.save();
    }

    /// Quits the app, as far as it can tell, and opens it again.
    pub(crate) fn reopen(&self) {
        self.draining.set(true);
        if !self.store.is_forgotten() {
            self.save();
        }
        self.core.replace((self.make)());
        sounds::forget();
        self.core.borrow_mut().update(Event::Time { now: self.time.get() });
        if let Some(text) = self.store.restore() {
            self.core.borrow_mut().update(Event::Restored { text });
        }
        // None of its windows and controls stays either.
        for pane in self.extras.take() {
            self.dialogs.leave(&pane.window);
            pane.window.close();
        }
        self.main.clear();
        self.web.clear();
        // The window is still there, so this is noted as if the user did it, until what was saved is read.
        self.main.center();
        self.frames.load();
        self.columns.load();
        self.put_main();
        self.show();
        self.draining.set(false);
    }

    /// For checks: opens the app again as it is the very first time.
    pub(crate) fn forget(&self) {
        self.store.forget();
        self.columns.forget();
        self.time.set(checks::START);
        self.reopen();
    }

    /// For checks: opens the app again as if this was what it had saved.
    pub(crate) fn open_with(&self, saved: &str) {
        self.store.forget();
        self.store.save(Some(saved.to_string()));
        self.reopen();
    }

    fn show_menus(&self) {
        let menus = self.core.borrow().menus();
        if *self.menus.borrow() != menus {
            menus::show(&menus, self.main.window.mtm());
            self.menus.replace(menus);
        }
    }

    fn show_dialog(&self) {
        let dialog = self.core.borrow().dialog();
        let panes = self.panes();
        let pane = panes.iter().find(|p| p.id == self.used.get()).unwrap_or(&self.main);
        if dialog.is_some() && !pane.window.isVisible() {
            self.come(pane);
        }
        self.dialogs.show(dialog, &pane.window);
    }

    pub(crate) fn cell(&self, table: u32, row: usize, column: usize) -> String {
        self.core.borrow().cell(table, row, column)
    }

    pub(crate) fn mark(&self, table: u32, row: usize, column: usize) -> Mark {
        self.core.borrow().mark(table, row, column)
    }
}

define_class!(
    // SAFETY: NSObject has no rules for subclasses, and this has no Drop.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "RattleViewAppDelegate"]
    struct AppDelegate;

    unsafe impl NSObjectProtocol for AppDelegate {}

    unsafe impl NSApplicationDelegate for AppDelegate {
        /// Closing the first window quits too, though others are open (`pane`).
        #[unsafe(method(applicationShouldTerminateAfterLastWindowClosed:))]
        fn quits_with_its_window(&self, _app: &NSApplication) -> bool {
            shell().is_none_or(|shell| !shell.bar.is_home())
        }

        /// The user opened the app again, though it runs.
        #[unsafe(method(applicationShouldHandleReopen:hasVisibleWindows:))]
        fn opens_again(&self, _app: &NSApplication, _visible: bool) -> bool {
            if let Some(shell) = shell() {
                shell.come_back();
            }
            true
        }

        #[unsafe(method(applicationWillTerminate:))]
        fn quits(&self, _notification: &NSNotification) {
            if let Some(shell) = shell() {
                // The last chance to say that something can't be saved.
                shell.store.failing.set(false);
                shell.save();
            }
        }
    }
);

fn open<A: App + 'static>(store: store::Store, clock: clock::Clock, pictures: &str) -> (Retained<NSApplication>, Rc<Shell>) {
    let mtm = MainThreadMarker::new().expect("rattleview-mac runs on the main thread");
    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Regular);
    // SAFETY: NSObject's init.
    let delegate: Retained<AppDelegate> = unsafe { msg_send![AppDelegate::alloc(mtm), init] };
    app.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
    // The app's reference is weak, and it's there until the process ends.
    std::mem::forget(delegate);

    let make = || Box::new(A::new()) as Box<dyn Core>;
    let mut core = make();
    let time = if clock.is_stopped() { checks::START } else { clock::local() };
    core.update(Event::Time { now: time });
    if let Some(text) = store.restore() {
        core.update(Event::Restored { text });
    }
    let menus = core.menus();
    menus::show(&menus, mtm);
    let made = Rc::new(Cell::new(0));
    let pictures = pictures::Pictures::new(pictures, store.pictures());
    let frames = frames::Frames::at(store.windows());
    let columns = columns::Columns::at(store.columns());
    let shell = Rc::new(Shell {
        core: RefCell::new(core),
        make,
        store,
        clock,
        frames,
        columns,
        time: Cell::new(time),
        pictures,
        main: Rc::new(Pane::new(None, &A::window(), made.clone(), mtm)),
        extras: RefCell::default(),
        used: Cell::new(None),
        menus: RefCell::new(menus),
        dialogs: dialogs::Dialogs::default(),
        bar: status::Bar::default(),
        web: web::Web::default(),
        waiting: RefCell::default(),
        draining: Cell::new(false),
        quiet: Cell::new(live::is_again()),
        made,
    });
    SHELL.set(Some(shell.clone()));
    // Windows that are open from the start go by where the first one is.
    shell.put_main();
    // An event that AppKit sends meanwhile waits for the first one after.
    shell.draining.set(true);
    shell.show();
    shell.draining.set(false);
    // Now that its least size is known.
    shell.put_main();
    // Checks need its controls on the screen.
    if !shell.bar.is_home() || shell.clock.is_stopped() {
        shell.come(&shell.main);
    }
    shell.quiet.set(false);
    shell.store.say_trouble();
    (app, shell)
}

/// Shows `A` in a window, and runs until the user quits.
fn run<A: App + 'static>(store: store::Store, pictures: &str) {
    let (app, _shell) = open::<A>(store, clock::Clock::default(), pictures);
    clock::tell_minutes();
    live::watch();
    if !live::is_again() {
        app.activate();
    }
    app.run();
}

/// What an app's `main` is: shows it in a window until the user quits, or with
/// `CHECK` set, does the app's own checks. `identifier` says whose saved data is
/// whose, and `pictures` where the app's own are, for a build that isn't in a bundle.
pub fn main<A: App + 'static>(identifier: &str, pictures: &str) {
    if std::env::var_os("CHECK").is_some() {
        checks::steps::<A>(pictures);
    }
    let store = store::Store::of_user(identifier);
    if !store.lock() {
        store::say_open_already();
        std::process::exit(1);
    }
    run::<A>(store, pictures);
}

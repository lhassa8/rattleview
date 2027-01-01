//! Lets an app check itself through its real controls, with nobody there.
//!
//! [`run`] opens the app's window, calls the checks, and exits with a failing
//! status if any failed. A check acts as a user would (a click, typed text)
//! and reads back what AppKit shows.

use std::cell::{Cell, RefCell};
use std::fmt::Display;
use std::rc::Rc;
use std::time::{Duration, Instant};

use objc2::MainThreadOnly;
use objc2::rc::{Retained, autoreleasepool};
use objc2_app_kit::{NSApplication, NSButton, NSEventMask, NSMenu, NSTableView, NSView};
use objc2_foundation::{NSDate, NSDefaultRunLoopMode, NSIndexSet, NSNotification, NSPoint, NSRect, NSSize, NSString};
use objc2_quartz_core::CATransaction;
use rattleview::{App, Time};

use crate::clock::Clock;
use crate::pane::Pane;
use crate::store::Store;
use crate::views::Native;
use crate::{Shell, open};

/// When an app's own checks take place: at 9:00 on January 1, 2026.
pub(crate) const START: Time = Time { day: 20_454, hour: 9, minute: 0, second: 0 };

/// The open app, for checks to act on. Controls go by their text or their id.
pub struct Driver {
    app: Retained<NSApplication>,
    pub(crate) shell: Rc<Shell>,
    failed: usize,
    /// Doesn't show buttons pressed, which takes a tenth of a second each.
    pub(crate) hurries: Cell<bool>,
    /// The window that a check put the caret in last.
    pub(crate) typing_in: RefCell<Option<Rc<Pane>>>,
    /// The menu that a right click opened.
    pub(crate) offered: RefCell<Option<Retained<NSMenu>>>,
    /// How long the window took to open and draw.
    pub opened_in: Duration,
}

/// Opens `A`, runs `checks`, and ends the process.
pub fn run<A: App + 'static>(checks: impl FnOnce(&mut Driver)) -> ! {
    let start = Instant::now();
    let folder = std::env::temp_dir().join(format!("rattleview-run-{}", std::process::id()));
    run_with::<A>(start, Store::at(Some(folder.join("data.txt"))), Clock::default(), "", |driver| {
        checks(driver);
        let _ = std::fs::remove_dir_all(&folder);
    })
}

/// Does the app's own checks (`App::checks`), with a new folder for its files.
pub(crate) fn steps<A: App + 'static>(pictures: &str) -> ! {
    let folder = std::env::temp_dir().join(format!("rattleview-checks-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("a folder for the checks' files");
    let store = Store::at(Some(folder.join("saved/data.txt")));
    run_with::<A>(Instant::now(), store, Clock::stopped(), pictures, |driver| {
        match crate::shake::wanted() {
            Some((count, seed)) => driver.shake(count, seed, &A::checks(), &folder),
            None => driver.steps(A::checks(), &folder),
        }
        let _ = std::fs::remove_dir_all(&folder);
    })
}

fn run_with<A: App + 'static>(start: Instant, store: Store, clock: Clock, pictures: &str, checks: impl FnOnce(&mut Driver)) -> ! {
    let (app, shell) = open::<A>(store, clock, pictures);
    app.finishLaunching();
    draw(&shell);
    let mut driver = Driver { app, shell, failed: 0, hurries: Cell::new(false), typing_in: RefCell::default(), offered: RefCell::default(), opened_in: start.elapsed() };
    driver.settle(50);
    checks(&mut driver);
    println!("[check] done, {} failed", driver.failed);
    std::process::exit(i32::from(driver.failed > 0));
}

/// Lays out and draws now, instead of when the run loop next gets there.
pub(crate) fn draw(shell: &Shell) {
    for pane in shell.panes() {
        pane.content.layoutSubtreeIfNeeded();
        pane.window.displayIfNeeded();
    }
    CATransaction::flush();
}

/// How long this thread has run, without what it waited.
fn work_time() -> Duration {
    let mut time = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    // SAFETY: fills in the time.
    unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut time) };
    Duration::new(time.tv_sec as u64, time.tv_nsec as u32)
}

/// What each of a run of frames took of the main thread. A budget is on
/// this, and not on the time that passed: frames made back to back wait for
/// the display, so that time is at least its refresh however little they do.
#[derive(Default)]
pub struct Times {
    work: Vec<Duration>,
    passed: Vec<Duration>,
}

fn percentile(times: &[Duration], percent: usize) -> Duration {
    let mut sorted = times.to_vec();
    sorted.sort_unstable();
    sorted[(sorted.len() * percent / 100).min(sorted.len() - 1)]
}

impl Times {
    /// Counts another run's frames in.
    pub fn add(&mut self, mut more: Times) {
        self.work.append(&mut more.work);
        self.passed.append(&mut more.passed);
    }

    /// The work that `percent` of the frames don't go over.
    pub fn percentile(&self, percent: usize) -> Duration {
        percentile(&self.work, percent)
    }
}

impl Display for Times {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (p50, p99, max) = (self.percentile(50), self.percentile(99), self.percentile(100));
        write!(f, "p50 {p50:.2?}, p99 {p99:.2?}, max {max:.2?} of {} (with waiting: p99 {:.2?})", self.work.len(), percentile(&self.passed, 99))
    }
}

/// The text that a table shows in a cell, scrolling to it.
pub(crate) fn cell(table: &NSTableView, shell: &Shell, row: usize, column: usize) -> Option<String> {
    table.scrollRowToVisible(row as isize);
    draw(shell);
    crate::cells::text_of(&*cell_view(table, row, column)?)
}

/// The view of a cell that shows, by the app's own number of its column.
pub(crate) fn cell_view(table: &NSTableView, row: usize, column: usize) -> Option<Retained<NSView>> {
    let place = table.columnWithIdentifier(&NSString::from_str(&column.to_string()));
    table.viewAtColumn_row_makeIfNecessary(place, isize::try_from(row).ok()?, false)
}

impl Driver {
    /// Reports a check. `seen` says what was there, for when it fails.
    pub fn check(&mut self, name: &str, pass: bool, seen: impl Display) {
        println!("[check] {name} {} {seen}", if pass { "PASS" } else { "FAIL" });
        self.failed += usize::from(!pass);
    }

    /// Lets AppKit handle its events for a while.
    pub fn settle(&self, ms: u64) {
        let end = Instant::now() + Duration::from_millis(ms);
        // Each in a pool of its own, as in AppKit's loop: without one, no view that goes is ever freed.
        while Instant::now() < end {
            autoreleasepool(|_| {
                let until = NSDate::dateWithTimeIntervalSinceNow(0.01);
                // SAFETY: AppKit's own constant.
                let mode = unsafe { NSDefaultRunLoopMode };
                if let Some(event) = self.app.nextEventMatchingMask_untilDate_inMode_dequeue(NSEventMask::Any, Some(&until), mode, true) {
                    self.app.sendEvent(&event);
                }
            });
        }
        autoreleasepool(|_| draw(&self.shell));
    }

    fn find<T>(&self, pick: impl Fn(&Native) -> Option<T>) -> Option<T> {
        self.shell.panes().iter().find_map(|p| p.natives.borrow().iter().find_map(&pick))
    }

    /// The button or checkbox with this title, if it can be clicked.
    fn button(&self, title: &str) -> Option<Retained<NSButton>> {
        let button = self.find(|n| match n {
            Native::Button(b) | Native::Toggle(b) if b.title().to_string() == title => Some(b.clone()),
            _ => None,
        });
        button.filter(|b| b.isEnabled())
    }

    /// Clicks the button or checkbox with this title: whether there is one that can be clicked.
    pub fn click(&self, title: &str) -> bool {
        let button = self.button(title);
        if let Some(button) = &button {
            // SAFETY: no sender.
            unsafe { button.performClick(None) };
        }
        button.is_some()
    }

    /// Sends a button's action as a click does, without showing it pressed
    /// first, so that a time is of what the action does.
    pub fn act(&self, title: &str) -> bool {
        // SAFETY: the button's own action and target.
        self.button(title).is_some_and(|b| unsafe { b.sendAction_to(b.action(), b.target().as_deref()) })
    }

    /// Chooses a menu's item: whether there is one that can be chosen.
    pub fn choose(&self, title: &str) -> bool {
        crate::menus::choose(title, self.shell.main.window.mtm())
    }

    /// Whether a label shows exactly this.
    pub fn shows(&self, text: &str) -> bool {
        self.texts().iter().any(|t| t == text)
    }

    /// Every label's text, as shown.
    pub fn texts(&self) -> Vec<String> {
        let natives: Vec<Native> = self.shell.panes().iter().flat_map(|p| p.natives.borrow().to_vec()).collect();
        let text = |n: &Native| match n {
            Native::Text(label) => Some(label.stringValue().to_string()),
            _ => None,
        };
        natives.iter().filter_map(text).collect()
    }

    /// Replaces the first field's text, as if typed.
    pub fn type_text(&self, text: &str) -> bool {
        let Some((field, target)) = self.find(|n| match n {
            Native::Field(f, t) => Some((f.clone(), t.clone())),
            _ => None,
        }) else {
            return false;
        };
        field.setStringValue(&NSString::from_str(text));
        // What AppKit sends the field's delegate after each key.
        // SAFETY: the method takes a notification whose object is the field.
        unsafe {
            let sent = NSNotification::notificationWithName_object(&NSString::from_str("NSControlTextDidChangeNotification"), Some(&field));
            let () = objc2::msg_send![&*target, controlTextDidChange: &*sent];
        }
        true
    }

    fn table(&self) -> Option<Retained<NSTableView>> {
        self.find(|n| match n {
            Native::Table(t, ..) => Some(t.clone()),
            _ => None,
        })
    }

    /// The first table's number of rows, as AppKit has it.
    pub fn rows(&self) -> usize {
        self.table().map_or(0, |t| t.numberOfRows().try_into().unwrap_or(0))
    }

    /// The text that the first table shows in a cell, scrolling to it.
    pub fn cell(&self, row: usize, column: usize) -> Option<String> {
        cell(&*self.table()?, &self.shell, row, column)
    }

    /// Selects a row of the first table.
    pub fn select(&self, row: usize) {
        if let Some(table) = self.table() {
            table.selectRowIndexes_byExtendingSelection(&NSIndexSet::indexSetWithIndex(row), false);
        }
    }

    /// Moves the window and gives it another size, and opens the app again, which first puts the
    /// window in the middle: the frame that it was given, and the one that it then has.
    pub fn moves_and_reopens(&self) -> (NSRect, NSRect) {
        let window = &self.shell.main.window;
        let old = window.frame();
        let wanted = NSRect::new(NSPoint::new(old.origin.x + 31.0, old.origin.y + 17.0), NSSize::new(old.size.width + 23.0, old.size.height - 11.0));
        window.setFrame_display(wanted, true);
        // As AppKit has it: a screen can be too small for all of it.
        let given = window.frame();
        self.shell.reopen();
        (given, window.frame())
    }

    /// Whether the window takes a picture as Photos gives one: a file that it only promises.
    pub fn takes_promise(&self) -> bool {
        crate::drags::takes_promise(&self.shell.main)
    }

    /// How many controls were made so far.
    pub fn made(&self) -> usize {
        self.shell.made.get()
    }

    /// Runs `act` this often, and times each until it's drawn.
    pub fn time(&self, times: usize, mut act: impl FnMut(&Driver, usize)) -> Times {
        let mut all = Times { work: Vec::new(), passed: Vec::new() };
        for i in 0..times {
            let (start, worked) = (Instant::now(), work_time());
            act(self, i);
            draw(&self.shell);
            all.work.push(work_time() - worked);
            all.passed.push(start.elapsed());
        }
        all
    }

    /// Counts up each label that shows a number, straight in AppKit, with no
    /// app or toolkit: what changing them costs at least. Every label has to
    /// change again before the app's own text is back.
    pub fn count_labels_in_appkit(&self, limit: u32) {
        for native in self.shell.main.natives.borrow().iter() {
            if let Native::Text(label) = native
                && let Ok(number) = label.stringValue().to_string().parse::<u32>()
            {
                label.setStringValue(&NSString::from_str(&((number + 1) % limit).to_string()));
            }
        }
    }

    /// Scrolls the first table by `step` points at a time, and times each frame.
    pub fn scroll(&self, frames: usize, step: f64) -> Times {
        let Some(clip) = self.table().and_then(|t| t.enclosingScrollView()).map(|s| (s.contentView(), s)) else {
            return Times { work: vec![Duration::MAX], passed: vec![Duration::MAX] };
        };
        let (clip, scroll) = clip;
        self.time(frames, |_, i| {
            clip.scrollToPoint(NSPoint::new(0.0, i as f64 * step));
            scroll.reflectScrolledClipView(&clip);
        })
    }
}

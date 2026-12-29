//! Where the user left each window, and how large, for the next time that it opens.

use std::cell::RefCell;
use std::fs;
use std::path::PathBuf;

use objc2::MainThreadMarker;
use objc2_app_kit::{NSScreen, NSWindow, NSWindowStyleMask};
use objc2_foundation::{NSPoint, NSRect, NSSize};

/// How many windows it remembers: an app can have one for each of very many things.
const MOST: usize = 200;
/// How much of the title bar has to be on a screen, for the user to take hold of.
const HOLD: NSSize = NSSize::new(80.0, 24.0);

/// A window's id, or none for the app's first one, and its frame as AppKit has it.
type Known = Vec<(Option<u32>, NSRect)>;

pub(crate) struct Frames {
    file: Option<PathBuf>,
    /// The one that changed last is last.
    known: RefCell<Known>,
    held: RefCell<Known>,
}

impl Frames {
    pub(crate) fn at(file: Option<PathBuf>) -> Frames {
        let frames = Frames { file, known: RefCell::default(), held: RefCell::default() };
        frames.load();
        frames
    }

    /// Reads them again, and forgets what wasn't saved. No file, or one with something
    /// else in it, only means that windows open where they first do.
    pub(crate) fn load(&self) {
        let known = self.file.as_ref().and_then(|file| fs::read_to_string(file).ok()).map_or_else(Vec::new, |text| read(&text));
        self.held.replace(known.clone());
        self.known.replace(known);
    }

    pub(crate) fn save(&self) {
        let Some(file) = &self.file else { return };
        if *self.held.borrow() == *self.known.borrow() {
            return;
        }
        let known = self.known.borrow().clone();
        // Nothing of the user's is lost if this fails, so they aren't told.
        let new = file.with_file_name("windows.new");
        if file.parent().is_some_and(|folder| fs::create_dir_all(folder).is_ok()) && fs::write(&new, write(&known)).is_ok() && fs::rename(&new, file).is_ok() {
            self.held.replace(known);
        }
    }

    /// Takes note of where a window is now.
    pub(crate) fn note(&self, id: Option<u32>, window: &NSWindow) {
        // A full screen isn't a size that the user gave it.
        if !window.isVisible() || window.styleMask().contains(NSWindowStyleMask::FullScreen) {
            return;
        }
        let mut known = self.known.borrow_mut();
        known.retain(|(other, _)| *other != id);
        known.push((id, window.frame()));
        if known.len() > MOST {
            // The app's first window opens each time, and any other may never again.
            let oldest = known.iter().position(|(id, _)| id.is_some()).unwrap_or(0);
            known.remove(oldest);
        }
    }

    /// Puts a window where it was: whether that is known.
    pub(crate) fn put(&self, id: Option<u32>, window: &NSWindow, mtm: MainThreadMarker) -> bool {
        let frame = self.known.borrow().iter().find(|(other, _)| *other == id).map(|(_, frame)| *frame);
        if let Some(frame) = frame {
            let screens: Vec<NSRect> = NSScreen::screens(mtm).iter().map(|s| s.visibleFrame()).collect();
            window.setFrame_display(fit(frame, &screens), true);
        }
        frame.is_some()
    }
}

/// The frame, or if the user couldn't take hold of it there, as after a screen is gone, one like
/// it on the screen that is nearest. A screen's origin is its lower left corner.
fn fit(frame: NSRect, screens: &[NSRect]) -> NSRect {
    let shared = |from: f64, length: f64, other: f64, other_length: f64| (from + length).min(other + other_length) - from.max(other);
    let top = frame.origin.y + frame.size.height;
    let is_held = screens.iter().any(|s| {
        shared(frame.origin.x, frame.size.width, s.origin.x, s.size.width) >= HOLD.width.min(frame.size.width)
            && shared(top - HOLD.height, HOLD.height, s.origin.y, s.size.height) >= HOLD.height
    });
    if is_held {
        return frame;
    }
    let on = |s: &NSRect| {
        let size = NSSize::new(frame.size.width.min(s.size.width), frame.size.height.min(s.size.height));
        let x = frame.origin.x.clamp(s.origin.x, s.origin.x + s.size.width - size.width);
        let y = (top - size.height).clamp(s.origin.y, s.origin.y + s.size.height - size.height);
        NSRect::new(NSPoint::new(x, y), size)
    };
    let way = |to: &NSRect| (to.origin.x - frame.origin.x).abs() + (to.origin.y + to.size.height - top).abs();
    screens.iter().map(on).min_by(|a, b| way(a).total_cmp(&way(b))).unwrap_or(frame)
}

/// A line for each window: `first` or its id, then x, y, width and height.
fn write(known: &Known) -> String {
    let line = |(id, f): &(Option<u32>, NSRect)| {
        let name = id.map_or_else(|| "first".to_string(), |id| id.to_string());
        format!("{name} {} {} {} {}\n", f.origin.x, f.origin.y, f.size.width, f.size.height)
    };
    known.iter().map(line).collect()
}

/// Leaves out each line that it can't use: the file may hold anything.
fn read(text: &str) -> Known {
    let mut known = Known::new();
    for line in text.lines() {
        let mut words = line.split(' ');
        let id = match words.next() {
            Some("first") => None,
            Some(id) => match id.parse() {
                Ok(id) => Some(id),
                Err(_) => continue,
            },
            None => continue,
        };
        let Ok(numbers) = words.map(str::parse::<f64>).collect::<Result<Vec<f64>, _>>() else { continue };
        let &[x, y, width, height] = &numbers[..] else { continue };
        let is_place = |n: f64| n.abs() <= 100_000.0;
        let is_length = |n: f64| (1.0..=100_000.0).contains(&n);
        if is_place(x) && is_place(y) && is_length(width) && is_length(height) && !known.iter().any(|(other, _)| *other == id) && known.len() < MOST {
            known.push((id, NSRect::new(NSPoint::new(x, y), NSSize::new(width, height))));
        }
    }
    known
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: f64, y: f64, width: f64, height: f64) -> NSRect {
        NSRect::new(NSPoint::new(x, y), NSSize::new(width, height))
    }

    #[test]
    fn reads_what_it_wrote_and_nothing_else() {
        let known = vec![(None, rect(-1200.5, 30.0, 400.0, 300.25)), (Some(0), rect(1.0, 2.0, 3.0, 4.0)), (Some(u32::MAX), rect(0.0, 0.0, 1.0, 1.0))];
        assert_eq!(read(&write(&known)), known);
        let bad = "\nfirst\nfirst 1 2 3\nfirst 1 2 3 4 5\nfirst NaN 0 9 9\nfirst 0 inf 9 9\n7 0 0 0 9\n7 0 0 -5 9\n7 1e300 0 9 9\n-1 0 0 9 9\nx 0 0 9 9\n7  0 0 9 9\n";
        assert_eq!(read(bad), vec![]);
        assert_eq!(read("7 0 0 9 9\n7 1 1 8 8\n"), vec![(Some(7), rect(0.0, 0.0, 9.0, 9.0))]);
    }

    #[test]
    fn a_window_can_always_be_taken_hold_of() {
        let (left, right) = (rect(0.0, 80.0, 1440.0, 790.0), rect(1440.0, 0.0, 1920.0, 1080.0));
        // Where it can be, it stays, also when some of it is off the screen.
        for there in [rect(100.0, 100.0, 600.0, 400.0), rect(-500.0, -200.0, 600.0, 400.0), rect(1400.0, 300.0, 600.0, 400.0)] {
            assert_eq!(fit(there, &[left, right]), there);
        }
        // The right screen is gone.
        assert_eq!(fit(rect(2000.0, 500.0, 600.0, 400.0), &[left]), rect(840.0, 470.0, 600.0, 400.0));
        assert_eq!(fit(rect(2000.0, 0.0, 1900.0, 1080.0), &[left]), rect(0.0, 80.0, 1440.0, 790.0));
        // The title bar is above it, or below.
        assert_eq!(fit(rect(100.0, 700.0, 600.0, 400.0), &[left]), rect(100.0, 470.0, 600.0, 400.0));
        assert_eq!(fit(rect(100.0, -350.0, 600.0, 400.0), &[left]), rect(100.0, 80.0, 600.0, 400.0));
        assert_eq!(fit(rect(5.0, 5.0, 60.0, 40.0), &[]), rect(5.0, 5.0, 60.0, 40.0));
    }
}

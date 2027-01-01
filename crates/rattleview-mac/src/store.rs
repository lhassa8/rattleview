//! Keeps what an app wants to have again in its next run, in a file of its own.

use std::cell::{Cell, RefCell};
use std::io::ErrorKind;
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};
use std::{fs, io};

use block2::RcBlock;
use objc2::MainThreadMarker;
use objc2_app_kit::NSAlert;
use objc2_foundation::{NSBundle, NSString, NSTimer};

use crate::Shell;

/// What the user may lose if the process is killed.
const DELAY: f64 = 1.0;
/// How many earlier days' data to keep.
const DAYS: usize = 10;

pub(crate) struct Store {
    /// None for an app that mustn't keep anything.
    file: Option<PathBuf>,
    /// What the file holds, as far as this run knows.
    held: RefCell<Option<String>>,
    /// A save is on its way.
    soon: Cell<bool>,
    /// The file is there and can't be read, so it mustn't be written over.
    unread: Cell<bool>,
    trouble: RefCell<Option<String>>,
    /// The last save failed, and the user knows.
    pub(crate) failing: Cell<bool>,
    /// Open for as long as this run has the data to itself.
    lock: RefCell<Option<fs::File>>,
    forgotten: Cell<bool>,
}

impl Store {
    pub(crate) fn at(file: Option<PathBuf>) -> Store {
        Store { file, held: RefCell::default(), soon: Cell::new(false), unread: Cell::new(false), trouble: RefCell::default(), failing: Cell::new(false), lock: RefCell::default(), forgotten: Cell::new(false) }
    }

    /// In the user's Library. A build that isn't in a bundle, as `rk run`'s, has
    /// data of its own, so that work on an app can't spoil what it's used for.
    pub(crate) fn of_user(identifier: &str) -> Store {
        let folder = if NSBundle::mainBundle().bundleIdentifier().is_some() { identifier.to_string() } else { format!("{identifier}.dev") };
        let library = std::env::home_dir().map(|home| home.join("Library/Application Support"));
        Store::at(library.map(|library| library.join(folder).join("data.txt")))
    }

    /// Has the data to itself until the process ends, however that happens. False if another run has it.
    pub(crate) fn lock(&self) -> bool {
        let Some(file) = &self.file else { return true };
        let opened = file.parent().map_or(Ok(()), fs::create_dir_all).and_then(|()| fs::File::create(file.with_file_name("lock")));
        // A folder that can't be written to says so when it's saved to.
        let Ok(lock) = opened else { return true };
        // SAFETY: a file that is open.
        let done = unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
        // Some network disks can't lock at all, which is no reason not to run.
        if done != 0 && io::Error::last_os_error().kind() == ErrorKind::WouldBlock {
            return false;
        }
        self.lock.replace(Some(lock));
        true
    }

    /// For checks: starts from nothing.
    pub(crate) fn forget(&self) {
        if let Some(file) = &self.file {
            let _ = fs::remove_file(file);
        }
        self.held.take();
        self.forgotten.set(true);
    }

    /// Whether `forget` was just called: then what the app has is not to be saved.
    pub(crate) fn is_forgotten(&self) -> bool {
        self.forgotten.take()
    }

    /// Where to keep the pictures that the user chose.
    pub(crate) fn pictures(&self) -> Option<PathBuf> {
        Some(self.file.as_ref()?.with_file_name("pictures"))
    }

    /// Where to keep the places of the windows.
    pub(crate) fn windows(&self) -> Option<PathBuf> {
        Some(self.file.as_ref()?.with_file_name("windows.txt"))
    }

    /// Where to keep how the user left the columns of tables.
    pub(crate) fn columns(&self) -> Option<PathBuf> {
        Some(self.file.as_ref()?.with_file_name("columns.txt"))
    }

    /// What an earlier run saved.
    pub(crate) fn restore(&self) -> Option<String> {
        let file = self.file.as_ref()?;
        match fs::read_to_string(file) {
            Ok(text) => {
                // If a new version of the app misreads it, this still has it.
                let _ = fs::copy(file, file.with_file_name("data before.txt"));
                if let Err(e) = keep_day(file, &text, &rattleview::iso(crate::clock::local().day)) {
                    eprintln!("no copy of today's data: {e}");
                }
                self.held.replace(Some(text.clone()));
                Some(text)
            }
            Err(e) if e.kind() == ErrorKind::NotFound => None,
            Err(e) => {
                self.unread.set(true);
                self.trouble.replace(Some(format!("{}: {e}\n\nNothing will be saved in this run, so that the file stays as it is.", file.display())));
                None
            }
        }
    }

    /// Writes `text`, unless the file has it.
    pub(crate) fn save(&self, text: Option<String>) {
        let (Some(file), Some(text)) = (&self.file, text) else { return };
        if self.unread.get() || self.held.borrow().as_ref() == Some(&text) {
            return;
        }
        // Whole or not at all: the old file stays until the new one is written.
        let write = || -> io::Result<()> {
            let new = file.with_file_name("data.new");
            fs::create_dir_all(file.parent().unwrap_or(file))?;
            fs::write(&new, &text)?;
            fs::File::open(&new)?.sync_all()?;
            fs::rename(&new, file)
        };
        match write() {
            Ok(()) => {
                self.held.replace(Some(text));
                self.failing.set(false);
            }
            Err(e) => {
                // Once, and not again each second until it works.
                if !self.failing.replace(true) {
                    self.trouble.replace(Some(format!("{}: {e}\n\nThis app goes on trying.", file.display())));
                    self.say_trouble();
                }
            }
        }
    }

    /// Tells the user what went wrong, if anything did since the last time.
    pub(crate) fn say_trouble(&self) {
        let Some(trouble) = self.trouble.take() else { return };
        eprintln!("{trouble}");
        if std::env::var_os("CHECK").is_none()
            && let Some(mtm) = MainThreadMarker::new()
        {
            let alert = NSAlert::new(mtm);
            alert.setMessageText(&NSString::from_str("This app\u{2019}s data can\u{2019}t be read or saved."));
            alert.setInformativeText(&NSString::from_str(&trouble));
            alert.runModal();
        }
    }
}

/// Another run has the data. Two would write over each other's.
pub(crate) fn say_open_already() {
    let (title, why) = ("This app is open already.", "Two at once would write over each other\u{2019}s data, so this one closes.");
    eprintln!("{title} {why}");
    // `rk run` has said it in the terminal.
    if NSBundle::mainBundle().bundleIdentifier().is_some()
        && let Some(mtm) = MainThreadMarker::new()
    {
        let alert = NSAlert::new(mtm);
        alert.setMessageText(&NSString::from_str(title));
        alert.setInformativeText(&NSString::from_str(why));
        alert.runModal();
    }
}

/// Keeps this text as `day`'s, unless that has one or the last one is the same, and lets go of the oldest.
fn keep_day(file: &Path, text: &str, day: &str) -> io::Result<()> {
    let folder = file.with_file_name("earlier");
    fs::create_dir_all(&folder)?;
    let is_day = |name: &str| name.len() == "2026-01-01.txt".len() && name.ends_with(".txt") && name.starts_with(|c: char| c.is_ascii_digit());
    let mut days: Vec<String> = fs::read_dir(&folder)?.filter_map(|it| it.ok()?.file_name().into_string().ok()).filter(|name| is_day(name)).collect();
    days.sort();
    let today = format!("{day}.txt");
    if days.contains(&today) || days.last().is_some_and(|last| fs::read_to_string(folder.join(last)).is_ok_and(|had| had == text)) {
        return Ok(());
    }
    let new = folder.join("new");
    fs::write(&new, text)?;
    fs::rename(&new, folder.join(&today))?;
    days.push(today);
    days.sort();
    for old in days.iter().rev().skip(DAYS) {
        fs::remove_file(folder.join(old))?;
    }
    Ok(())
}

/// Saves a little later, once for all that happens until then.
pub(crate) fn save_soon(shell: &Shell) {
    if shell.store.file.is_none() || shell.store.soon.replace(true) {
        return;
    }
    let save = RcBlock::new(|_| {
        if let Some(shell) = crate::shell() {
            shell.store.soon.set(false);
            shell.save();
        }
    });
    // SAFETY: the block runs on this thread, the main one, which has the timer.
    unsafe { NSTimer::scheduledTimerWithTimeInterval_repeats_block(DELAY, false, &save) };
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("rattleview-store-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        folder
    }

    #[test]
    fn gives_back_what_it_saved() {
        let file = folder("back").join("a/data.txt");
        let store = Store::at(Some(file.clone()));
        assert_eq!(store.restore(), None);
        for text in ["", "one", "naïve 漢字\r\n\0"] {
            store.save(Some(text.into()));
            assert_eq!(Store::at(Some(file.clone())).restore().as_deref(), Some(text));
        }
        store.save(None);
        assert_eq!(fs::read_to_string(&file).unwrap(), "naïve 漢字\r\n\0");
        store.save(Some("new".into()));
        assert_eq!(fs::read_to_string(file.with_file_name("data before.txt")).unwrap(), "naïve 漢字\r\n\0");
        fs::remove_dir_all(folder("back")).unwrap_or(());
    }

    #[test]
    fn keeps_earlier_days() {
        let file = folder("days").join("data.txt");
        for (day, text) in [("2026-01-01", "a"), ("2026-01-01", "b"), ("2026-01-02", "a"), ("2026-01-03", "c")] {
            keep_day(&file, text, day).unwrap();
        }
        let kept = |day: &str| fs::read_to_string(file.with_file_name("earlier").join(format!("{day}.txt"))).ok();
        // The first of a day, and none for a day that brought nothing new.
        assert_eq!((kept("2026-01-01").as_deref(), kept("2026-01-02"), kept("2026-01-03").as_deref()), (Some("a"), None, Some("c")));
        fs::write(file.with_file_name("earlier").join("mine.txt"), "").unwrap();
        for day in 10..=22 {
            keep_day(&file, &day.to_string(), &format!("2026-01-{day}")).unwrap();
        }
        assert_eq!((kept("2026-01-12"), kept("2026-01-13").as_deref()), (None, Some("13")));
        assert_eq!(fs::read_dir(file.with_file_name("earlier")).unwrap().count(), DAYS + 1);
        fs::remove_dir_all(folder("days")).unwrap_or(());
    }

    #[test]
    fn one_run_at_a_time_has_the_data() {
        let file = folder("lock").join("data.txt");
        let (one, other) = (Store::at(Some(file.clone())), Store::at(Some(file)));
        assert!(one.lock() && !other.lock());
        drop(one);
        assert!(other.lock());
        fs::remove_dir_all(folder("lock")).unwrap_or(());
    }

    #[test]
    fn says_once_that_it_cant_save() {
        let at = folder("full");
        fs::write(&at, "a file where the folder should be").unwrap();
        let store = Store::at(Some(at.join("data.txt")));
        // As after a first failure, which shows an alert.
        store.failing.set(true);
        store.save(Some("a".into()));
        assert!(store.trouble.borrow().is_none() && store.failing.get());
        fs::remove_file(&at).unwrap();
        store.save(Some("a".into()));
        assert!(!store.failing.get());
        assert_eq!(fs::read_to_string(at.join("data.txt")).unwrap(), "a");
        fs::remove_dir_all(at).unwrap();
    }

    /// What `a_killed_app_has_its_last_save` kills: saves texts of one letter each, for as long as it lives.
    #[test]
    #[ignore = "it's run by another test"]
    fn saves_forever() {
        let Some(file) = std::env::var_os("SAVES_TO") else { return };
        let store = Store::at(Some(file.into()));
        for letter in ('a'..='z').cycle() {
            store.save(Some(letter.to_string().repeat(3_000_000)));
        }
    }

    #[test]
    fn a_killed_app_has_its_last_save() {
        let file = folder("killed").join("data.txt");
        let mut letters = std::collections::HashSet::new();
        for turn in 0..40 {
            let mut child = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "store::tests::saves_forever", "--ignored"])
                .env("SAVES_TO", &file)
                .stdout(std::process::Stdio::null())
                .spawn()
                .unwrap();
            // Somewhere else in a save each time.
            std::thread::sleep(std::time::Duration::from_micros(60_000 + turn * 1_313));
            child.kill().unwrap();
            child.wait().unwrap();
            let Ok(text) = fs::read_to_string(&file) else { continue };
            assert_eq!(text.len(), 3_000_000);
            assert!(text.bytes().all(|b| b == text.as_bytes()[0]));
            letters.insert(text.as_bytes()[0]);
        }
        assert!(letters.len() > 2, "it hardly ever saved");
        fs::remove_dir_all(folder("killed")).unwrap_or(());
    }

    #[test]
    fn leaves_a_file_that_it_cant_read() {
        let file = folder("unread").join("data.txt");
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, [0xff, 0xfe]).unwrap();
        let store = Store::at(Some(file.clone()));
        assert_eq!(store.restore(), None);
        assert!(store.trouble.borrow().is_some());
        store.save(Some("new".into()));
        assert_eq!(fs::read(&file).unwrap(), [0xff, 0xfe]);
        fs::remove_dir_all(folder("unread")).unwrap_or(());
    }
}

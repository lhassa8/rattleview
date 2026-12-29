//! Keeps what an app wants to have again in its next run, in a file of its own.

use std::cell::{Cell, RefCell};
use std::io::ErrorKind;
use std::path::PathBuf;
use std::{fs, io};

use block2::RcBlock;
use objc2::MainThreadMarker;
use objc2_app_kit::NSAlert;
use objc2_foundation::{NSBundle, NSString, NSTimer};

use crate::Shell;

/// What the user may lose if the process is killed.
const DELAY: f64 = 1.0;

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
}

impl Store {
    pub(crate) fn at(file: Option<PathBuf>) -> Store {
        Store { file, held: RefCell::default(), soon: Cell::new(false), unread: Cell::new(false), trouble: RefCell::default() }
    }

    /// In the user's Library. A build that isn't in a bundle, as `rk run`'s, has
    /// data of its own, so that work on an app can't spoil what it's used for.
    pub(crate) fn of_user(identifier: &str) -> Store {
        let folder = if NSBundle::mainBundle().bundleIdentifier().is_some() { identifier.to_string() } else { format!("{identifier}.dev") };
        let library = std::env::home_dir().map(|home| home.join("Library/Application Support"));
        Store::at(library.map(|library| library.join(folder).join("data.txt")))
    }

    /// Where to keep the pictures that the user chose.
    pub(crate) fn pictures(&self) -> Option<PathBuf> {
        Some(self.file.as_ref()?.with_file_name("pictures"))
    }

    /// Where to keep the places of the windows.
    pub(crate) fn windows(&self) -> Option<PathBuf> {
        Some(self.file.as_ref()?.with_file_name("windows.txt"))
    }

    /// What an earlier run saved.
    pub(crate) fn restore(&self) -> Option<String> {
        let file = self.file.as_ref()?;
        match fs::read_to_string(file) {
            Ok(text) => {
                // If a new version of the app misreads it, this still has it.
                let _ = fs::copy(file, file.with_file_name("data before.txt"));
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
            }
            Err(e) => {
                self.trouble.replace(Some(format!("{}: {e}", file.display())));
                self.say_trouble();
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
        let folder = std::env::temp_dir().join(format!("rattlekit-store-{}-{name}", std::process::id()));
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

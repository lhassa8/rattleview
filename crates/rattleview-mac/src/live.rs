//! What a run that `rk live` started does differently: it quits when that says so, and the runs after the
//! first don't take the keyboard from the user's editor.

use std::io::Read;

use block2::RcBlock;
use objc2_foundation::NSOperationQueue;

const NAME: &str = "RATTLEVIEW_LIVE";

pub(crate) fn is_again() -> bool {
    std::env::var(NAME).is_ok_and(|live| live == "again")
}

/// Saves and quits once `rk live` lets go of this process's input, which it also does when it ends itself.
pub(crate) fn watch() {
    if std::env::var_os(NAME).is_none() {
        return;
    }
    std::thread::spawn(|| {
        let mut rest = Vec::new();
        let _ = std::io::stdin().read_to_end(&mut rest);
        let quit = RcBlock::new(|| {
            // On the main thread, the only one that has it.
            if let Some(shell) = crate::shell() {
                shell.save();
            }
            std::process::exit(0);
        });
        // SAFETY: the block takes nothing with it to the main thread.
        unsafe { NSOperationQueue::mainQueue().addOperationWithBlock(&quit) };
    });
}

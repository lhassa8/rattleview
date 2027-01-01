//! Opens a web page or a new email for the app, in the program that the user has for it.

use std::cell::RefCell;

use objc2_app_kit::NSWorkspace;
use objc2_foundation::{NSString, NSURL};

use crate::shell;

thread_local! {
    /// What was opened last, during checks.
    static OPENED: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// Whether an app may open it. Others could start a program or show a file, which nobody would expect of a link.
fn is_allowed(address: &str) -> bool {
    let Some((scheme, rest)) = address.split_once(':') else { return false };
    match scheme.to_ascii_lowercase().as_str() {
        "https" | "http" => rest.strip_prefix("//").is_some_and(|rest| !rest.is_empty() && !rest.starts_with(['/', '?', '#'])),
        "mailto" => !rest.is_empty(),
        _ => false,
    }
}

pub(crate) fn open(address: &str) {
    let url = NSURL::URLWithString(&NSString::from_str(address)).filter(|_| is_allowed(address));
    let Some(url) = url else {
        eprintln!("rattleview: didn\u{2019}t open {address:?}. An address in `opens` has to start with https://, http:// or mailto:");
        return;
    };
    if shell().is_some_and(|shell| shell.is_checking()) {
        // Nobody wants a browser full of pages from checks.
        OPENED.replace(Some(address.to_string()));
    } else if !NSWorkspace::sharedWorkspace().openURL(&url) {
        eprintln!("rattleview: macOS couldn\u{2019}t open {address:?}");
    }
}

/// For checks: what was opened since this was last asked, so that an old visit can't pass for a new one.
pub(crate) fn opened() -> Option<String> {
    OPENED.take()
}

#[cfg(test)]
mod tests {
    use super::is_allowed;

    #[test]
    fn only_pages_and_emails_open() {
        for good in ["https://rattleview.com", "HTTP://example.com/a?b=c", "mailto:someone@example.com"] {
            assert!(is_allowed(good), "{good}");
        }
        for bad in ["", "rattleview.com", "https:", "https://", "https:///etc", "file:///etc/hosts", "javascript:alert(1)", "x-apple.systempreferences:", "/bin/sh", "mailto:"] {
            assert!(!is_allowed(bad), "{bad}");
        }
    }
}

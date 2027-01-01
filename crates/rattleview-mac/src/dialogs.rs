//! The question that an app has for the user, as a sheet on the window that they are in.

use std::cell::{Cell, RefCell};
use std::path::Path;

use block2::RcBlock;
use std::ffi::c_void;

use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, Message, define_class, msg_send, sel};
use objc2::rc::Retained;
use objc2_app_kit::{NSAlert, NSAlertFirstButtonReturn, NSApplication, NSBeep, NSModalResponse, NSModalResponseOK, NSOpenPanel, NSPrintOperation, NSRequestUserAttentionType, NSSavePanel, NSWindow};
use objc2_foundation::{NSArray, NSObject, NSString, NSStringEncoding};
use rattleview::{Dialog, Event};

use crate::{send, shell};

/// UTF-8, as Foundation calls it.
const UTF8: NSStringEncoding = 4;

enum Sheet {
    Alert(Retained<NSAlert>),
    Panel(Retained<NSSavePanel>),
    /// The print dialog is AppKit's own sheet. The other is who hears how it ended.
    Print(Retained<NSPrintOperation>, Retained<Printer>),
    /// A file panel that isn't made: see `opens_panels`. In checks, nor is a print dialog, which would look for printers.
    Unseen,
}

define_class!(
    /// Hears how a print dialog ended.
    // SAFETY: NSObject has no rules for subclasses, and this has no Drop.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "RattleViewPrinter"]
    #[ivars = u64]
    struct Printer;

    impl Printer {
        #[unsafe(method(printOperationDidRun:success:contextInfo:))]
        fn did_run(&self, _operation: &NSPrintOperation, success: bool, _context: *mut c_void) {
            if let Some(shell) = shell() {
                shell.dialogs.printed(*self.ivars(), success);
            }
        }
    }
);

/// Another process shows file panels, and takes a second for it. `rk check` opens them, and `rk shake` doesn't.
/// In a sandbox, macOS ends an app that only makes one.
fn opens_panels() -> bool {
    crate::shake::wanted().is_none() && std::env::var_os("CHECK").is_none_or(|how| how != "sandbox")
}

impl Sheet {
    fn window(&self) -> Option<Retained<NSWindow>> {
        match self {
            Sheet::Alert(alert) => Some(alert.window()),
            Sheet::Panel(panel) => Some(Retained::into_super(Retained::into_super(panel.clone()))),
            Sheet::Print(..) | Sheet::Unseen => None,
        }
    }
}

#[derive(Default)]
pub(crate) struct Dialogs {
    /// What shows, until it's answered.
    shown: RefCell<Option<(Dialog, Sheet, Retained<NSWindow>)>>,
    /// The number of the last question: an answer to an earlier one is late.
    number: Cell<u64>,
}

impl Dialogs {
    /// `window` is where a new one shows.
    pub(crate) fn show(&self, dialog: Option<Dialog>, window: &NSWindow) {
        if self.shown.borrow().as_ref().map(|(d, ..)| d) == dialog.as_ref() {
            return;
        }
        self.number.set(self.number.get() + 1);
        self.end();
        let Some(dialog) = dialog else { return };
        let app = NSApplication::sharedApplication(window.mtm());
        if !app.isActive() && std::env::var_os("CHECK").is_none() {
            // As when a timer ends while the user is in another app.
            app.requestUserAttention(NSRequestUserAttentionType::InformationalRequest);
            NSBeep();
        }
        let number = self.number.get();
        let answered = RcBlock::new(move |response: NSModalResponse| {
            if let Some(shell) = shell() {
                shell.dialogs.answered(number, response);
            }
        });
        let mtm = window.mtm();
        let sheet = match &dialog {
            Dialog::Ask { title, message, choices, .. } => {
                let alert = NSAlert::new(mtm);
                alert.setMessageText(&NSString::from_str(title));
                alert.setInformativeText(&NSString::from_str(message));
                for choice in choices {
                    alert.addButtonWithTitle(&NSString::from_str(choice));
                }
                Sheet::Alert(alert)
            }
            Dialog::Picture { .. } | Dialog::Open { .. } | Dialog::Save { .. } | Dialog::Pdf { .. } if !opens_panels() => Sheet::Unseen,
            Dialog::Print { .. } if std::env::var_os("CHECK").is_some() => Sheet::Unseen,
            Dialog::Print { paper, .. } => {
                let printer = Printer::alloc(mtm).set_ivars(number);
                // SAFETY: NSObject's init.
                Sheet::Print(crate::paper::printing(paper, mtm), unsafe { msg_send![super(printer), init] })
            }
            Dialog::Pdf { name, .. } => {
                let panel = NSSavePanel::savePanel(mtm);
                panel.setNameFieldStringValue(&NSString::from_str(name));
                // Its successor needs another framework, and does the same.
                #[allow(deprecated)]
                panel.setAllowedFileTypes(Some(&NSArray::from_retained_slice(&[NSString::from_str("pdf")])));
                Sheet::Panel(panel)
            }
            Dialog::Picture { .. } => {
                let panel = NSOpenPanel::openPanel(mtm);
                // Its successor needs another framework, and does the same.
                #[allow(deprecated)]
                panel.setAllowedFileTypes(Some(&NSArray::from_retained_slice(&[NSString::from_str("public.image")])));
                Sheet::Panel(Retained::into_super(panel))
            }
            Dialog::Open { .. } => Sheet::Panel(Retained::into_super(NSOpenPanel::openPanel(mtm))),
            Dialog::Save { name, .. } => {
                let panel = NSSavePanel::savePanel(mtm);
                panel.setNameFieldStringValue(&NSString::from_str(name));
                Sheet::Panel(panel)
            }
        };
        match &sheet {
            Sheet::Alert(alert) => alert.beginSheetModalForWindow_completionHandler(window, Some(&answered)),
            Sheet::Unseen => {}
            Sheet::Panel(panel) => panel.beginSheetModalForWindow_completionHandler(window, &answered),
            // SAFETY: `Printer` has this method, and lives as long as the question shows.
            Sheet::Print(operation, printer) => unsafe {
                operation.runOperationModalForWindow_delegate_didRunSelector_contextInfo(window, Some(printer), Some(sel!(printOperationDidRun:success:contextInfo:)), std::ptr::null_mut());
            },
        }
        self.shown.replace(Some((dialog, sheet, window.retain())));
    }

    /// Takes the sheet away with no answer.
    fn end(&self) -> Option<Dialog> {
        // Taken out first: ending it calls back.
        let (dialog, sheet, window) = self.shown.take()?;
        let on_it = match &sheet {
            Sheet::Print(..) => window.attachedSheet(),
            _ => sheet.window().filter(|_| window.attachedSheet().is_some()),
        };
        if let Some(sheet) = on_it {
            window.endSheet(&sheet);
            sheet.orderOut(None);
        }
        Some(dialog)
    }

    /// `window` is about to close. A question on it that still waits then shows on another.
    pub(crate) fn leave(&self, window: &NSWindow) {
        if self.shown.borrow().as_ref().is_some_and(|(.., on)| &**on == window) {
            self.number.set(self.number.get() + 1);
            self.end();
        }
    }

    pub(crate) fn number(&self) -> u64 {
        self.number.get()
    }

    /// Whether that question still has no answer.
    pub(crate) fn waits(&self, number: u64) -> bool {
        self.number.get() == number && self.shown.borrow().is_some()
    }

    /// The window that it shows on.
    pub(crate) fn window(&self) -> Option<Retained<NSWindow>> {
        self.shown.borrow().as_ref().map(|(.., window)| window.clone())
    }

    /// The question that shows now.
    pub(crate) fn now(&self) -> Option<Dialog> {
        self.shown.borrow().as_ref().map(|(dialog, ..)| dialog.clone())
    }

    fn answered(&self, number: u64, response: NSModalResponse) {
        if number != self.number.get() {
            return;
        }
        let Some((dialog, sheet, _)) = self.shown.take() else { return };
        match (dialog, sheet) {
            (Dialog::Ask { id, choices, .. }, _) => {
                let choice = usize::try_from(response - NSAlertFirstButtonReturn).unwrap_or(0);
                // With no choices, AppKit has its own OK button.
                send(Event::Answer { id, choice: choice.min(choices.len().saturating_sub(1)) });
            }
            (dialog, Sheet::Panel(panel)) => {
                let path = panel.URL().filter(|_| response == NSModalResponseOK).and_then(|url| url.path());
                finish(dialog, path.map(|p| p.to_string()));
            }
            _ => {}
        }
    }

    /// The print dialog is gone: the pages were printed, or the user didn't want to.
    fn printed(&self, number: u64, success: bool) {
        if number != self.number.get() {
            return;
        }
        if let Some((Dialog::Print { id, .. }, ..)) = self.shown.take() {
            send(if success { Event::Printed { id } } else { Event::Canceled { id } });
        }
    }

    /// Answers a question to print as if the user did.
    pub(crate) fn print(&self) -> bool {
        if !matches!(&*self.shown.borrow(), Some((Dialog::Print { .. }, ..))) {
            return false;
        }
        self.number.set(self.number.get() + 1);
        if let Some(Dialog::Print { id, .. }) = self.end() {
            send(Event::Printed { id });
        }
        true
    }

    /// Answers a file question as if the user chose `path` in its panel.
    pub(crate) fn choose_file(&self, path: &Path) -> bool {
        if !matches!(&*self.shown.borrow(), Some((Dialog::Open { .. } | Dialog::Save { .. } | Dialog::Picture { .. } | Dialog::Pdf { .. }, ..))) {
            return false;
        }
        self.number.set(self.number.get() + 1);
        let Some(dialog) = self.end() else { return false };
        finish(dialog, Some(path.display().to_string()));
        true
    }

    /// Clicks a choice of the question that shows: whether there is one.
    pub(crate) fn answer(&self, title: &str) -> bool {
        let button = match &*self.shown.borrow() {
            Some((_, Sheet::Alert(alert), _)) => alert.buttons().iter().find(|b| b.title().to_string() == title),
            _ => None,
        };
        if let Some(button) = &button {
            // SAFETY: no sender.
            unsafe { button.performClick(None) };
        }
        button.is_some()
    }
}

/// Reads or writes the chosen file, and tells the app.
pub(crate) fn finish(dialog: Dialog, path: Option<String>) {
    let name = |path: &str| Path::new(path).file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    send(match (dialog, path) {
        (Dialog::Ask { .. } | Dialog::Print { .. }, _) => return,
        (Dialog::Open { id } | Dialog::Save { id, .. } | Dialog::Picture { id } | Dialog::Pdf { id, .. }, None) => Event::Canceled { id },
        (Dialog::Pdf { id, paper, .. }, Some(path)) => {
            let Some(mtm) = MainThreadMarker::new() else { return };
            // Atomically, as a text is written.
            let written = crate::paper::pdf(&paper, mtm).and_then(|data| if data.writeToFile_atomically(&NSString::from_str(&path), true) { Ok(()) } else { Err("The file can\u{2019}t be written there.".to_string()) });
            match written {
                Ok(()) => Event::Saved { id, name: name(&path) },
                Err(message) => Event::Failed { id, message },
            }
        }
        (Dialog::Picture { id }, Some(path)) => match shell().map(|s| s.pictures.choose(Path::new(&path))) {
            Some(Ok(name)) => Event::Pictured { id, name },
            Some(Err(message)) => Event::Failed { id, message },
            None => return,
        },
        (Dialog::Open { id }, Some(path)) => match std::fs::read_to_string(&path) {
            Ok(text) => Event::Opened { id, name: name(&path), text },
            Err(e) => Event::Failed { id, message: e.to_string() },
        },
        (Dialog::Save { id, text, .. }, Some(path)) => {
            // Atomically: a failure leaves the old file as it was.
            let written = NSString::from_str(&text).writeToFile_atomically_encoding_error(&NSString::from_str(&path), true, UTF8);
            match written {
                Ok(()) => Event::Saved { id, name: name(&path) },
                Err(e) => Event::Failed { id, message: e.localizedDescription().to_string() },
            }
        }
    });
}

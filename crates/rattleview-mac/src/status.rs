//! What an app shows in the menu bar's right end.

use std::cell::RefCell;

use objc2::rc::Retained;
use objc2::{MainThreadMarker, sel};
use objc2_app_kit::{NSAccessibility, NSApplication, NSApplicationActivationPolicy, NSCellImagePosition, NSMenu, NSMenuItem, NSStatusBar, NSStatusItem};
use objc2_foundation::{NSProcessInfo, NSString};
use rattleview::Status;

use crate::menus;
use crate::views::{Target, keep, symbol_image};

/// AppKit's, for as wide as what it shows.
const ANY_WIDTH: f64 = -1.0;

#[derive(Default)]
pub(crate) struct Bar(RefCell<Option<Shown>>);

struct Shown {
    status: Status,
    item: Retained<NSStatusItem>,
    menu: Retained<NSMenu>,
}

impl Bar {
    /// Whether the app is only in the menu bar.
    pub(crate) fn is_home(&self) -> bool {
        self.0.borrow().as_ref().is_some_and(|shown| !shown.status.dock)
    }

    /// Brings it up to date: whether the app has just come to the Dock from there.
    pub(crate) fn show(&self, new: Option<Status>, mtm: MainThreadMarker) -> bool {
        if self.0.borrow().as_ref().map(|shown| &shown.status) == new.as_ref() {
            return false;
        }
        let was_home = self.is_home();
        // Not borrowed while AppKit runs.
        let old = self.0.take();
        if let Some(status) = new {
            let there = old.map(|old| (old.item, old.menu, Some(old.status)));
            let (item, menu, before) = there.unwrap_or_else(|| {
                let menu = NSMenu::new(mtm);
                menu.setAutoenablesItems(false);
                let item = NSStatusBar::systemStatusBar().statusItemWithLength(ANY_WIDTH);
                item.setMenu(Some(&menu));
                (item, menu, None)
            });
            if let Some(button) = item.button(mtm) {
                let image = symbol_image(&status.symbol, &status.words);
                // Never nothing at all, which the user couldn't click.
                let image = if image.is_none() && status.title.is_empty() { symbol_image("questionmark.square.dashed", &status.words) } else { image };
                button.setImagePosition(if status.title.is_empty() { NSCellImagePosition::ImageOnly } else { NSCellImagePosition::ImageLeading });
                button.setImage(image.as_deref());
                button.setTitle(&NSString::from_str(&status.title));
                // It says the title too, which may be what changes.
                let words = if status.title.is_empty() { status.words.clone() } else { format!("{}, {}", status.words, status.title) };
                button.setAccessibilityLabel(Some(&NSString::from_str(&words)));
            }
            // The user may have it open.
            if before.is_none_or(|before| before.items != status.items) {
                fill(&menu, &status, mtm);
            }
            self.0.replace(Some(Shown { status, item, menu }));
        } else if let Some(old) = old {
            NSStatusBar::systemStatusBar().removeStatusItem(&old.item);
        }
        let is_home = self.is_home();
        if is_home != was_home {
            let policy = if is_home { NSApplicationActivationPolicy::Accessory } else { NSApplicationActivationPolicy::Regular };
            NSApplication::sharedApplication(mtm).setActivationPolicy(policy);
        }
        was_home && !is_home
    }

    pub(crate) fn menu(&self) -> Option<Retained<NSMenu>> {
        self.0.borrow().as_ref().map(|shown| shown.menu.clone())
    }

    /// For checks: the title as AppKit has it.
    pub(crate) fn title(&self, mtm: MainThreadMarker) -> Option<String> {
        let item = self.0.borrow().as_ref()?.item.clone();
        Some(item.button(mtm)?.title().to_string())
    }
}

/// The app's items, and then the kit's own.
fn fill(menu: &NSMenu, status: &Status, mtm: MainThreadMarker) {
    menu.removeAllItems();
    menus::fill(menu, &status.items, 0, mtm);
    if !status.items.is_empty() {
        menu.addItem(&NSMenuItem::separatorItem(mtm));
    }
    let name = NSProcessInfo::processInfo().processName();
    let target = Target::new(0, 0, 0, mtm);
    // SAFETY: `Target` has the first action, and lives as long as the item (`keep`). The other is AppKit's own.
    unsafe {
        let open = menu.addItemWithTitle_action_keyEquivalent(&NSString::from_str(&format!("Open {name}")), Some(sel!(open:)), &NSString::new());
        open.setTarget(Some(&target));
        keep(&open, &target);
        menu.addItemWithTitle_action_keyEquivalent(&NSString::from_str(&format!("Quit {name}")), Some(sel!(terminate:)), &NSString::from_str("q"));
    }
}

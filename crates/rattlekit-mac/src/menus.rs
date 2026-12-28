//! The menu bar: the Mac's own menus, and the app's.

use objc2::rc::Retained;
use objc2::runtime::Sel;
use objc2::{MainThreadMarker, MainThreadOnly, sel};
use objc2_app_kit::{NSApplication, NSMenu, NSMenuItem};
use objc2_foundation::{NSProcessInfo, NSString};
use rattlekit::Menu;

use crate::views::{Target, keep};

/// The app's menus go between Edit and Window, but its File menu before Edit.
/// Edit is always there: without it, ⌘C and ⌘V do nothing in a text field.
pub(crate) fn show(menus: &[Menu], mtm: MainThreadMarker) {
    let bar = NSMenu::new(mtm);
    let name = NSProcessInfo::processInfo().processName().to_string();
    let (hide, quit) = (format!("Hide {name}"), format!("Quit {name}"));
    let standard = |title: &str, items: &[(&str, Sel, &str)]| {
        let menu = NSMenu::initWithTitle(NSMenu::alloc(mtm), &NSString::from_str(title));
        for (title, action, key) in items {
            // SAFETY: standard actions, which AppKit sends along the responder chain.
            unsafe { menu.addItemWithTitle_action_keyEquivalent(&NSString::from_str(title), Some(*action), &NSString::from_str(key)) };
        }
        add(&bar, &menu, mtm);
    };
    standard(&name, &[(&hide, sel!(hide:), "h"), (&quit, sel!(terminate:), "q")]);
    let is_file = |menu: &&Menu| menu.title == "File";
    menus.iter().filter(is_file).for_each(|m| add(&bar, &own(m, mtm), mtm));
    standard("Edit", &[("Undo", sel!(undo:), "z"), ("Redo", sel!(redo:), "Z"), ("Cut", sel!(cut:), "x"), ("Copy", sel!(copy:), "c"), ("Paste", sel!(paste:), "v"), ("Select All", sel!(selectAll:), "a")]);
    menus.iter().filter(|m| !is_file(m)).for_each(|m| add(&bar, &own(m, mtm), mtm));
    standard("Window", &[("Close", sel!(performClose:), "w"), ("Minimize", sel!(performMiniaturize:), "m")]);
    NSApplication::sharedApplication(mtm).setMainMenu(Some(&bar));
}

fn add(bar: &NSMenu, menu: &NSMenu, mtm: MainThreadMarker) {
    let item = NSMenuItem::new(mtm);
    item.setSubmenu(Some(menu));
    bar.addItem(&item);
}

fn own(menu: &Menu, mtm: MainThreadMarker) -> Retained<NSMenu> {
    let native = NSMenu::initWithTitle(NSMenu::alloc(mtm), &NSString::from_str(&menu.title));
    // The app says which can be chosen.
    native.setAutoenablesItems(false);
    for item in &menu.items {
        if item.title.is_empty() {
            native.addItem(&NSMenuItem::separatorItem(mtm));
            continue;
        }
        let target = Target::new(item.id, 0, 0, mtm);
        // SAFETY: `Target` has the action, and lives as long as the item (`keep`).
        let choice = unsafe {
            let choice = native.addItemWithTitle_action_keyEquivalent(&NSString::from_str(&item.title), Some(sel!(choose:)), &NSString::from_str(&item.key));
            choice.setTarget(Some(&target));
            choice
        };
        choice.setEnabled(item.enabled);
        keep(&choice, &target);
    }
    native
}

/// Chooses the app's own item with this title: whether there is one that can be chosen.
pub(crate) fn choose(title: &str, mtm: MainThreadMarker) -> bool {
    let Some(bar) = NSApplication::sharedApplication(mtm).mainMenu() else { return false };
    for menu in bar.itemArray().iter().filter_map(|item| item.submenu()) {
        for (at, item) in menu.itemArray().iter().enumerate() {
            // The Mac's own items have another action, such as Quit.
            if item.title().to_string() == title && item.action() == Some(sel!(choose:)) {
                if item.isEnabled() {
                    menu.performActionForItemAtIndex(at as isize);
                }
                return item.isEnabled();
            }
        }
    }
    false
}

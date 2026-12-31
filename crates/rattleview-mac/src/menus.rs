//! The menu bar: the Mac's own menus, and the app's.

use objc2::rc::Retained;
use objc2::runtime::Sel;
use objc2::{MainThreadMarker, MainThreadOnly, sel};
use objc2_app_kit::{NSApplication, NSEventModifierFlags, NSMenu, NSMenuItem};
use objc2_foundation::{NSProcessInfo, NSString};
use rattleview::{Item, Menu};

use crate::views::{Target, keep};

/// The app's menus go between Edit and Window, but its File menu before Edit.
/// Edit is always there: without it, ⌘C and ⌘V do nothing in a text field.
pub(crate) fn show(menus: &[Menu], mtm: MainThreadMarker) {
    let bar = NSMenu::new(mtm);
    let name = NSProcessInfo::processInfo().processName().to_string();
    let (about, hide, quit) = (format!("About {name}"), format!("Hide {name}"), format!("Quit {name}"));
    let standard = |title: &str, items: &[(&str, Sel, &str)]| {
        let menu = NSMenu::initWithTitle(NSMenu::alloc(mtm), &NSString::from_str(title));
        for (title, action, key) in items {
            if title.is_empty() {
                menu.addItem(&NSMenuItem::separatorItem(mtm));
                continue;
            }
            // SAFETY: standard actions, which AppKit sends along the responder chain.
            let item = unsafe { menu.addItemWithTitle_action_keyEquivalent(&NSString::from_str(title), Some(*action), &NSString::from_str(key)) };
            // Those that the Mac gives with another key too.
            if *action == sel!(hideOtherApplications:) {
                item.setKeyEquivalentModifierMask(NSEventModifierFlags::Command | NSEventModifierFlags::Option);
            } else if *action == sel!(toggleFullScreen:) {
                item.setKeyEquivalentModifierMask(NSEventModifierFlags::Command | NSEventModifierFlags::Control);
            }
        }
        add(&bar, &menu, mtm);
        menu
    };
    let line = ("", sel!(terminate:), "");
    standard(&name, &[
        (&about, sel!(orderFrontStandardAboutPanel:), ""), line,
        (&hide, sel!(hide:), "h"), ("Hide Others", sel!(hideOtherApplications:), "h"), ("Show All", sel!(unhideAllApplications:), ""), line,
        (&quit, sel!(terminate:), "q"),
    ]);
    let is_file = |menu: &&Menu| menu.title == "File";
    menus.iter().filter(is_file).for_each(|m| add(&bar, &own(m, mtm), mtm));
    standard("Edit", &[("Undo", sel!(undo:), "z"), ("Redo", sel!(redo:), "Z"), ("Cut", sel!(cut:), "x"), ("Copy", sel!(copy:), "c"), ("Paste", sel!(paste:), "v"), ("Select All", sel!(selectAll:), "a")]);
    menus.iter().filter(|m| !is_file(m)).for_each(|m| add(&bar, &own(m, mtm), mtm));
    let window = standard("Window", &[
        ("Close", sel!(performClose:), "w"), ("Minimize", sel!(performMiniaturize:), "m"), ("Zoom", sel!(performZoom:), ""), ("Enter Full Screen", sel!(toggleFullScreen:), "f"), line,
        ("Bring All to Front", sel!(arrangeInFront:), ""),
    ]);
    let app = NSApplication::sharedApplication(mtm);
    app.setMainMenu(Some(&bar));
    // AppKit then lists the open windows in it.
    app.setWindowsMenu(Some(&window));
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
    fill(&native, &menu.items, 0, mtm);
    native
}

/// Adds the app's own items, whose clicks are of this one of its many like it, or 0.
pub(crate) fn fill(native: &NSMenu, items: &[Item], of: u32, mtm: MainThreadMarker) {
    for item in items {
        if item.title.is_empty() {
            native.addItem(&NSMenuItem::separatorItem(mtm));
            continue;
        }
        let target = Target::new(item.id, of, 0, mtm);
        // SAFETY: `Target` has the action, and lives as long as the item (`keep`).
        let choice = unsafe {
            let choice = native.addItemWithTitle_action_keyEquivalent(&NSString::from_str(&item.title), Some(sel!(choose:)), &NSString::from_str(&item.key));
            choice.setTarget(Some(&target));
            choice
        };
        choice.setEnabled(item.enabled);
        keep(&choice, &target);
    }
}

/// The items of a menu that can be chosen now.
pub(crate) fn offered(menu: &NSMenu) -> Vec<String> {
    menu.itemArray().iter().filter(|item| item.isEnabled() && !item.isSeparatorItem()).map(|item| item.title().to_string()).collect()
}

/// Chooses the item with this title of a view's own menu: whether there is one that can be chosen.
pub(crate) fn choose_in(menu: &NSMenu, title: &str) -> bool {
    let at = menu.itemArray().iter().position(|item| item.title().to_string() == title && item.isEnabled() && !item.isSeparatorItem());
    if let Some(at) = at {
        menu.performActionForItemAtIndex(at as isize);
    }
    at.is_some()
}

/// Chooses the app's own item with this title: whether there is one that can be chosen.
pub(crate) fn choose(title: &str, mtm: MainThreadMarker) -> bool {
    let bar = NSApplication::sharedApplication(mtm).mainMenu();
    let mut all: Vec<Retained<NSMenu>> = bar.iter().flat_map(|bar| bar.itemArray()).filter_map(|item| item.submenu()).collect();
    all.extend(crate::shell().and_then(|shell| shell.bar.menu()));
    for menu in all {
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

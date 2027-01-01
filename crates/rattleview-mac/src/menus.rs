//! The menu bar: the Mac's own menus, and the app's.

use objc2::rc::Retained;
use objc2::runtime::Sel;
use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{NSApplication, NSEventModifierFlags, NSMenu, NSMenuItem, NSTextView};
use objc2_foundation::{NSObject, NSObjectProtocol, NSProcessInfo, NSString, NSUndoManager};
use rattleview::{Event, Item, Menu};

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
    let edit = standard("Edit", &[
        ("Undo", sel!(takeBack:), "z"), ("Redo", sel!(doAgain:), "Z"), line,
        ("Cut", sel!(cut:), "x"), ("Copy", sel!(copy:), "c"), ("Paste", sel!(paste:), "v"), ("Select All", sel!(selectAll:), "a"),
    ]);
    // These two are the kit's own: the user's typing first, and then what the app can take back.
    // SAFETY: NSObject's init.
    let undoer: Retained<Undoer> = unsafe { msg_send![Undoer::alloc(mtm), init] };
    for item in edit.itemArray().iter().take(2) {
        // SAFETY: `Undoer` has both actions, and lives as long as the item (`keep`).
        unsafe { item.setTarget(Some(&undoer)) };
        keep(&item, &undoer);
    }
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

/// What Edit > Undo would do now, or Redo.
enum Back {
    /// Take back what the user typed, in the field or the editor that they are in.
    Typing(Retained<NSUndoManager>, Retained<NSTextView>),
    /// Something of the app's, by this name.
    App(String),
    Nothing,
}

fn back(again: bool) -> Back {
    let Some(shell) = crate::shell() else { return Back::Nothing };
    // A question wants its answer first.
    if shell.dialogs.now().is_some() {
        return Back::Nothing;
    }
    let panes = shell.panes();
    let window = panes.iter().find(|pane| pane.id == shell.used.get()).map_or_else(|| shell.main.window.clone(), |pane| pane.window.clone());
    let typing = window.firstResponder().and_then(|first| first.downcast::<NSTextView>().ok()).and_then(|view| Some((view.undoManager()?, view)));
    match typing.filter(|(typing, _)| if again { typing.canRedo() } else { typing.canUndo() }) {
        Some((typing, view)) => Back::Typing(typing, view),
        None => shell.undoes(again).map_or(Back::Nothing, Back::App),
    }
}

define_class!(
    /// What Edit > Undo and Edit > Redo call.
    // SAFETY: NSObject has no rules for subclasses, and this has no Drop.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "RattleViewUndoer"]
    struct Undoer;

    unsafe impl NSObjectProtocol for Undoer {}

    impl Undoer {
        #[unsafe(method(takeBack:))]
        fn take_back(&self, _sender: &NSMenuItem) {
            go_back(false);
        }

        #[unsafe(method(doAgain:))]
        fn do_again(&self, _sender: &NSMenuItem) {
            go_back(true);
        }

        /// AppKit asks before it shows the menu, and before it takes ⌘Z for it.
        #[unsafe(method(validateMenuItem:))]
        fn validate(&self, item: &NSMenuItem) -> bool {
            let again = item.action() == Some(sel!(doAgain:));
            let (verb, now) = (if again { "Redo" } else { "Undo" }, back(again));
            let title = match &now {
                Back::Typing(..) => format!("{verb} Typing"),
                Back::App(what) if !what.is_empty() => format!("{verb} {what}"),
                _ => verb.to_string(),
            };
            item.setTitle(&NSString::from_str(&title));
            !matches!(now, Back::Nothing)
        }
    }
);

fn go_back(again: bool) {
    match back(again) {
        Back::Typing(typing, view) => {
            if again { typing.redo() } else { typing.undo() }
            // AppKit changes the text and tells nobody. Without this, the app would keep what was typed, and put it
            // back with the next thing that happens.
            view.didChangeText();
        }
        Back::App(_) => crate::send(if again { Event::Redo } else { Event::Undo }),
        Back::Nothing => {}
    }
}

/// Edit > Undo, or Redo: its menu, its place there and the item, brought up to date as before the user sees it.
fn edit_item(again: bool, mtm: MainThreadMarker) -> Option<(Retained<NSMenu>, usize, Retained<NSMenuItem>)> {
    let action = if again { sel!(doAgain:) } else { sel!(takeBack:) };
    let bar = NSApplication::sharedApplication(mtm).mainMenu()?;
    for menu in bar.itemArray().iter().filter_map(|item| item.submenu()) {
        menu.update();
        if let Some((at, item)) = menu.itemArray().iter().enumerate().find(|(_, item)| item.action() == Some(action)) {
            return Some((menu, at, item));
        }
    }
    None
}

/// For checks: what Edit > Undo takes back now, or Redo does again, by the item's own title. None if it can't be chosen.
pub(crate) fn offers_back(again: bool, mtm: MainThreadMarker) -> Option<String> {
    let (_, _, item) = edit_item(again, mtm)?;
    let title = item.title().to_string();
    let what = title.strip_prefix(if again { "Redo" } else { "Undo" }).unwrap_or(&title).trim_start().to_string();
    item.isEnabled().then_some(what)
}

/// For checks: chooses Edit > Undo, or Redo. Whether it could be chosen.
pub(crate) fn choose_back(again: bool, mtm: MainThreadMarker) -> bool {
    let Some((menu, at, item)) = edit_item(again, mtm) else { return false };
    if item.isEnabled() {
        menu.performActionForItemAtIndex(at as isize);
    }
    item.isEnabled()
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

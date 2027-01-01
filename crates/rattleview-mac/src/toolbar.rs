//! A window's toolbar: the buttons that the app says, beside the window's title.

use std::cell::RefCell;

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, Message, define_class, msg_send, sel};
use objc2_app_kit::{NSApplication, NSToolbar, NSToolbarDelegate, NSToolbarDisplayMode, NSToolbarFlexibleSpaceItemIdentifier, NSToolbarItem, NSToolbarItemIdentifier, NSWindow};
use objc2_foundation::{NSArray, NSObject, NSObjectProtocol, NSString};
use rattleview::{Event, Tool};

use crate::send;
use crate::views::symbol_image;

define_class!(
    /// What AppKit asks about a toolbar's buttons, and what a click on one goes to.
    // SAFETY: NSObject has no rules for subclasses, and this has no Drop.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "RattleViewTools"]
    #[ivars = RefCell<Vec<Tool>>]
    struct Holder;

    unsafe impl NSObjectProtocol for Holder {}

    unsafe impl NSToolbarDelegate for Holder {
        #[unsafe(method_id(toolbar:itemForItemIdentifier:willBeInsertedIntoToolbar:))]
        fn item(&self, _toolbar: &NSToolbar, name: &NSToolbarItemIdentifier, _inserted: bool) -> Option<Retained<NSToolbarItem>> {
            self.make(name)
        }

        #[unsafe(method_id(toolbarDefaultItemIdentifiers:))]
        fn first(&self, _toolbar: &NSToolbar) -> Retained<NSArray<NSToolbarItemIdentifier>> {
            self.names()
        }

        #[unsafe(method_id(toolbarAllowedItemIdentifiers:))]
        fn allowed(&self, _toolbar: &NSToolbar) -> Retained<NSArray<NSToolbarItemIdentifier>> {
            self.names()
        }
    }

    impl Holder {
        #[unsafe(method(clicked:))]
        fn clicked(&self, sender: &NSToolbarItem) {
            if let Ok(id) = sender.itemIdentifier().to_string().parse() {
                send(Event::Click { id, item: 0 });
            }
        }
    }
);

impl Holder {
    /// The button that the app has by this name, if it has one.
    fn make(&self, name: &NSToolbarItemIdentifier) -> Option<Retained<NSToolbarItem>> {
        let tool = self.ivars().borrow().iter().find(|tool| name_of(tool).to_string() == name.to_string()).cloned()?;
        let item = NSToolbarItem::initWithItemIdentifier(NSToolbarItem::alloc(self.mtm()), name);
        // SAFETY: this has the action, and lives as long as the toolbar that has the item.
        unsafe {
            item.setTarget(Some(self));
            item.setAction(Some(sel!(clicked:)));
        }
        // The app says whether it can be clicked, and not what AppKit finds out of its target.
        item.setAutovalidates(false);
        item.setBordered(true);
        dress(&item, &tool);
        Some(item)
    }

    fn names(&self) -> Retained<NSArray<NSToolbarItemIdentifier>> {
        let names: Vec<Retained<NSString>> = self.ivars().borrow().iter().map(name_of).collect();
        NSArray::from_retained_slice(&names)
    }
}

/// Whether this is room between buttons, and not a button.
fn is_space(tool: &Tool) -> bool {
    tool.title.is_empty() && tool.symbol.is_empty()
}

/// What AppKit knows a button by: its `id`. Room between buttons is AppKit's own.
fn name_of(tool: &Tool) -> Retained<NSString> {
    // SAFETY: AppKit's own constant.
    if is_space(tool) { unsafe { NSToolbarFlexibleSpaceItemIdentifier }.retain() } else { NSString::from_str(&tool.id.to_string()) }
}

/// Has a button look and be called as the app says.
fn dress(item: &NSToolbarItem, tool: &Tool) {
    let title = NSString::from_str(&tool.title);
    item.setLabel(&title);
    item.setPaletteLabel(&title);
    item.setToolTip(Some(&title));
    // With no symbol, or one that Apple doesn't have, the title is what shows.
    match symbol_image(&tool.symbol, &tool.title).filter(|_| !tool.symbol.is_empty()) {
        Some(image) => {
            item.setImage(Some(&image));
            item.setTitle(&NSString::new());
        }
        None => {
            item.setImage(None);
            item.setTitle(&title);
        }
    }
    item.setEnabled(tool.enabled);
}

/// The buttons that a toolbar can have of these: each `id` once, as AppKit knows a button by it.
pub(crate) fn buttons(tools: &[Tool]) -> Vec<Tool> {
    let mut kept: Vec<Tool> = Vec::new();
    for tool in tools {
        if is_space(tool) || !kept.iter().any(|other| !is_space(other) && other.id == tool.id) {
            kept.push(tool.clone());
        }
    }
    kept
}

/// A window's toolbar, if it has one now.
pub(crate) struct Bar {
    holder: Retained<Holder>,
    /// Made once, and kept while the window has no toolbar: see `named`.
    toolbar: RefCell<Option<Retained<NSToolbar>>>,
}

thread_local! {
    static MADE: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// A name that no other toolbar of this run has. AppKit takes toolbars with the same name for one: a button that
/// goes from one of them goes from all, also from one whose window has closed or that was taken off its window, and
/// AppKit stops the app if that one has other buttons. `rk shake` found that.
fn named() -> Retained<NSString> {
    let number = MADE.with(|made| made.replace(made.get().wrapping_add(1)));
    NSString::from_str(&format!("RattleView {number}"))
}

impl Bar {
    pub(crate) fn new(mtm: MainThreadMarker) -> Bar {
        // SAFETY: NSObject's init.
        let holder: Retained<Holder> = unsafe { msg_send![super(Holder::alloc(mtm).set_ivars(RefCell::default())), init] };
        Bar { holder, toolbar: RefCell::default() }
    }

    /// Has the window's toolbar be what the app says: none, other buttons, or the same ones with other words.
    pub(crate) fn show(&self, window: &NSWindow, tools: &[Tool]) {
        let tools = buttons(tools);
        let before = self.holder.ivars().replace(tools.clone());
        if before == tools {
            return;
        }
        if tools.is_empty() {
            window.setToolbar(None);
            return;
        }
        let toolbar = self.toolbar.borrow().clone();
        let toolbar = toolbar.unwrap_or_else(|| {
            let toolbar = NSToolbar::initWithIdentifier(NSToolbar::alloc(window.mtm()), &named());
            toolbar.setDelegate(Some(ProtocolObject::from_ref(&*self.holder)));
            toolbar.setDisplayMode(NSToolbarDisplayMode::IconOnly);
            toolbar.setAllowsUserCustomization(false);
            self.toolbar.replace(Some(toolbar.clone()));
            toolbar
        });
        if window.toolbar().is_none() {
            window.setToolbar(Some(&toolbar));
        }
        let names = |tools: &[Tool]| tools.iter().map(|tool| name_of(tool).to_string()).collect::<Vec<_>>();
        let shown: Vec<String> = toolbar.items().iter().map(|item| item.itemIdentifier().to_string()).collect();
        if shown == names(&tools) {
            // The same buttons: what they're called and whether they can be clicked may be new.
            for (item, tool) in toolbar.items().iter().zip(&tools).filter(|(_, tool)| !is_space(tool)) {
                dress(&item, tool);
            }
            return;
        }
        for _ in 0..toolbar.items().len() {
            toolbar.removeItemAtIndex(0);
        }
        for (at, tool) in tools.iter().enumerate() {
            toolbar.insertItemWithItemIdentifier_atIndex(&name_of(tool), at as isize);
        }
    }

    /// The buttons as they really are, from the left: each one's id, its title, and whether it can be clicked.
    pub(crate) fn real(&self) -> Vec<(u32, String, bool)> {
        // One that isn't on its window shows nothing.
        let toolbar = self.toolbar.borrow().clone().filter(|_| !self.holder.ivars().borrow().is_empty());
        let items = toolbar.map_or_else(Vec::new, |toolbar| toolbar.items().to_vec());
        items.iter().filter_map(|item| Some((item.itemIdentifier().to_string().parse().ok()?, item.label().to_string(), item.isEnabled()))).collect()
    }

    /// For checks: clicks the button with this id, as the mouse does. False if there is none that can be clicked.
    pub(crate) fn click(&self, id: u32, mtm: MainThreadMarker) -> bool {
        let toolbar = self.toolbar.borrow().clone().filter(|_| !self.holder.ivars().borrow().is_empty());
        let item = toolbar.and_then(|toolbar| toolbar.items().iter().find(|item| item.itemIdentifier().to_string() == id.to_string() && item.isEnabled()));
        let Some(item) = item else { return false };
        // SAFETY: the item's own action and target, with the item as the sender.
        unsafe { NSApplication::sharedApplication(mtm).sendAction_to_from(sel!(clicked:), item.target().as_deref(), Some(&*item as &AnyObject)) }
    }
}

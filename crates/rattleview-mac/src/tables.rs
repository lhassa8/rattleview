//! What tables and outlines do beyond AppKit's own: Return opens a table's selected row, a right click selects the row
//! that its menu is about, and ⌘C copies the selected ones. And the mouse in a table, for checks.

use std::cell::RefCell;

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSApplication, NSEvent, NSEventMask, NSEventModifierFlags, NSEventType, NSMenu, NSMenuItem, NSOutlineView, NSPasteboard, NSPasteboardTypeString, NSResponder, NSTableView, NSTextField,
    NSValidatedUserInterfaceItem, NSView,
};
use objc2_foundation::{NSDefaultRunLoopMode, NSIndexSet, NSMutableIndexSet, NSNotFound, NSPoint, NSProcessInfo, NSRect, NSSize, NSString};
use rattleview::{Event, Mark};

use crate::{send, shell};

define_class!(
    // SAFETY: NSTableView's rules for subclasses are kept, and this has no Drop.
    #[unsafe(super(NSTableView))]
    #[thread_kind = MainThreadOnly]
    #[name = "RattleViewTable"]
    #[ivars = (u32, u32)]
    pub(crate) struct Table;

    impl Table {
        #[unsafe(method(keyDown:))]
        fn key_down(&self, event: &NSEvent) {
            const RETURN: [u16; 2] = [36, 76];
            let others = NSEventModifierFlags::Command | NSEventModifierFlags::Control | NSEventModifierFlags::Option;
            let is_return = RETURN.contains(&event.keyCode()) && !event.modifierFlags().intersects(others);
            match usize::try_from(self.selectedRow()) {
                // One that is held opens the row once. With several rows selected, Return says nothing about which.
                Ok(row) if is_return && self.numberOfSelectedRows() == 1 => {
                    if !event.isARepeat() {
                        let (id, item) = *self.ivars();
                        // As in the Finder: Return is for the row's text, if the user can change any of it.
                        let target = match shell().and_then(|shell| shell.native(id, item)) {
                            Some(crate::views::Native::Table(_, target, _)) => Some(target),
                            _ => None,
                        };
                        let edits = target.is_some_and(|target| target.first_edited(self, true).is_some_and(|place| target.edit(self, row, place)));
                        if !edits {
                            send(Event::OpenRow { id, item, row });
                        }
                    }
                }
                // SAFETY: NSTableView's own, with the same event.
                _ => unsafe { msg_send![super(self), keyDown: event] },
            }
        }

        #[unsafe(method_id(menuForEvent:))]
        fn menu_for(&self, event: &NSEvent) -> Option<Retained<NSMenu>> {
            menu_at(self, event)
        }

        #[unsafe(method(copy:))]
        fn copy_row(&self, _sender: Option<&AnyObject>) {
            let (Some(shell), rows) = (shell(), selection(self)) else { return };
            if rows.is_empty() {
                return;
            }
            // In the order that the user has them in.
            let columns = self.tableColumns().iter().filter_map(|column| column.identifier().to_string().parse().ok()).collect::<Vec<usize>>();
            let cell = |row: usize, column: usize| {
                let text = plain(&shell.cell(self.ivars().0, row, column));
                // A checkbox that is on is a check mark on the clipboard, where a spreadsheet may take it.
                match shell.mark(self.ivars().0, row, column) {
                    Mark::Check { on: true } if text.is_empty() => "✓".to_string(),
                    Mark::Check { on: true } => format!("✓ {text}"),
                    _ => text,
                }
            };
            let line = |row: usize| columns.iter().map(|column| cell(row, *column)).collect::<Vec<_>>().join("\t");
            copy(&rows.into_iter().map(line).collect::<Vec<_>>().join("\n"));
        }

        #[unsafe(method(validateUserInterfaceItem:))]
        fn can(&self, item: &ProtocolObject<dyn NSValidatedUserInterfaceItem>) -> bool {
            // SAFETY: NSTableView's own, with the same item.
            if item.action() == Some(sel!(copy:)) { self.selectedRow() >= 0 } else { unsafe { msg_send![super(self), validateUserInterfaceItem: item] } }
        }
    }
);

define_class!(
    // SAFETY: NSOutlineView's rules for subclasses are kept, and this has no Drop.
    #[unsafe(super(NSOutlineView))]
    #[thread_kind = MainThreadOnly]
    #[name = "RattleViewLines"]
    pub(crate) struct Lines;

    impl Lines {
        #[unsafe(method_id(menuForEvent:))]
        fn menu_for(&self, event: &NSEvent) -> Option<Retained<NSMenu>> {
            menu_at(self, event)
        }

        #[unsafe(method(copy:))]
        fn copy_line(&self, _sender: Option<&AnyObject>) {
            let row = self.selectedRow();
            let label = if row < 0 { None } else { self.viewAtColumn_row_makeIfNecessary(0, row, true).and_then(|v| v.downcast::<NSTextField>().ok()) };
            if let Some(label) = label {
                copy(&plain(&label.stringValue().to_string()));
            }
        }

        #[unsafe(method(validateUserInterfaceItem:))]
        fn can(&self, item: &ProtocolObject<dyn NSValidatedUserInterfaceItem>) -> bool {
            // SAFETY: NSOutlineView's own, with the same item.
            if item.action() == Some(sel!(copy:)) { self.selectedRow() >= 0 } else { unsafe { msg_send![super(self), validateUserInterfaceItem: item] } }
        }
    }
);

impl Lines {
    pub(crate) fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(());
        // SAFETY: NSView's init.
        unsafe { msg_send![super(this), init] }
    }
}

/// Selects the row under the mouse, unless it's one of the selected ones already, and gives the menu that the app then
/// has. None if the app doesn't let that row be selected: the menu would be about another one.
fn menu_at(table: &NSTableView, event: &NSEvent) -> Option<Retained<NSMenu>> {
    let row = table.rowAtPoint(table.convertPoint_fromView(event.locationInWindow(), None));
    let at = usize::try_from(row).ok()?;
    if !table.isRowSelected(row) {
        table.selectRowIndexes_byExtendingSelection(&NSIndexSet::indexSetWithIndex(at), false);
    }
    if table.isRowSelected(row) { table.menu() } else { None }
}

/// A table's selected rows, from the first to the last.
pub(crate) fn selection(table: &NSTableView) -> Vec<usize> {
    let rows = table.selectedRowIndexes();
    let mut all = Vec::with_capacity(rows.count());
    let mut row = rows.firstIndex();
    while row != NSNotFound as usize {
        all.push(row);
        row = rows.indexGreaterThanIndex(row);
    }
    all
}

/// These rows, as AppKit takes them.
pub(crate) fn indexes(rows: impl IntoIterator<Item = usize>) -> Retained<NSIndexSet> {
    let set = NSMutableIndexSet::new();
    for row in rows {
        set.addIndex(row);
    }
    Retained::into_super(set)
}

/// Gives a table or an outline the app's menu, with Copy at the end unless the app has its own.
pub(crate) fn offer(table: &NSTableView, menu: Retained<NSMenu>) {
    if menu.itemArray().iter().all(|item| item.title().to_string() != "Copy") {
        if menu.numberOfItems() > 0 {
            menu.addItem(&NSMenuItem::separatorItem(table.mtm()));
        }
        // SAFETY: both classes here have the action. The table has the menu, so it's there as long as the item.
        unsafe {
            let item = menu.addItemWithTitle_action_keyEquivalent(&NSString::from_str("Copy"), Some(sel!(copy:)), &NSString::new());
            item.setTarget(Some(table));
        }
    }
    // SAFETY: a menu whose items keep their targets.
    unsafe { table.setMenu(Some(&menu)) };
}

/// Without what would start another column or row where it's pasted.
fn plain(text: &str) -> String {
    text.replace(['\t', '\n', '\r'], " ")
}

thread_local! {
    /// What was copied last, during checks.
    static COPIED: RefCell<Option<String>> = const { RefCell::new(None) };
}

pub(crate) fn copy(text: &str) {
    let write = |board: &NSPasteboard| {
        board.clearContents();
        // SAFETY: AppKit's own constant.
        board.setString_forType(&NSString::from_str(text), unsafe { NSPasteboardTypeString })
    };
    if !shell().is_some_and(|shell| shell.is_checking()) {
        write(&NSPasteboard::generalPasteboard());
        return;
    }
    // The user's own clipboard isn't for checks. In a sandbox, macOS gives out no other either, and then the text
    // is only noted: which text it is is the app's part, and that is what its checks are about.
    if !crate::drags::can_drag() {
        COPIED.replace(Some(text.to_string()));
        return;
    }
    let board = NSPasteboard::pasteboardWithUniqueName();
    write(&board);
    // SAFETY: AppKit's own constant.
    let text = board.stringForType(unsafe { NSPasteboardTypeString }).map(|text| text.to_string());
    COPIED.replace(text);
    // SAFETY: gives up a pasteboard that only this made, and nothing uses again.
    let () = unsafe { msg_send![&board, releaseGlobally] };
}

/// For checks: what was copied since this was last asked, so that an old copy can't pass for a new one.
pub(crate) fn copied() -> Option<String> {
    COPIED.take()
}

/// For checks: the menu that a right click on a view opens, and with a row, on that row of a table.
pub(crate) fn right_click(view: &NSView, row: Option<usize>) -> Option<Retained<NSMenu>> {
    let part = match (view.downcast_ref::<NSTableView>(), row) {
        (Some(table), Some(row)) => row_of(table, row)?,
        (None, None) => view.bounds(),
        _ => return None,
    };
    let middle = NSPoint::new(part.origin.x + part.size.width / 2.0, part.origin.y + part.size.height / 2.0);
    let event = NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
        NSEventType::RightMouseDown, view.convertPoint_toView(middle, None), NSEventModifierFlags::empty(), 0.0, view.window()?.windowNumber(), None, 0, 1, 1.0,
    )?;
    // What AppKit asks for before it shows the menu, which would then wait for a real mouse.
    view.menuForEvent(&event)
}

/// What shows of a row, once it's scrolled to. None if there is no such row.
fn row_of(table: &NSTableView, row: usize) -> Option<NSRect> {
    let row = isize::try_from(row).ok().filter(|row| *row < table.numberOfRows())?;
    table.scrollRowToVisible(row);
    // The row can be wider than what shows of it.
    let (row, shows) = (table.rectOfRow(row), table.visibleRect());
    Some(NSRect::new(NSPoint::new(shows.origin.x, row.origin.y), NSSize::new(shows.size.width.min(row.size.width), row.size.height)))
}

impl Table {
    pub(crate) fn new(id: u32, item: u32, mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars((id, item));
        // SAFETY: NSView's init.
        unsafe { msg_send![super(this), init] }
    }
}

/// The mouse going down and up again in the middle of a part of a view, as click number `count`.
fn mouse(view: &NSView, part: NSRect, count: isize) -> Option<(Retained<NSEvent>, Retained<NSEvent>)> {
    let window = view.window()?;
    let middle = NSPoint::new(part.origin.x + part.size.width / 2.0, part.origin.y + part.size.height / 2.0);
    let at = view.convertPoint_toView(middle, None);
    let event = |kind: NSEventType| {
        NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
            kind, at, NSEventModifierFlags::empty(), NSProcessInfo::processInfo().systemUptime(), window.windowNumber(), None, 0, count, 1.0,
        )
    };
    event(NSEventType::LeftMouseDown).zip(event(NSEventType::LeftMouseUp))
}

/// For checks: double-clicks a row, which has to be one of the table's.
pub(crate) fn open_row(table: &NSTableView, row: usize) -> bool {
    row_of(table, row).is_some_and(|part| double_click(table, part))
}

/// For checks: double-clicks the text in the cell of a row at this place among the columns, as the user has them.
/// False if there is no such cell, or if none of its text shows: a column can be too narrow for more than its
/// checkbox, which takes its own clicks.
pub(crate) fn open_cell(table: &NSTableView, row: usize, place: isize) -> bool {
    if row_of(table, row).is_none() || place < 0 || place >= table.numberOfColumns() {
        return false;
    }
    table.scrollColumnToVisible(place);
    let (cell, shows) = (table.frameOfCellAtColumn_row(place, row as isize), table.visibleRect());
    // Where the text is in the cell, after what is before it.
    let label = table.viewAtColumn_row_makeIfNecessary(place, row as isize, true).and_then(|view| crate::cells::label_of(&view));
    let text = label.map_or(cell, |label| label.convertRect_toView(label.bounds(), Some(table)));
    // As much of it as shows, for a column that is wider than the window or narrower than its cells.
    let left = text.origin.x.max(cell.origin.x).max(shows.origin.x);
    let right = (text.origin.x + text.size.width).min(cell.origin.x + cell.size.width).min(shows.origin.x + shows.size.width);
    right - left >= 2.0 && double_click(table, NSRect::new(NSPoint::new(left, cell.origin.y), NSSize::new(right - left, cell.size.height)))
}

fn double_click(table: &NSTableView, part: NSRect) -> bool {
    if let Some(window) = table.window() {
        window.makeFirstResponder(Some(table));
    }
    // The first click selects the row, and the app may then have put it elsewhere, as for a user.
    let (Some(first), Some(second)) = (mouse(table, part, 1), mouse(table, part, 2)) else { return false };
    // Through the app's queue, as the mouse's own events come: AppKit sees no double click in those that are
    // given to the table itself.
    let app = NSApplication::sharedApplication(table.mtm());
    for (down, up) in [first, second] {
        app.postEvent_atStart(&down, false);
        app.postEvent_atStart(&up, false);
    }
    // SAFETY: AppKit's own constant.
    let mode = unsafe { NSDefaultRunLoopMode };
    while let Some(event) = app.nextEventMatchingMask_untilDate_inMode_dequeue(NSEventMask::LeftMouseDown | NSEventMask::LeftMouseUp, None, mode, true) {
        app.sendEvent(&event);
    }
    true
}

/// For checks: clicks the title of the app's own column of this number, wherever the user moved it.
pub(crate) fn click_title(table: &NSTableView, column: usize) -> bool {
    let at = table.columnWithIdentifier(&NSString::from_str(&column.to_string()));
    let Some(header) = table.headerView().filter(|_| at >= 0) else { return false };
    let Some((down, up)) = mouse(&header, header.headerRectOfColumn(at), 1) else { return false };
    // Given to the titles themselves: from the queue, a click on them counts only in the app that is in front. They
    // follow the mouse from when it goes down, so the event that says it's up again has to wait there already.
    NSApplication::sharedApplication(table.mtm()).postEvent_atStart(&up, true);
    header.mouseDown(&down);
    true
}

/// For checks: presses Return in a table.
pub(crate) fn press_return(table: &NSTableView) -> bool {
    let key = NSString::from_str("\r");
    let event = NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
        NSEventType::KeyDown, NSPoint::new(0.0, 0.0), NSEventModifierFlags::empty(), 0.0, table.window().map_or(0, |w| w.windowNumber()), None, &key, &key, false, 36,
    );
    let responder: &NSResponder = table;
    event.is_some_and(|event| {
        responder.keyDown(&event);
        true
    })
}

//! What a table does beyond AppKit's own: Return opens the selected row. And the mouse in a table, for checks.

use objc2::rc::Retained;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{NSApplication, NSEvent, NSEventMask, NSEventModifierFlags, NSEventType, NSResponder, NSTableView, NSView};
use objc2_foundation::{NSDefaultRunLoopMode, NSPoint, NSProcessInfo, NSRect, NSSize, NSString};
use rattleview::Event;

use crate::send;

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
                // One that is held opens the row once.
                Ok(row) if is_return => {
                    if !event.isARepeat() {
                        let (id, item) = *self.ivars();
                        send(Event::OpenRow { id, item, row });
                    }
                }
                // SAFETY: NSTableView's own, with the same event.
                _ => unsafe { msg_send![super(self), keyDown: event] },
            }
        }
    }
);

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
    let Some(row) = isize::try_from(row).ok().filter(|row| *row < table.numberOfRows()) else { return false };
    table.scrollRowToVisible(row);
    if let Some(window) = table.window() {
        window.makeFirstResponder(Some(table));
    }
    // The first click selects the row, and the app may then have put it elsewhere, as for a user.
    // The row can be wider than what shows of it.
    let (row, shows) = (table.rectOfRow(row), table.visibleRect());
    let part = NSRect::new(NSPoint::new(shows.origin.x, row.origin.y), NSSize::new(shows.size.width.min(row.size.width), row.size.height));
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

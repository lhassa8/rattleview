//! Makes AppKit controls from nodes, and changes them in place.

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject, Sel};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, Message, define_class, msg_send, sel};
use objc2_app_kit::{
    NSAccessibility, NSDragOperation, NSDraggingInfo, NSPasteboardWriting, NSTableViewDropOperation,
    NSBorderType, NSButton, NSButtonCell, NSCellImagePosition, NSColor, NSControl, NSControlStateValueOff, NSControlStateValueOn, NSControlTextEditingDelegate, NSFont, NSFontWeightRegular, NSFontWeightSemibold, NSImage, NSImageScaling, NSImageSymbolConfiguration, NSImageView, NSLineBreakMode, NSMenu, NSMenuItem,
    NSControlSize, NSDatePicker, NSDatePickerElementFlags, NSDatePickerStyle, NSOutlineView, NSPopUpButton, NSProgressIndicator, NSProgressIndicatorStyle, NSScrollView, NSSearchField, NSSegmentSwitchTracking, NSSegmentedControl, NSSlider, NSTableColumn, NSTableView, NSTableViewColumnAutoresizingStyle, NSTableViewDataSource, NSTableViewDelegate, NSTableViewStyle, NSTextDelegate, NSTextField,
    NSTextFieldDelegate, NSTextInputClient, NSTextView, NSTextViewDelegate, NSUserInterfaceItemIdentification, NSView,
};
use objc2_foundation::{NSArray, NSIndexSet, NSInteger, NSNotification, NSObject, NSObjectProtocol, NSRange, NSRect, NSSize, NSSortDescriptor, NSString, NSUndoManager};
use rattleview::{Color, Event, Font, Mark, Node, Shortcut, Show, Size, Sorted};
use std::cell::{Cell, OnceCell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use crate::canvas::Canvas;
use crate::columns::Column;
use crate::cells::{self, Marked};
use crate::outline::{OutlineTarget, outline};
use crate::drags::{self, Editor, Grip, Info};
use crate::pane::Pane;
use crate::dates;
use crate::split::Divider;
use crate::tables::{self, Table};
use crate::{send, shell};

/// The control that shows a node.
#[derive(Clone)]
pub(crate) enum Native {
    /// A row, a column or space: only a place.
    Nothing,
    /// With the view that scrolls, which holds the controls.
    Scroll(Retained<NSScrollView>, Retained<Content>),
    /// What the user drags between a split's two parts. Those are only places.
    Divider(Retained<Divider>),
    Text(Retained<NSTextField>),
    Grip(Retained<Grip>),
    /// A picture or a symbol.
    Picture(Retained<NSImageView>),
    /// Also one that is a picture.
    Button(Retained<NSButton>),
    Toggle(Retained<NSButton>),
    Slider(Retained<NSSlider>),
    /// A spinner, or a bar.
    Progress(Retained<NSProgressIndicator>),
    DatePicker(Retained<NSDatePicker>),
    Popup(Retained<NSPopUpButton>),
    Tabs(Retained<NSSegmentedControl>),
    Drawing(Retained<Canvas>),
    Field(Retained<NSTextField>, Retained<Target>),
    Editor(Retained<NSTextView>, Retained<NSScrollView>),
    Table(Retained<NSTableView>, Retained<Target>, Retained<NSScrollView>),
    Outline(Retained<NSOutlineView>, Retained<OutlineTarget>, Retained<NSScrollView>),
}

define_class!(
    /// Holds controls, whose places are from its top left.
    // SAFETY: NSView's rules for subclasses are kept, and this has no Drop.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "RattleViewContent"]
    pub(crate) struct Content;

    impl Content {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }

        /// The window has another size.
        #[unsafe(method(resizeSubviewsWithOldSize:))]
        fn resize_subviews(&self, _old: NSSize) {
            if let Some(pane) = self.pane() {
                pane.lay_out();
            }
        }

        #[unsafe(method(draggingEntered:))]
        fn dragging_entered(&self, info: &Info) -> NSDragOperation {
            self.pane().map_or(NSDragOperation::None, |pane| drags::over(&pane, info))
        }

        #[unsafe(method(draggingUpdated:))]
        fn dragging_updated(&self, info: &Info) -> NSDragOperation {
            self.pane().map_or(NSDragOperation::None, |pane| drags::over(&pane, info))
        }

        #[unsafe(method(draggingExited:))]
        fn dragging_exited(&self, _info: Option<&Info>) {
            drags::show_target(self, false);
        }

        #[unsafe(method(prepareForDragOperation:))]
        fn prepare_for_drag(&self, _info: &Info) -> bool {
            true
        }

        #[unsafe(method(performDragOperation:))]
        fn perform_drag(&self, info: &Info) -> bool {
            self.pane().is_some_and(|pane| drags::dropped(&pane, info))
        }
    }
);

impl Content {
    /// The window that this is all of.
    fn pane(&self) -> Option<Rc<Pane>> {
        shell()?.panes().into_iter().find(|p| std::ptr::eq(&*p.content, self))
    }

    pub(crate) fn new(mtm: MainThreadMarker) -> Retained<Self> {
        // SAFETY: NSView's init.
        unsafe { msg_send![Self::alloc(mtm), init] }
    }
}

pub(crate) struct TargetIvars {
    id: u32,
    item: u32,
    rows: Cell<usize>,
    /// Set while the shell changes a table, whose selection then isn't the user's.
    quiet: Cell<bool>,
    /// Whether the user can drag a table's rows, and the one that they drag.
    movable: Cell<bool>,
    dragged: Cell<Option<usize>>,
    /// Whether the app says which row is selected.
    follows: Cell<bool>,
    /// Whether the user can select more than one row.
    several: Cell<bool>,
    /// How wide the app last said a table's columns are.
    widths: RefCell<Vec<u32>>,
    /// Whether the user can change the text in each of a table's columns, and the table's `version`.
    editable: RefCell<Vec<bool>>,
    version: Cell<u64>,
    /// Set while a cell tells the app what the user typed in it.
    telling: Cell<bool>,
    /// Set while the shell gives a table's columns their widths and places, which then aren't the user's doing.
    placing: Cell<bool>,
    /// What can be taken back of the typing in an editor.
    typed: OnceCell<Retained<NSUndoManager>>,
}

define_class!(
    /// What AppKit calls for one control.
    // SAFETY: NSObject has no rules for subclasses, and this has no Drop.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "RattleViewTarget"]
    #[ivars = TargetIvars]
    pub(crate) struct Target;

    unsafe impl NSObjectProtocol for Target {}

    impl Target {
        #[unsafe(method(click:))]
        fn click(&self, _sender: &NSButton) {
            send(Event::Click { id: self.ivars().id, item: self.ivars().item });
        }

        #[unsafe(method(toggle:))]
        fn toggle(&self, sender: &NSButton) {
            send(Event::Toggle { id: self.ivars().id, item: self.ivars().item, on: sender.state() == NSControlStateValueOn });
        }
    }

    impl Target {
        #[unsafe(method(slide:))]
        fn slide(&self, sender: &NSSlider) {
            let value = sender.doubleValue().round() as u32;
            // AppKit says each pixel, and the app gets each number.
            if self.ivars().rows.replace(value as usize) != value as usize {
                send(Event::Slide { id: self.ivars().id, item: self.ivars().item, value });
            }
        }

        #[unsafe(method(pickDay:))]
        fn pick_day(&self, sender: &NSDatePicker) {
            send(Event::PickDay { id: self.ivars().id, item: self.ivars().item, day: dates::day_of(&sender.dateValue()) });
        }

        #[unsafe(method(pop:))]
        fn pop(&self, sender: &NSPopUpButton) {
            self.chose(sender.indexOfSelectedItem());
        }

        #[unsafe(method(tab:))]
        fn tab(&self, sender: &NSSegmentedControl) {
            self.chose(sender.selectedSegment());
        }

        /// A click on the checkbox in a table's cell. The box then shows what the app says, which may be what it
        /// showed before.
        #[unsafe(method(mark:))]
        fn mark(&self, sender: &NSButton) {
            let (id, item) = (self.ivars().id, self.ivars().item);
            let Some(Native::Table(table, ..)) = shell().and_then(|shell| shell.native(id, item)) else { return };
            // SAFETY: the cell that the checkbox is in, which the table has.
            let column = unsafe { sender.superview() }.and_then(|cell| cells::column_of(&cell));
            if let Some((column, row)) = column.zip(usize::try_from(table.rowForView(sender)).ok()) {
                send(Event::Mark { id, item, row, column, on: sender.state() == NSControlStateValueOn });
            }
            self.refresh(&table);
        }

        /// A table's double click, which can also be on its titles or below its rows. On a cell whose text the user
        /// can change, it's for that text.
        #[unsafe(method(openRow:))]
        fn open_row(&self, sender: &NSTableView) {
            let Ok(row) = usize::try_from(sender.clickedRow()) else { return };
            if !self.edit(sender, row, sender.clickedColumn()) {
                send(Event::OpenRow { id: self.ivars().id, item: self.ivars().item, row });
            }
        }

        /// The user is done with the text in a table's cell: Return, Tab or a click elsewhere. The cell then shows
        /// what the app says, which may be what it showed before.
        #[unsafe(method(editCell:))]
        fn edit_cell(&self, sender: &NSTextField) {
            let (id, item) = (self.ivars().id, self.ivars().item);
            let Some((shell, Native::Table(table, ..))) = shell().and_then(|shell| shell.native(id, item).map(|table| (shell, table))) else { return };
            let Some((column, row)) = cells::column_around(sender).zip(usize::try_from(table.rowForView(sender)).ok()) else { return };
            let text = sender.stringValue().to_string();
            if self.edits(column) && shell.cell(id, row, column) != text {
                let before = self.ivars().telling.replace(true);
                send(Event::EditCell { id, item, row, column, text });
                self.ivars().telling.set(before);
            }
            // Also if the app said nothing of it, and so nothing was shown again.
            if table.rowForView(sender) == row as NSInteger && row < self.ivars().rows.get() {
                sender.setStringValue(&NSString::from_str(&shell.cell(id, row, column)));
            }
            self.refresh(&table);
        }

        /// The menu bar's own item, for an app that lives there.
        #[unsafe(method(open:))]
        fn open(&self, _sender: &NSMenuItem) {
            if let Some(shell) = shell() {
                shell.come_back();
            }
        }
    }

    impl Target {
        #[unsafe(method(choose:))]
        fn choose(&self, _sender: &NSMenuItem) {
            send(Event::Click { id: self.ivars().id, item: self.ivars().item });
        }

        /// A field's action, which is only sent for Return.
        #[unsafe(method(submit:))]
        fn submit(&self, _sender: &NSTextField) {
            send(Event::Submit { id: self.ivars().id, item: self.ivars().item });
        }

        /// A search field's action. AppKit also sends it, twice, when the field is cleared, so it says nothing of
        /// Return: that is found in `does`. Without an action, Return would go on to the window's default button.
        ///
        /// A field that is cleared while the caret is elsewhere says so in no other way, and the app has to know.
        #[unsafe(method(searched:))]
        fn searched(&self, sender: &NSTextField) {
            let now = sender.stringValue().to_string();
            if said(sender).is_some_and(|said| said != now) {
                send(Event::Edit { id: self.ivars().id, item: self.ivars().item, text: now });
            }
        }
    }

    unsafe impl NSControlTextEditingDelegate for Target {
        #[unsafe(method(controlTextDidChange:))]
        fn text_did_change(&self, notification: &NSNotification) {
            // A table's cell says what was typed once the user is done with it.
            if let Some(field) = notification.object().and_then(|o| o.downcast::<NSControl>().ok()).filter(|field| !cells::is_cell(field)) {
                send(Event::Edit { id: self.ivars().id, item: self.ivars().item, text: field.stringValue().to_string() });
            }
        }

        /// Return in a search field, and Return and Escape in a table's cell. Whatever else a key does is left to
        /// AppKit.
        #[unsafe(method(control:textView:doCommandBySelector:))]
        fn does(&self, control: &NSControl, _editor: &NSTextView, command: Sel) -> bool {
            if cells::is_cell(control) {
                self.cell_does(control, command)
            } else {
                if command == sel!(insertNewline:) && control.downcast_ref::<NSSearchField>().is_some() {
                    send(Event::Submit { id: self.ivars().id, item: self.ivars().item });
                }
                false
            }
        }
    }

    unsafe impl NSTextFieldDelegate for Target {}

    unsafe impl NSTextDelegate for Target {
        #[unsafe(method(textDidChange:))]
        fn editor_did_change(&self, notification: &NSNotification) {
            if let Some(editor) = notification.object().and_then(|o| o.downcast::<NSTextView>().ok()) {
                send(Event::Edit { id: self.ivars().id, item: self.ivars().item, text: editor.string().to_string() });
            }
        }
    }

    unsafe impl NSTextViewDelegate for Target {
        /// An editor's own, which goes when the editor does. The window's would keep what was typed in an editor
        /// that is gone, and Undo would then crash. It also took back the typing in another editor than the user's.
        #[unsafe(method_id(undoManagerForTextView:))]
        fn undo_manager(&self, _editor: &NSTextView) -> Option<Retained<NSUndoManager>> {
            Some(self.ivars().typed.get_or_init(|| NSUndoManager::new(self.mtm())).clone())
        }
    }

    unsafe impl NSTableViewDataSource for Target {
        #[unsafe(method(numberOfRowsInTableView:))]
        fn number_of_rows(&self, _table: &NSTableView) -> NSInteger {
            self.ivars().rows.get() as NSInteger
        }

        /// AppKit does this for a click on a title. Which way the arrow points is up to the app.
        #[unsafe(method(tableView:sortDescriptorsDidChange:))]
        fn sorts(&self, table: &NSTableView, _before: &NSArray<NSSortDescriptor>) {
            if let Some((column, _)) = arrow(table).filter(|_| !self.ivars().quiet.get()) {
                send(Event::SortBy { id: self.ivars().id, item: self.ivars().item, column });
            }
        }

        #[unsafe(method_id(tableView:pasteboardWriterForRow:))]
        fn drag_row(&self, _table: &NSTableView, row: NSInteger) -> Option<Retained<ProtocolObject<dyn NSPasteboardWriting>>> {
            let row = usize::try_from(row).ok().filter(|_| self.ivars().movable.get());
            self.ivars().dragged.set(row);
            row.map(drags::row_item)
        }

        #[unsafe(method(tableView:validateDrop:proposedRow:proposedDropOperation:))]
        fn row_over(&self, table: &NSTableView, info: &Info, row: NSInteger, _on: NSTableViewDropOperation) -> NSDragOperation {
            let Some((_, _, above)) = self.goes_to(table, info, row) else { return NSDragOperation::None };
            // Between two rows, never on one.
            table.setDropRow_dropOperation(above as NSInteger, NSTableViewDropOperation::Above);
            NSDragOperation::Move
        }

        #[unsafe(method(tableView:acceptDrop:row:dropOperation:))]
        fn row_dropped(&self, table: &NSTableView, info: &Info, row: NSInteger, _on: NSTableViewDropOperation) -> bool {
            let goes = self.goes_to(table, info, row);
            if let Some((from, to, _)) = goes {
                self.move_row(table, from, to);
            }
            goes.is_some()
        }
    }

    unsafe impl NSTableViewDelegate for Target {
        #[unsafe(method_id(tableView:viewForTableColumn:row:))]
        fn view_for(&self, table: &NSTableView, column: Option<&NSTableColumn>, row: NSInteger) -> Option<Retained<NSView>> {
            column.and_then(|column| self.cell_view(table, column, row))
        }

        #[unsafe(method(tableViewColumnDidResize:))]
        fn column_resized(&self, notification: &NSNotification) {
            self.columns_changed(notification);
        }

        #[unsafe(method(tableViewColumnDidMove:))]
        fn column_moved(&self, notification: &NSNotification) {
            self.columns_changed(notification);
        }

        #[unsafe(method(tableViewSelectionDidChange:))]
        fn selection_did_change(&self, notification: &NSNotification) {
            if self.ivars().quiet.get() {
                return;
            }
            if let Some(table) = notification.object().and_then(|o| o.downcast::<NSTableView>().ok()) {
                self.tell(&table);
            }
        }
    }
);

impl Target {
    pub(crate) fn new(id: u32, item: u32, rows: usize, mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(TargetIvars { id, item, rows: Cell::new(rows), quiet: Cell::new(false), movable: Cell::new(false), dragged: Cell::new(None), follows: Cell::new(false), several: Cell::new(false), widths: RefCell::default(), editable: RefCell::default(), version: Cell::new(0), telling: Cell::new(false), placing: Cell::new(false), typed: OnceCell::new() });
        // SAFETY: NSObject's init.
        unsafe { msg_send![super(this), init] }
    }

    /// Tells the app which rows of the table are selected now.
    fn tell(&self, table: &NSTableView) {
        let (id, item) = (self.ivars().id, self.ivars().item);
        if self.ivars().several.get() {
            send(Event::SelectRows { id, item, rows: tables::selection(table) });
        } else {
            send(Event::Select { id, item, row: usize::try_from(table.selectedRow()).ok() });
        }
    }

    fn chose(&self, place: NSInteger) {
        if let Ok(choice) = usize::try_from(place) {
            send(Event::Choose { id: self.ivars().id, item: self.ivars().item, choice });
        }
    }

    /// Where the dragged row is and where it then would be, if it's let go above `row`, which is the
    /// third. None if that changes nothing, or it's not a row of this table as it is now.
    fn goes_to(&self, table: &NSTableView, info: &Info, row: NSInteger) -> Option<(usize, usize, usize)> {
        let rows = self.ivars().rows.get();
        let from = self.ivars().dragged.get().filter(|from| self.ivars().movable.get() && *from < rows)?;
        let source = info.draggingSource()?;
        // AppKit says -1 for the empty part below the rows.
        let above = usize::try_from(row).map_or(rows, |row| row.min(rows));
        let to = if above > from { above - 1 } else { above };
        (std::ptr::eq(Retained::as_ptr(&source).cast(), table) && to != from).then_some((from, to, above))
    }

    /// Has the app move a row, which is then the selected one.
    fn move_row(&self, table: &NSTableView, row: usize, to: usize) {
        let (id, item) = (self.ivars().id, self.ivars().item);
        send(Event::MoveRow { id, item, row, to });
        if !self.ivars().follows.get() && to < self.ivars().rows.get() {
            self.ivars().quiet.set(true);
            table.selectRowIndexes_byExtendingSelection(&NSIndexSet::indexSetWithIndex(to), false);
            self.ivars().quiet.set(false);
            table.scrollRowToVisible(to as NSInteger);
            // Also if AppKit had that row selected before, since it's another one now.
            send(Event::Select { id, item, row: Some(to) });
        }
    }

    /// Moves the row that a cell is in by one place: whether there is one.
    pub(crate) fn step_row(&self, table: &NSTableView, cell: &NSView, down: bool) -> bool {
        let Some(row) = usize::try_from(table.rowForView(cell)).ok().filter(|_| self.ivars().movable.get()) else { return false };
        let to = if down { Some(row + 1).filter(|to| *to < self.ivars().rows.get()) } else { row.checked_sub(1) };
        if let Some(to) = to {
            self.move_row(table, row, to);
        }
        to.is_some()
    }

    /// A row's text in a column, and what is before it, in a view that has scrolled away if there is one.
    fn cell_view(&self, table: &NSTableView, column: &NSTableColumn, row: NSInteger) -> Option<Retained<NSView>> {
        let (id, name) = (self.ivars().id, column.identifier());
        let (row, own) = (usize::try_from(row).ok()?, name.to_string().parse().ok()?);
        let shell = shell()?;
        let (text, mark) = (shell.cell(id, row, own), shell.mark(id, row, own));
        // SAFETY: a look-up by identifier, whose owner may be nil.
        let used = |name: &NSString| unsafe { table.makeViewWithIdentifier_owner(name, None) };
        let (view, label) = if matches!(mark, Mark::None) {
            let label = used(&name).and_then(|v| v.downcast::<NSTextField>().ok()).unwrap_or_else(|| {
                let label = NSTextField::labelWithString(&NSString::new(), self.mtm());
                label.setIdentifier(Some(&name));
                label.setLineBreakMode(NSLineBreakMode::ByTruncatingTail);
                label
            });
            // One that the user types in is another's, or this one's in another row by now.
            if label.currentEditor().is_none() {
                label.setStringValue(&NSString::from_str(&text));
            }
            (Retained::into_super(Retained::into_super(label.clone())), label)
        } else {
            // The target lives as long as the table (`keep`), which has the cell.
            let cell = used(&cells::name(own)).and_then(|v| v.downcast::<Marked>().ok()).unwrap_or_else(|| Marked::new(own, self, self.mtm()));
            cell.show(&text, &mark, &column.title().to_string());
            let label = cell.label().retain();
            (Retained::into_super(Retained::into_super(cell)), label)
        };
        if self.ivars().movable.get() && label.accessibilityCustomActions().is_none_or(|actions| actions.is_empty()) {
            drags::let_move(&label, id, self.ivars().item);
        }
        cells::let_edit(&label, self.edits(own), self);
        Some(view)
    }

    /// Return and Escape in a table's cell end the typing there: the first for the app to hear of, and the other as
    /// if there had been none. Whether this was either.
    fn cell_does(&self, control: &NSControl, command: Sel) -> bool {
        let table = shell().and_then(|shell| shell.native(self.ivars().id, self.ivars().item));
        let (Some(Native::Table(table, ..)), true) = (table, command == sel!(insertNewline:) || command == sel!(cancelOperation:)) else { return false };
        if command == sel!(cancelOperation:) {
            control.abortEditing();
        }
        // The keys are the table's again, and a text that was left there goes to the app on the way.
        if let Some(window) = table.window() {
            window.makeFirstResponder(Some(&table));
        }
        // After Escape, the cell may still have what was typed: whoever asks a field for its text while the user
        // types there makes that the field's own.
        self.refresh(&table);
        true
    }

    /// Whether the user can change the text in this column's cells.
    fn edits(&self, column: usize) -> bool {
        self.ivars().editable.borrow().get(column).copied().unwrap_or(false)
    }

    /// Puts the caret in a row's cell, with all its text selected, if the column at this place is one whose text
    /// the user can change. Whether it did.
    pub(crate) fn edit(&self, table: &NSTableView, row: usize, place: NSInteger) -> bool {
        let columns = table.tableColumns();
        let own = usize::try_from(place).ok().filter(|place| *place < columns.len()).and_then(|place| columns.objectAtIndex(place).identifier().to_string().parse::<usize>().ok());
        if !own.is_some_and(|own| self.edits(own)) || row >= self.ivars().rows.get() {
            return false;
        }
        table.scrollRowToVisible(row as NSInteger);
        table.scrollColumnToVisible(place);
        let label = table.viewAtColumn_row_makeIfNecessary(place, row as NSInteger, true).and_then(|view| cells::label_of(&view));
        label.zip(table.window()).is_some_and(|(label, window)| label.isEditable() && window.makeFirstResponder(Some(&label)))
    }

    /// The first place, as the user has the columns, of one whose text they can change, or of one whose text
    /// they can't.
    pub(crate) fn first_edited(&self, table: &NSTableView, can: bool) -> Option<NSInteger> {
        let place = table.tableColumns().iter().position(|column| column.identifier().to_string().parse().is_ok_and(|own: usize| self.edits(own) == can))?;
        NSInteger::try_from(place).ok()
    }

    /// Ends the typing in a cell of the table without a word to the app, which says that its rows are others now, or
    /// that the text in this column isn't the user's to change any more: what was typed belonged to the row that
    /// was there. With `all`, in whichever column it is.
    fn drop_typing(&self, table: &NSTableView, all: bool) {
        if self.ivars().telling.get() {
            return;
        }
        let Some(window) = table.window() else { return };
        let editor = window.firstResponder().and_then(|first| first.downcast::<NSTextView>().ok()).filter(|editor| editor.isFieldEditor());
        // A field editor's delegate is the field that it types for.
        let field = editor.and_then(|editor| editor.delegate()).and_then(|field| AsRef::<AnyObject>::as_ref(&*field).downcast_ref::<NSTextField>().map(|field| field.retain()));
        let Some(field) = field.filter(|field| cells::is_cell(field) && field.isDescendantOf(table)) else { return };
        if all || !cells::column_around(&field).is_some_and(|column| self.edits(column)) {
            field.abortEditing();
            window.makeFirstResponder(Some(table));
        }
    }

    /// Shows what the app says again in each cell that has a view. Reloading the
    /// table instead makes every row's view anew, which takes a whole frame.
    fn refresh(&self, table: &NSTableView) {
        let id = self.ivars().id;
        let Some(shell) = shell() else { return };
        // The cells that got a mark or lost theirs, which need a view of the other kind.
        let others = RefCell::new(Vec::new());
        table.enumerateAvailableRowViewsUsingBlock(&RcBlock::new(|_, at: NSInteger| {
            for place in 0..table.numberOfColumns() {
                let Some((view, row)) = table.viewAtColumn_row_makeIfNecessary(place, at, false).zip(usize::try_from(at).ok()) else { continue };
                // The user may have moved the columns: a cell's name is its own.
                let Some(column) = cells::column_of(&view) else { continue };
                let (text, mark) = (shell.cell(id, row, column), shell.mark(id, row, column));
                // What the user is typing stays until they're done with it.
                let Some(label) = cells::label_of(&view).filter(|label| label.currentEditor().is_none()) else { continue };
                cells::let_edit(&label, self.edits(column), self);
                match (view.downcast_ref::<Marked>(), view.downcast_ref::<NSTextField>()) {
                    (None, Some(label)) if matches!(mark, Mark::None) => label.setStringValue(&NSString::from_str(&text)),
                    (Some(cell), _) if !matches!(mark, Mark::None) => {
                        let title = table.tableColumns().objectAtIndex(place as usize).title().to_string();
                        cell.show(&text, &mark, &title);
                    }
                    _ => others.borrow_mut().push((row, place as usize)),
                }
            }
        }));
        for (row, place) in others.into_inner() {
            table.reloadDataForRowIndexes_columnIndexes(&NSIndexSet::indexSetWithIndex(row), &NSIndexSet::indexSetWithIndex(place));
        }
    }

    /// Gives each column the width that the app says, if that's another than it said before: a column that the user
    /// dragged since stays as it is. Whether any changed.
    fn widen(&self, table: &NSTableView, widths: &[u32]) -> bool {
        let before = self.ivars().widths.replace(widths.to_vec());
        let was_placing = self.ivars().placing.replace(true);
        let mut changed = false;
        for column in table.tableColumns().iter() {
            let Ok(own) = column.identifier().to_string().parse::<usize>() else { continue };
            let (was, is) = (before.get(own).copied().unwrap_or(0), widths.get(own).copied().unwrap_or(0));
            if was != is {
                let width = if is == 0 { USUAL } else { f64::from(is).min(10_000.0) };
                // AppKit keeps a column at least as wide as its least width, which is 10 points unless one is narrower.
                column.setMinWidth(column.minWidth().min(width));
                column.setWidth(width);
                changed = true;
            }
        }
        self.ivars().placing.set(was_placing);
        changed
    }

    /// The user dragged the edge of a column's title, or the title to another place. AppKit says the same when a
    /// window's new size gives the first column more or less room.
    fn columns_changed(&self, notification: &NSNotification) {
        if self.ivars().placing.get() {
            return;
        }
        if let Some(table) = notification.object().and_then(|o| o.downcast::<NSTableView>().ok()) {
            self.note_columns(&table);
        }
    }

    /// Takes note of how wide the table's columns are and where, for the next run.
    fn note_columns(&self, table: &NSTableView) {
        let Some(shell) = shell() else { return };
        let said = self.ivars().widths.borrow().clone();
        let columns = table.tableColumns();
        let columns = columns.iter().filter_map(|column| {
            let own = column.identifier().to_string().parse::<usize>().ok()?;
            Some(Column { own, width: column.width(), said: said.get(own).copied().unwrap_or(0) })
        });
        shell.columns.note((self.ivars().id, self.ivars().item), columns.collect());
        crate::store::save_soon(&shell);
    }

    /// Puts a new table's columns where the user left them in an earlier run, and makes them as wide. A column
    /// that the app gives another width than it did then is as wide as the app says.
    fn put_columns(&self, table: &NSTableView) {
        let known = shell().and_then(|shell| shell.columns.of((self.ivars().id, self.ivars().item), table.tableColumns().len()));
        let Some(known) = known else { return };
        let said = self.ivars().widths.borrow().clone();
        let was_placing = self.ivars().placing.replace(true);
        for (to, column) in known.iter().enumerate() {
            let from = table.columnWithIdentifier(&NSString::from_str(&column.own.to_string()));
            let Ok(to) = NSInteger::try_from(to) else { continue };
            if from < 0 {
                continue;
            }
            if from != to {
                table.moveColumn_toColumn(from, to);
            }
            if said.get(column.own).copied().unwrap_or(0) == column.said {
                let native = table.tableColumns().objectAtIndex(to as usize);
                native.setMinWidth(native.minWidth().min(column.width));
                native.setWidth(column.width);
            }
        }
        self.ivars().placing.set(was_placing);
    }

    /// Has the table's titles, its arrow and its selected rows be as the app says. The user's click may have
    /// changed them, and the app needn't agree.
    fn hold(&self, table: &NSTableView, sorted: Option<Sorted>, several: bool, follows: bool, selected: &[usize]) {
        self.ivars().follows.set(follows);
        let was_several = self.ivars().several.replace(several);
        let was_quiet = self.ivars().quiet.replace(true);
        if table.allowsMultipleSelection() != several {
            table.setAllowsMultipleSelection(several);
        }
        let order = |column: usize, down: bool| NSSortDescriptor::sortDescriptorWithKey_ascending(Some(&NSString::from_str(&column.to_string())), !down);
        for (at, column) in table.tableColumns().iter().enumerate() {
            if column.sortDescriptorPrototype().is_some() != sorted.is_some() {
                let own = column.identifier().to_string().parse().unwrap_or(at);
                column.setSortDescriptorPrototype(sorted.map(|_| order(own, false)).as_deref());
            }
        }
        let wanted = sorted.map(|by| (by.column, by.down)).filter(|(column, _)| (*column as isize) < table.numberOfColumns());
        if arrow(table) != wanted {
            let orders: Vec<_> = wanted.map(|(column, down)| order(column, down)).into_iter().collect();
            table.setSortDescriptors(&NSArray::from_retained_slice(&orders));
        }
        let before = tables::selection(table);
        let most = if several { usize::MAX } else { 1 };
        let mut wanted: Vec<usize> = if follows {
            selected.iter().copied().filter(|row| *row < self.ivars().rows.get()).take(most).collect()
        } else {
            // One row is left, if the app takes `several` away again.
            before.iter().copied().take(most).collect()
        };
        wanted.sort_unstable();
        wanted.dedup();
        if before != wanted {
            match wanted.first() {
                Some(first) => {
                    table.selectRowIndexes_byExtendingSelection(&tables::indexes(wanted.iter().copied()), false);
                    table.scrollRowToVisible(*first as NSInteger);
                }
                // SAFETY: no sender.
                None => unsafe { table.deselectAll(None) },
            }
        }
        self.ivars().quiet.set(was_quiet);
        // The app then hears of them in the other way, and of a row fewer if it doesn't say which ones they are.
        if !follows && (before != wanted || (was_several != several && !wanted.is_empty())) {
            self.tell(table);
        }
    }

    /// Brings the table up to date. Its selected rows stay, unless they're gone or the app says which ones they are.
    fn reload(&self, table: &NSTableView, rows: usize, movable: bool) {
        self.ivars().movable.set(movable);
        // The rows may be others now, so a drag that began before moves none.
        self.ivars().dragged.set(None);
        if rows == self.ivars().rows.get() {
            return self.refresh(table);
        }
        let selected = tables::selection(table);
        self.ivars().rows.set(rows);
        self.ivars().quiet.set(true);
        table.reloadData();
        if selected.first().is_some_and(|first| *first < rows) {
            table.selectRowIndexes_byExtendingSelection(&tables::indexes(selected.iter().copied().filter(|row| *row < rows)), false);
        }
        self.ivars().quiet.set(false);
        if tables::selection(table) != selected && !self.ivars().follows.get() {
            self.tell(table);
        }
    }
}

/// Changes the text that the user is in, with the caret as far from the end as it was.
fn keep_caret(editor: Option<&NSTextView>, change: impl FnOnce()) {
    let from_end = editor.map(|e| e.string().length().saturating_sub(e.selectedRange().location + e.selectedRange().length));
    change();
    if let Some((editor, from_end)) = editor.zip(from_end) {
        editor.setSelectedRange(NSRange::new(editor.string().length().saturating_sub(from_end), 0));
    }
}

/// One of Apple's symbols, if there is one with this name.
pub(crate) fn symbol_image(name: &str, words: &str) -> Option<Retained<NSImage>> {
    NSImage::imageWithSystemSymbolName_accessibilityDescription(&NSString::from_str(name), Some(&NSString::from_str(words)))
}

/// A picture of the app's, or a gray sign that it isn't there.
pub(crate) fn picture_image(name: &str) -> Option<Retained<NSImage>> {
    shell().and_then(|s| s.pictures.image(name)).or_else(|| symbol_image("photo", ""))
}

pub(crate) fn font_of(font: Font) -> Retained<NSFont> {
    // SAFETY: AppKit's own constants.
    let (regular, semibold) = unsafe { (NSFontWeightRegular, NSFontWeightSemibold) };
    match font {
        Font::Body => NSFont::systemFontOfSize(NSFont::systemFontSize()),
        // Its digits are as wide as each other, so that a clock doesn't jump about.
        Font::Large => NSFont::monospacedDigitSystemFontOfSize_weight(48.0, regular),
        Font::Title => NSFont::systemFontOfSize_weight(22.0, semibold),
        Font::Heading => NSFont::systemFontOfSize_weight(15.0, semibold),
        Font::Small => NSFont::systemFontOfSize(NSFont::smallSystemFontSize()),
        Font::Code => NSFont::monospacedSystemFontOfSize_weight(12.0, regular),
    }
}

/// AppKit's own colors, which follow the Mac's light or dark mode.
pub(crate) fn color_of(color: Color) -> Retained<NSColor> {
    match color {
        Color::Normal => NSColor::labelColor(),
        Color::Quiet => NSColor::secondaryLabelColor(),
        Color::Accent => NSColor::controlAccentColor(),
        Color::Red => NSColor::systemRedColor(),
        Color::Orange => NSColor::systemOrangeColor(),
        Color::Yellow => NSColor::systemYellowColor(),
        Color::Green => NSColor::systemGreenColor(),
        Color::Teal => NSColor::systemTealColor(),
        Color::Blue => NSColor::systemBlueColor(),
        Color::Purple => NSColor::systemPurpleColor(),
        Color::Pink => NSColor::systemPinkColor(),
        Color::Brown => NSColor::systemBrownColor(),
        Color::Gray => NSColor::systemGrayColor(),
        Color::Faint => NSColor::separatorColor(),
        Color::Paper => NSColor::textBackgroundColor(),
        Color::Rgb { red, green, blue } => {
            let part = |of: u8| f64::from(of) / 255.0;
            NSColor::colorWithSRGBRed_green_blue_alpha(part(red), part(green), part(blue), 1.0)
        }
    }
}

/// What the app says that this field holds.
fn said(field: &NSTextField) -> Option<String> {
    for pane in shell()?.panes() {
        let at = pane.natives.borrow().iter().position(|native| matches!(native, Native::Field(its, _) if std::ptr::eq(&**its, field)));
        if let Some(at) = at {
            return match &pane.shown.borrow().nodes().get(at)?.show {
                Show::Field { text, .. } => Some(text.clone()),
                _ => None,
            };
        }
    }
    None
}

/// The app gave a text other words than the user typed. What Undo knows of the typing is about the old ones, by
/// their places, and taking it back now would change the wrong ones, or crash where the text is shorter.
fn forget_typing(editor: Option<&NSTextView>) {
    if let Some(typed) = editor.and_then(|editor| editor.undoManager()) {
        typed.removeAllActions();
    }
}

thread_local! {
    /// How large a label is with a text in a font. AppKit lays the text out to say so, which for the 200 labels of a
    /// list takes longer than to change them. A list's labels are often the same ones as before, or as each other.
    static LABELS: RefCell<HashMap<(u8, String), NSSize>> = RefCell::new(HashMap::new());
}

fn label_size(label: &NSTextField, text: &str, font: Font) -> NSSize {
    const MOST: usize = 4096;
    let known = LABELS.with_borrow(|sizes| sizes.get(&(font as u8, text.to_string())).copied());
    known.unwrap_or_else(|| {
        let size = label.intrinsicContentSize();
        LABELS.with_borrow_mut(|sizes| {
            // An app can show any number of texts, and this isn't for keeping them all.
            if sizes.len() >= MOST {
                sizes.clear();
            }
            sizes.insert((font as u8, text.to_string()), size);
        });
        size
    })
}

/// What AppKit calls the key that clicks a button.
pub(crate) fn key_of(key: Shortcut) -> &'static str {
    match key {
        Shortcut::None => "",
        Shortcut::Return => "\r",
        Shortcut::Escape => "\u{1b}",
    }
}

fn state(on: bool) -> NSInteger {
    if on { NSControlStateValueOn } else { NSControlStateValueOff }
}

impl Native {
    /// Shows `node`, which `fits` says this control can.
    pub(crate) fn show(&self, node: &Node) {
        match (self, &node.show) {
            // The pane puts the divider where the split's `at` has it.
            (Native::Nothing, _) | (Native::Scroll(..), Show::Scroll) | (Native::Divider(_), Show::Split { .. }) => {}
            (Native::Text(label), Show::Text { text, font, color }) => {
                label.setStringValue(&NSString::from_str(text));
                label.setFont(Some(&font_of(*font)));
                label.setTextColor(Some(&color_of(*color)));
            }
            (Native::Grip(_), Show::Grip) => {}
            (Native::Picture(view), Show::Picture { name, words, .. }) => {
                // Reading a photo again takes a while.
                let named = NSString::from_str(name);
                if view.image().is_none() || view.identifier().as_deref() != Some(&*named) {
                    view.setImage(picture_image(name).as_deref());
                    view.setIdentifier(Some(&named));
                }
                view.setAccessibilityLabel(Some(&NSString::from_str(words)));
            }
            (Native::Picture(view), Show::Symbol { name, words, font, color }) => {
                view.setImage(symbol_image(name, words).or_else(|| symbol_image("questionmark.square.dashed", words)).as_deref());
                // SAFETY: AppKit's own constants.
                let weight = unsafe { if matches!(font, Font::Title | Font::Heading) { NSFontWeightSemibold } else { NSFontWeightRegular } };
                view.setSymbolConfiguration(Some(&NSImageSymbolConfiguration::configurationWithPointSize_weight(font_of(*font).pointSize(), weight)));
                view.setContentTintColor(Some(&color_of(*color)));
                view.setAccessibilityLabel(Some(&NSString::from_str(words)));
            }
            (Native::Button(button), Show::Button { title, enabled, key }) => {
                button.setTitle(&NSString::from_str(title));
                button.setEnabled(*enabled);
                // Whatever AppKit says it is now: it says none for a default button while another window has the keys.
                button.setKeyEquivalent(&NSString::from_str(key_of(*key)));
            }
            (Native::Button(button), Show::PictureButton { name, words, enabled, .. }) => {
                let named = NSString::from_str(name);
                if button.identifier().as_deref() != Some(&*named) {
                    button.setImage(picture_image(name).as_deref());
                    button.setIdentifier(Some(&named));
                }
                button.setEnabled(*enabled);
                button.setAccessibilityLabel(Some(&NSString::from_str(words)));
            }
            (Native::Toggle(button), Show::Toggle { title, on }) => {
                button.setTitle(&NSString::from_str(title));
                button.setState(state(*on));
            }
            (Native::DatePicker(picker), Show::DatePicker { day }) => {
                if dates::day_of(&picker.dateValue()) != (*day).min(dates::LAST) {
                    picker.setDateValue(&dates::noon(*day));
                }
            }
            (Native::Progress(_), Show::Spinner) => {}
            (Native::Progress(bar), Show::Progress { done, of }) => {
                // Not from one value to the other by and by: the app says how far it is.
                bar.setMaxValue(f64::from((*of).max(1)));
                bar.setDoubleValue(f64::from((*done).min(*of)));
            }
            (Native::Slider(slider), Show::Slider { value, least, most }) => {
                slider.setMinValue(f64::from(*least));
                slider.setMaxValue(f64::from(*most.max(least)));
                slider.setEnabled(most > least);
                let value = (*value).min(*most).max(*least);
                slider.setDoubleValue(f64::from(value));
                if let Some(target) = target_of(slider) {
                    target.ivars().rows.set(value as usize);
                }
            }
            (Native::Popup(popup), Show::Popup { titles, chosen }) => {
                if !titles.iter().map(String::as_str).eq(popup_titles(popup).iter().map(String::as_str)) {
                    popup.removeAllItems();
                    if let Some(menu) = popup.menu() {
                        for title in titles {
                            // By the menu, since the button itself takes out an item with the same title.
                            // SAFETY: no action of its own.
                            unsafe { menu.addItemWithTitle_action_keyEquivalent(&NSString::from_str(title), None, &NSString::new()) };
                        }
                    }
                }
                popup.selectItemAtIndex(place_in(titles, *chosen));
            }
            (Native::Tabs(tabs), Show::Tabs { titles, chosen }) => {
                if !titles.iter().map(String::as_str).eq(tab_titles(tabs).iter().map(String::as_str)) {
                    tabs.setSegmentCount(titles.len() as NSInteger);
                    for (at, title) in titles.iter().enumerate() {
                        tabs.setLabel_forSegment(&NSString::from_str(title), at as NSInteger);
                    }
                }
                tabs.setSelectedSegment(place_in(titles, *chosen));
            }
            (Native::Drawing(canvas), Show::Drawing { words, shapes, .. }) => canvas.show(words, shapes),
            (Native::Field(field, _), Show::Field { text, hint, .. }) => {
                // Setting the text moves the caret, so leave what's being typed.
                let editor = field.currentEditor().and_then(|e| e.downcast::<NSTextView>().ok());
                if field.stringValue().to_string() != *text && !editor.as_ref().is_some_and(|e| e.hasMarkedText()) {
                    keep_caret(editor.as_deref(), || field.setStringValue(&NSString::from_str(text)));
                    forget_typing(editor.as_deref());
                }
                field.setPlaceholderString(Some(&NSString::from_str(hint)));
            }
            (Native::Editor(editor, _), Show::Editor { text }) => {
                if editor.string().to_string() != *text && !editor.hasMarkedText() {
                    keep_caret(Some(editor), || editor.setString(&NSString::from_str(text)));
                    forget_typing(Some(editor));
                }
            }
            (Native::Table(table, target, _), Show::Table { rows, version, movable, sorted, several, follows, selected, widths, editable, .. }) => {
                target.ivars().follows.set(*follows);
                target.ivars().editable.replace(editable.clone());
                let others = target.ivars().version.replace(*version) != *version || target.ivars().rows.get() != *rows;
                target.drop_typing(table, others);
                if target.widen(table, widths) {
                    // What the user left is no longer all of it.
                    target.note_columns(table);
                }
                target.reload(table, *rows, *movable);
                target.hold(table, *sorted, *several && !*movable, *follows, selected);
            }
            (Native::Outline(outline, target, _), Show::Outline { lines }) => target.show(outline, lines),
            _ => unreachable!("a view's kind changed"),
        }
    }

    /// Has the control show what the app says, and not what the user did.
    pub(crate) fn correct(&self, node: &Node) {
        match (self, &node.show) {
            // Its cells are as they were.
            (Native::Table(table, target, _), Show::Table { movable, sorted, several, follows, selected, .. }) => target.hold(table, *sorted, *several && !*movable, *follows, selected),
            _ => self.show(node),
        }
    }

    /// The view that has the node's place.
    pub(crate) fn outer(&self) -> Option<Retained<NSView>> {
        let view: &NSView = match self {
            Native::Nothing => return None,
            Native::Text(v) | Native::Field(v, _) => v,
            Native::Picture(v) => v,
            Native::Grip(v) => v,
            Native::Divider(v) => v,
            Native::Button(v) | Native::Toggle(v) => v,
            Native::Slider(v) => v,
            Native::Progress(v) => v,
            Native::DatePicker(v) => v,
            Native::Popup(v) => v,
            Native::Tabs(v) => v,
            Native::Drawing(v) => v,
            Native::Scroll(v, _) | Native::Editor(_, v) | Native::Table(_, _, v) | Native::Outline(_, _, v) => v,
        };
        Some(view.retain())
    }

    /// The view that VoiceOver has for this control: what scrolls it says nothing of itself.
    pub(crate) fn element(&self) -> Option<Retained<NSView>> {
        Some(match self {
            Native::Editor(v, _) => Retained::into_super(Retained::into_super(v.clone())),
            Native::Table(v, ..) => Retained::into_super(Retained::into_super(v.clone())),
            Native::Outline(v, ..) => Retained::into_super(Retained::into_super(Retained::into_super(v.clone()))),
            _ => return self.outer(),
        })
    }

    /// Has VoiceOver call it so, or by what it shows if this is empty.
    pub(crate) fn call(&self, called: &str, show: &Show) {
        let Some(view) = self.element() else { return };
        let own = match show {
            _ if !called.is_empty() => Some(called),
            Show::Grip => Some("Move"),
            Show::Split { .. } => Some("Divider"),
            Show::Picture { words, .. } | Show::PictureButton { words, .. } | Show::Drawing { words, .. } | Show::Symbol { words, .. } => Some(words.as_str()),
            _ => None,
        };
        view.setAccessibilityLabel(own.map(NSString::from_str).as_deref());
    }

    /// Shows these words when the mouse rests on it, or nothing if they are empty.
    pub(crate) fn tip(&self, words: &str) {
        if let Some(view) = self.element() {
            view.setToolTip((!words.is_empty()).then(|| NSString::from_str(words)).as_deref());
        }
    }

    /// Has a right click on it offer the node's menu.
    pub(crate) fn offer(&self, node: &Node) {
        let menu = |mtm| {
            let menu = NSMenu::new(mtm);
            // The app says which can be chosen.
            menu.setAutoenablesItems(false);
            crate::menus::fill(&menu, &node.menu, node.item, mtm);
            menu
        };
        match self {
            Native::Table(table, ..) => tables::offer(table, menu(table.mtm())),
            Native::Outline(outline, ..) => tables::offer(outline, menu(outline.mtm())),
            // These have a menu of AppKit's, or are only a place.
            Native::Nothing | Native::Scroll(..) | Native::Divider(_) | Native::Popup(_) | Native::Field(..) | Native::Editor(..) => {}
            _ => {
                if let Some(view) = self.outer() {
                    let menu = Some(menu(view.mtm())).filter(|menu| menu.numberOfItems() > 0);
                    // SAFETY: a menu whose items keep their targets.
                    unsafe { view.setMenu(menu.as_deref()) };
                }
            }
        }
    }

    /// What AppKit says the control's size is, for those that have one, when it shows this.
    pub(crate) fn size(&self, show: &Show) -> Size {
        let own = match self {
            Native::Text(label) => match show {
                Show::Text { text, font, .. } => label_size(label, text, *font),
                _ => label.intrinsicContentSize(),
            },
            Native::Field(v, _) => v.intrinsicContentSize(),
            Native::Button(v) | Native::Toggle(v) => v.intrinsicContentSize(),
            Native::Grip(v) => v.intrinsicContentSize(),
            Native::Slider(v) => v.intrinsicContentSize(),
            Native::Progress(v) => v.intrinsicContentSize(),
            Native::DatePicker(v) => v.intrinsicContentSize(),
            Native::Popup(v) => v.intrinsicContentSize(),
            Native::Tabs(v) => v.intrinsicContentSize(),
            // A symbol's. A picture's is in its node.
            Native::Picture(v) => v.intrinsicContentSize(),
            _ => NSSize::new(0.0, 0.0),
        };
        // A field has no width of its own, which AppKit says with -1.
        Size { width: own.width.max(0.0).ceil() as u32, height: own.height.max(0.0).ceil() as u32 }
    }

    pub(crate) fn place(&self, place: NSRect) {
        let Some(view) = self.outer() else { return };
        // A control draws a little outside its place, such as a button's shadow.
        let frame = view.frameForAlignmentRect(place);
        if view.frame() != frame {
            view.setFrame(frame);
        }
    }

    /// The view that has the focus when the user is in this control.
    pub(crate) fn text_view(&self) -> Option<Retained<NSTextView>> {
        match self {
            Native::Field(field, _) => field.currentEditor().and_then(|e| e.downcast::<NSTextView>().ok()),
            Native::Editor(editor, _) => Some(editor.clone()),
            _ => None,
        }
    }

    /// A control for `node`.
    pub(crate) fn new(node: &Node, mtm: MainThreadMarker) -> Native {
        let (id, item) = (node.id, node.item);
        let button = |title: &str, check: bool| {
            let target = Target::new(id, item, 0, mtm);
            let (title, object) = (NSString::from_str(title), Some::<&AnyObject>(&target));
            // SAFETY: `Target` has both actions, each taking its sender.
            let button = unsafe {
                if check {
                    NSButton::checkboxWithTitle_target_action(&title, object, Some(sel!(toggle:)), mtm)
                } else {
                    NSButton::buttonWithTitle_target_action(&title, object, Some(sel!(click:)), mtm)
                }
            };
            button.setLineBreakMode(NSLineBreakMode::ByTruncatingTail);
            keep(&button, &target);
            button
        };
        match &node.show {
            Show::Column { .. } | Show::Row { .. } | Show::Space => Native::Nothing,
            Show::Scroll => {
                let scroll = NSScrollView::new(mtm);
                let content = Content::new(mtm);
                scroll.setHasVerticalScroller(true);
                scroll.setDrawsBackground(false);
                scroll.setDocumentView(Some(&content));
                Native::Scroll(scroll, content)
            }
            Show::Text { text, font, color } => {
                let label = NSTextField::labelWithString(&NSString::from_str(text), mtm);
                label.setFont(Some(&font_of(*font)));
                label.setTextColor(Some(&color_of(*color)));
                label.setLineBreakMode(NSLineBreakMode::ByTruncatingTail);
                Native::Text(label)
            }
            Show::Grip => Native::Grip(Grip::new(id, item, mtm)),
            Show::Split { down, .. } => Native::Divider(Divider::new(id, item, *down, mtm)),
            Show::Picture { .. } | Show::Symbol { .. } => {
                let view = NSImageView::new(mtm);
                view.setImageScaling(NSImageScaling::ScaleProportionallyUpOrDown);
                let native = Native::Picture(view);
                native.show(node);
                native
            }
            Show::Button { title, .. } => {
                let native = Native::Button(button(title, false));
                native.show(node);
                native
            }
            Show::PictureButton { .. } => {
                let button = button("", false);
                button.setBordered(false);
                button.setImagePosition(NSCellImagePosition::ImageOnly);
                button.setImageScaling(NSImageScaling::ScaleProportionallyUpOrDown);
                if let Some(cell) = button.cell().and_then(|cell| cell.downcast::<NSButtonCell>().ok()) {
                    // The app has a picture of its own for what can't be clicked, if it wants one.
                    cell.setImageDimsWhenDisabled(false);
                }
                let native = Native::Button(button);
                native.show(node);
                native
            }
            Show::Toggle { title, on } => {
                let button = button(title, true);
                button.setState(state(*on));
                Native::Toggle(button)
            }
            Show::DatePicker { .. } => {
                let target = Target::new(id, item, 0, mtm);
                let picker = NSDatePicker::new(mtm);
                picker.setDatePickerStyle(NSDatePickerStyle::TextFieldAndStepper);
                picker.setDatePickerElements(NSDatePickerElementFlags::YearMonthDay);
                // The kit's days begin in 1970, and its dates have four digits for the year.
                picker.setMinDate(Some(&dates::noon(0)));
                picker.setMaxDate(Some(&dates::noon(dates::LAST)));
                // SAFETY: `Target` has the action, and lives as long as the picker (`keep`).
                unsafe {
                    picker.setTarget(Some(&target));
                    picker.setAction(Some(sel!(pickDay:)));
                }
                keep(&picker, &target);
                let native = Native::DatePicker(picker);
                native.show(node);
                native
            }
            Show::Spinner => {
                let spinner = NSProgressIndicator::new(mtm);
                spinner.setStyle(NSProgressIndicatorStyle::Spinning);
                spinner.setControlSize(NSControlSize::Small);
                // SAFETY: no sender. It turns until it's gone.
                unsafe { spinner.startAnimation(None) };
                Native::Progress(spinner)
            }
            Show::Progress { .. } => {
                let bar = NSProgressIndicator::new(mtm);
                bar.setStyle(NSProgressIndicatorStyle::Bar);
                bar.setIndeterminate(false);
                bar.setMinValue(0.0);
                let native = Native::Progress(bar);
                native.show(node);
                native
            }
            Show::Slider { .. } => {
                let target = Target::new(id, item, 0, mtm);
                // SAFETY: `Target` has the action, and lives as long as the slider (`keep`).
                let slider = unsafe { NSSlider::sliderWithTarget_action(Some(&target), Some(sel!(slide:)), mtm) };
                slider.setContinuous(true);
                keep(&slider, &target);
                let native = Native::Slider(slider);
                native.show(node);
                native
            }
            Show::Popup { .. } => {
                let target = Target::new(id, item, 0, mtm);
                let popup = NSPopUpButton::initWithFrame_pullsDown(NSPopUpButton::alloc(mtm), NSRect::ZERO, false);
                // SAFETY: as above.
                unsafe {
                    popup.setTarget(Some(&target));
                    popup.setAction(Some(sel!(pop:)));
                }
                // An item has no action of its own, and can be chosen all the same.
                popup.setAutoenablesItems(false);
                keep(&popup, &target);
                let native = Native::Popup(popup);
                native.show(node);
                native
            }
            Show::Tabs { .. } => {
                let target = Target::new(id, item, 0, mtm);
                let tabs = NSSegmentedControl::new(mtm);
                tabs.setTrackingMode(NSSegmentSwitchTracking::SelectOne);
                // SAFETY: as above.
                unsafe {
                    tabs.setTarget(Some(&target));
                    tabs.setAction(Some(sel!(tab:)));
                }
                keep(&tabs, &target);
                let native = Native::Tabs(tabs);
                native.show(node);
                native
            }
            Show::Drawing { .. } => {
                let native = Native::Drawing(Canvas::new(id, item, mtm));
                native.show(node);
                native
            }
            Show::Field { text, hint, search } => {
                let field = if *search {
                    let field = NSSearchField::new(mtm);
                    field.setStringValue(&NSString::from_str(text));
                    // Its action is for Return, as a field's is, and not for each key.
                    field.setSendsWholeSearchString(true);
                    Retained::into_super(field)
                } else {
                    NSTextField::textFieldWithString(&NSString::from_str(text), mtm)
                };
                field.setPlaceholderString(Some(&NSString::from_str(hint)));
                if let Some(cell) = field.cell() {
                    // Return is a submit; going to another view isn't.
                    cell.setSendsActionOnEndEditing(false);
                }
                let target = Target::new(id, item, 0, mtm);
                // SAFETY: `Target` has the action, and lives as long as the field (`keep`).
                unsafe {
                    field.setDelegate(Some(ProtocolObject::from_ref(&*target)));
                    field.setTarget(Some(&target));
                    field.setAction(Some(if *search { sel!(searched:) } else { sel!(submit:) }));
                }
                keep(&field, &target);
                Native::Field(field, target)
            }
            Show::Editor { text } => {
                let (editor, scroll) = Editor::scrolling(mtm);
                scroll.setBorderType(NSBorderType::BezelBorder);
                // Plain text, as typed.
                editor.setRichText(false);
                editor.setAutomaticQuoteSubstitutionEnabled(false);
                editor.setAutomaticDashSubstitutionEnabled(false);
                editor.setAllowsUndo(true);
                editor.setFont(Some(&NSFont::systemFontOfSize(NSFont::systemFontSize())));
                editor.setString(&NSString::from_str(text));
                let target = Target::new(id, item, 0, mtm);
                editor.setDelegate(Some(ProtocolObject::from_ref(&*target)));
                keep(&editor, &target);
                Native::Editor(editor, scroll)
            }
            Show::Table { titles, rows, version, movable, sorted, several, follows, selected, widths, editable, .. } => {
                let (table, target, scroll) = table(id, item, titles, *rows, mtm);
                target.ivars().editable.replace(editable.clone());
                target.ivars().version.set(*version);
                target.widen(&table, widths);
                target.put_columns(&table);
                target.ivars().movable.set(*movable);
                target.hold(&table, *sorted, *several && !*movable, *follows, selected);
                Native::Table(table, target, scroll)
            }
            Show::Outline { lines } => {
                let (view, target, scroll) = outline(id, item, lines, mtm);
                Native::Outline(view, target, scroll)
            }
        }
    }
}

/// AppKit's place for the chosen one, which is -1 for none.
pub(crate) fn place_in(titles: &[String], chosen: usize) -> NSInteger {
    if chosen < titles.len() { chosen as NSInteger } else { -1 }
}

pub(crate) fn popup_titles(popup: &NSPopUpButton) -> Vec<String> {
    popup.itemArray().iter().map(|item| item.title().to_string()).collect()
}

pub(crate) fn tab_titles(tabs: &NSSegmentedControl) -> Vec<String> {
    (0..tabs.segmentCount()).map(|at| tabs.labelForSegment(at).map(|label| label.to_string()).unwrap_or_default()).collect()
}

fn target_of(control: &NSControl) -> Option<Retained<Target>> {
    control.target()?.downcast::<Target>().ok()
}

/// Keeps an object's target as long as the object: AppKit only has a weak
/// reference to it.
pub(crate) fn keep(object: &AnyObject, target: &AnyObject) {
    static KEY: u8 = 0;
    // SAFETY: a live object, and a key that is this function's own.
    unsafe {
        objc2::ffi::objc_setAssociatedObject(
            std::ptr::from_ref(object).cast_mut().cast(),
            (&raw const KEY).cast(),
            std::ptr::from_ref(target).cast_mut().cast(),
            objc2::ffi::OBJC_ASSOCIATION_RETAIN_NONATOMIC,
        );
    }
}

/// The app's own number of the column that has a table's arrow, and whether that points down.
pub(crate) fn arrow(table: &NSTableView) -> Option<(usize, bool)> {
    let first = table.sortDescriptors().firstObject()?;
    Some((first.key()?.to_string().parse().ok()?, !first.ascending()))
}

/// How wide a table's column is, unless the app says.
const USUAL: f64 = 160.0;

fn table(id: u32, item: u32, titles: &[String], rows: usize, mtm: MainThreadMarker) -> (Retained<NSTableView>, Retained<Target>, Retained<NSScrollView>) {
    let table = Retained::into_super(Table::new(id, item, mtm));
    for (index, title) in titles.iter().enumerate() {
        let column = NSTableColumn::initWithIdentifier(NSTableColumn::alloc(mtm), &NSString::from_str(&index.to_string()));
        column.setTitle(&NSString::from_str(title));
        column.setWidth(USUAL);
        table.addTableColumn(&column);
    }
    table.setStyle(NSTableViewStyle::FullWidth);
    // The first says what a row is, and gets the room that is left.
    table.setColumnAutoresizingStyle(NSTableViewColumnAutoresizingStyle::FirstColumnOnlyAutoresizingStyle);
    table.setUsesAlternatingRowBackgroundColors(true);
    // One height for all rows: AppKit then never measures a million of them.
    table.setRowHeight(20.0);
    drags::listen_for_rows(&table);
    let target = Target::new(id, item, rows, mtm);
    // SAFETY: the target lives as long as the table (`keep`).
    unsafe {
        table.setDelegate(Some(ProtocolObject::from_ref(&*target)));
        table.setDataSource(Some(ProtocolObject::from_ref(&*target)));
        table.setTarget(Some(&target));
        table.setDoubleAction(Some(sel!(openRow:)));
    }
    keep(&table, &target);

    let scroll = NSScrollView::new(mtm);
    scroll.setHasVerticalScroller(true);
    scroll.setDocumentView(Some(&table));
    (table, target, scroll)
}

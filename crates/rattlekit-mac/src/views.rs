//! Makes AppKit controls from nodes, and changes them in place.

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSButton, NSControl, NSControlStateValueOff, NSControlStateValueOn, NSControlTextEditingDelegate, NSLayoutAttribute, NSLineBreakMode, NSScrollView,
    NSStackView, NSTableColumn, NSTableView, NSTableViewDataSource, NSTableViewDelegate, NSTableViewStyle, NSTextField, NSTextFieldDelegate,
    NSUserInterfaceItemIdentification, NSUserInterfaceLayoutOrientation, NSView,
};
use objc2_foundation::{NSArray, NSEdgeInsets, NSIndexSet, NSInteger, NSNotification, NSObject, NSObjectProtocol, NSString};
use rattlekit::{Event, Node};
use std::cell::Cell;

use crate::{send, shell};

/// The control that shows a node.
#[derive(Clone)]
pub(crate) enum Native {
    Stack(#[allow(dead_code, reason = "keeps the container for its index")] Retained<NSStackView>),
    Text(Retained<NSTextField>),
    Button(Retained<NSButton>),
    Toggle(Retained<NSButton>),
    Field(Retained<NSTextField>, #[allow(dead_code, reason = "a field's delegate is weak")] Retained<Target>),
    Table(Retained<NSTableView>, Retained<Target>),
}

pub(crate) struct TargetIvars {
    id: u32,
    rows: Cell<usize>,
    /// Set while the shell changes a table, whose selection then isn't the user's.
    quiet: Cell<bool>,
}

define_class!(
    /// What AppKit calls for one control.
    // SAFETY: NSObject has no rules for subclasses, and this has no Drop.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "RattlekitTarget"]
    #[ivars = TargetIvars]
    pub(crate) struct Target;

    unsafe impl NSObjectProtocol for Target {}

    impl Target {
        #[unsafe(method(click:))]
        fn click(&self, _sender: &NSButton) {
            send(Event::Click { id: self.ivars().id });
        }

        #[unsafe(method(toggle:))]
        fn toggle(&self, sender: &NSButton) {
            send(Event::Toggle { id: self.ivars().id, on: sender.state() == NSControlStateValueOn });
        }
    }

    unsafe impl NSControlTextEditingDelegate for Target {
        #[unsafe(method(controlTextDidChange:))]
        fn text_did_change(&self, notification: &NSNotification) {
            if let Some(field) = notification.object().and_then(|o| o.downcast::<NSControl>().ok()) {
                send(Event::Edit { id: self.ivars().id, text: field.stringValue().to_string() });
            }
        }
    }

    unsafe impl NSTextFieldDelegate for Target {}

    unsafe impl NSTableViewDataSource for Target {
        #[unsafe(method(numberOfRowsInTableView:))]
        fn number_of_rows(&self, _table: &NSTableView) -> NSInteger {
            self.ivars().rows.get() as NSInteger
        }
    }

    unsafe impl NSTableViewDelegate for Target {
        #[unsafe(method_id(tableView:viewForTableColumn:row:))]
        fn view_for(&self, table: &NSTableView, column: Option<&NSTableColumn>, row: NSInteger) -> Option<Retained<NSView>> {
            column.and_then(|column| self.cell_view(table, column, row))
        }

        #[unsafe(method(tableViewSelectionDidChange:))]
        fn selection_did_change(&self, notification: &NSNotification) {
            if self.ivars().quiet.get() {
                return;
            }
            if let Some(table) = notification.object().and_then(|o| o.downcast::<NSTableView>().ok()) {
                send(Event::Select { id: self.ivars().id, row: usize::try_from(table.selectedRow()).ok() });
            }
        }
    }
);

impl Target {
    fn new(id: u32, rows: usize, mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(TargetIvars { id, rows: Cell::new(rows), quiet: Cell::new(false) });
        // SAFETY: NSObject's init.
        unsafe { msg_send![super(this), init] }
    }

    /// A row's text in a column, in a view that has scrolled away if there is one.
    fn cell_view(&self, table: &NSTableView, column: &NSTableColumn, row: NSInteger) -> Option<Retained<NSView>> {
        let name = column.identifier();
        let text = shell()?.cell(self.ivars().id, usize::try_from(row).ok()?, name.to_string().parse().ok()?);
        // SAFETY: a look-up by identifier, whose owner may be nil.
        let used = unsafe { table.makeViewWithIdentifier_owner(&name, None) }.and_then(|v| v.downcast::<NSTextField>().ok());
        let label = used.unwrap_or_else(|| {
            let label = NSTextField::labelWithString(&NSString::new(), self.mtm());
            label.setIdentifier(Some(&name));
            label.setLineBreakMode(NSLineBreakMode::ByTruncatingTail);
            label
        });
        label.setStringValue(&NSString::from_str(&text));
        Some(Retained::into_super(Retained::into_super(label)))
    }

    /// Shows the app's text again in each cell that has a view. Reloading the
    /// table instead makes every row's view anew, which takes a whole frame.
    fn refresh(&self, table: &NSTableView) {
        let id = self.ivars().id;
        let Some(shell) = shell() else { return };
        table.enumerateAvailableRowViewsUsingBlock(&RcBlock::new(|_, row: NSInteger| {
            for column in 0..table.numberOfColumns() {
                let label = table.viewAtColumn_row_makeIfNecessary(column, row, false).and_then(|v| v.downcast::<NSTextField>().ok());
                let Some((label, row)) = label.zip(usize::try_from(row).ok()) else { continue };
                // The user may have moved the columns: a cell's name is its own.
                let Some(column) = label.identifier().and_then(|name| name.to_string().parse().ok()) else { continue };
                label.setStringValue(&NSString::from_str(&shell.cell(id, row, column)));
            }
        }));
    }

    /// Brings the table up to date, keeping the selected row if it's still there.
    fn reload(&self, table: &NSTableView, rows: usize) {
        if rows == self.ivars().rows.get() {
            return self.refresh(table);
        }
        let selected = table.selectedRow();
        self.ivars().rows.set(rows);
        self.ivars().quiet.set(true);
        table.reloadData();
        if usize::try_from(selected).is_ok_and(|s| s < rows) {
            table.selectRowIndexes_byExtendingSelection(&NSIndexSet::indexSetWithIndex(selected as usize), false);
        }
        self.ivars().quiet.set(false);
        if table.selectedRow() != selected {
            send(Event::Select { id: self.ivars().id, row: usize::try_from(table.selectedRow()).ok() });
        }
    }
}

fn state(on: bool) -> NSInteger {
    if on { NSControlStateValueOn } else { NSControlStateValueOff }
}

impl Native {
    /// Shows `node`, which `difference` says this control can.
    pub(crate) fn show(&self, node: &Node) {
        match (self, node) {
            (Native::Text(label), Node::Text { text }) => label.setStringValue(&NSString::from_str(text)),
            (Native::Button(button), Node::Button { title, enabled, .. }) => {
                button.setTitle(&NSString::from_str(title));
                button.setEnabled(*enabled);
            }
            (Native::Toggle(button), Node::Toggle { title, on, .. }) => {
                button.setTitle(&NSString::from_str(title));
                button.setState(state(*on));
            }
            (Native::Field(field, _), Node::Field { text, hint, .. }) => {
                // Setting the text moves the caret, so leave what's being typed.
                if field.stringValue().to_string() != *text {
                    field.setStringValue(&NSString::from_str(text));
                }
                field.setPlaceholderString(Some(&NSString::from_str(hint)));
            }
            (Native::Table(table, target), Node::Table { rows, .. }) => target.reload(table, *rows),
            _ => unreachable!("difference changed a view's kind"),
        }
    }

    fn view(&self) -> &NSView {
        match self {
            Native::Stack(v) => v,
            Native::Text(v) => v,
            Native::Button(v) | Native::Toggle(v) => v,
            Native::Field(v, _) => v,
            Native::Table(v, _) => v,
        }
    }

    /// The view, for checks that act on it.
    pub(crate) fn control(&self) -> Option<&NSControl> {
        match self {
            Native::Stack(_) => None,
            Native::Text(v) | Native::Field(v, _) => Some(v),
            Native::Button(v) | Native::Toggle(v) => Some(v),
            Native::Table(v, _) => Some(v),
        }
    }
}

/// The window's content, and the control for each node, by its place.
pub(crate) fn build(nodes: &[Node], mtm: MainThreadMarker) -> (Retained<NSView>, Vec<Native>) {
    let mut natives = Vec::with_capacity(nodes.len());
    let mut at = 0;
    let mut tops = Vec::new();
    while at < nodes.len() {
        tops.push(make(nodes, &mut at, &mut natives, mtm));
    }
    let content = stack(&tops, NSUserInterfaceLayoutOrientation::Vertical, mtm);
    content.setEdgeInsets(NSEdgeInsets { top: 20.0, left: 20.0, bottom: 20.0, right: 20.0 });
    (Retained::into_super(content), natives)
}

/// Makes the view at `at`, with what it holds, and moves past them.
fn make(nodes: &[Node], at: &mut usize, natives: &mut Vec<Native>, mtm: MainThreadMarker) -> Retained<NSView> {
    let node = &nodes[*at];
    let place = *at;
    *at += 1;
    if let Node::Column { count } | Node::Row { count } = node {
        // Holds the place of the stack, which is made after its children.
        natives.push(Native::Text(NSTextField::labelWithString(&NSString::new(), mtm)));
        let below: Vec<_> = (0..*count).map(|_| make(nodes, at, natives, mtm)).collect();
        let orientation = match node {
            Node::Column { .. } => NSUserInterfaceLayoutOrientation::Vertical,
            _ => NSUserInterfaceLayoutOrientation::Horizontal,
        };
        let stack = stack(&below, orientation, mtm);
        natives[place] = Native::Stack(stack.clone());
        return Retained::into_super(stack);
    }
    let (native, outer) = leaf(node, mtm);
    let view = outer.unwrap_or_else(|| native.view().retain_view());
    natives.push(native);
    view
}

trait RetainView {
    fn retain_view(&self) -> Retained<NSView>;
}

impl RetainView for NSView {
    fn retain_view(&self) -> Retained<NSView> {
        objc2::Message::retain(self)
    }
}

fn stack(views: &[Retained<NSView>], orientation: NSUserInterfaceLayoutOrientation, mtm: MainThreadMarker) -> Retained<NSStackView> {
    let stack = NSStackView::stackViewWithViews(&NSArray::from_retained_slice(views), mtm);
    stack.setOrientation(orientation);
    stack.setAlignment(if orientation == NSUserInterfaceLayoutOrientation::Vertical { NSLayoutAttribute::Leading } else { NSLayoutAttribute::CenterY });
    stack.setSpacing(8.0);
    stack
}

/// A control, and the view to place if it isn't the control itself.
fn leaf(node: &Node, mtm: MainThreadMarker) -> (Native, Option<Retained<NSView>>) {
    let button = |id: u32, title: &str, check: bool| {
        let target = Target::new(id, 0, mtm);
        let (title, object) = (NSString::from_str(title), Some::<&AnyObject>(&target));
        // SAFETY: `Target` has both actions, each taking its sender.
        let button = unsafe {
            if check {
                NSButton::checkboxWithTitle_target_action(&title, object, Some(sel!(toggle:)), mtm)
            } else {
                NSButton::buttonWithTitle_target_action(&title, object, Some(sel!(click:)), mtm)
            }
        };
        keep(&button, &target);
        button
    };
    match node {
        Node::Text { text } => (Native::Text(NSTextField::labelWithString(&NSString::from_str(text), mtm)), None),
        Node::Button { id, title, enabled } => {
            let button = button(*id, title, false);
            button.setEnabled(*enabled);
            (Native::Button(button), None)
        }
        Node::Toggle { id, title, on } => {
            let button = button(*id, title, true);
            button.setState(state(*on));
            (Native::Toggle(button), None)
        }
        Node::Field { id, text, hint } => {
            let field = NSTextField::textFieldWithString(&NSString::from_str(text), mtm);
            field.setPlaceholderString(Some(&NSString::from_str(hint)));
            let target = Target::new(*id, 0, mtm);
            // SAFETY: the target lives as long as the field (`keep`).
            unsafe { field.setDelegate(Some(ProtocolObject::from_ref(&*target))) };
            keep(&field, &target);
            field.widthAnchor().constraintGreaterThanOrEqualToConstant(200.0).setActive(true);
            (Native::Field(field, target), None)
        }
        Node::Table { id, titles, rows, .. } => {
            let (table, target, scroll) = table(*id, titles, *rows, mtm);
            (Native::Table(table, target), Some(Retained::into_super(scroll)))
        }
        Node::Column { .. } | Node::Row { .. } => unreachable!("made with what it holds"),
    }
}

/// Keeps a control's target as long as the control: AppKit only has a weak
/// reference to it.
fn keep(control: &NSControl, target: &Target) {
    static KEY: u8 = 0;
    // SAFETY: a live object, and a key that is this function's own.
    unsafe {
        objc2::ffi::objc_setAssociatedObject(
            std::ptr::from_ref(control).cast_mut().cast(),
            (&raw const KEY).cast(),
            std::ptr::from_ref(target).cast_mut().cast(),
            objc2::ffi::OBJC_ASSOCIATION_RETAIN_NONATOMIC,
        );
    }
}

fn table(id: u32, titles: &[String], rows: usize, mtm: MainThreadMarker) -> (Retained<NSTableView>, Retained<Target>, Retained<NSScrollView>) {
    let table = NSTableView::new(mtm);
    for (index, title) in titles.iter().enumerate() {
        let column = NSTableColumn::initWithIdentifier(NSTableColumn::alloc(mtm), &NSString::from_str(&index.to_string()));
        column.setTitle(&NSString::from_str(title));
        column.setWidth(160.0);
        table.addTableColumn(&column);
    }
    table.setStyle(NSTableViewStyle::FullWidth);
    table.setUsesAlternatingRowBackgroundColors(true);
    // One height for all rows: AppKit then never measures a million of them.
    table.setRowHeight(20.0);
    let target = Target::new(id, rows, mtm);
    // SAFETY: the target lives as long as the table (`keep`).
    unsafe {
        table.setDelegate(Some(ProtocolObject::from_ref(&*target)));
        table.setDataSource(Some(ProtocolObject::from_ref(&*target)));
    }
    keep(&table, &target);

    let scroll = NSScrollView::new(mtm);
    scroll.setHasVerticalScroller(true);
    scroll.setDocumentView(Some(&table));
    scroll.widthAnchor().constraintGreaterThanOrEqualToConstant(320.0).setActive(true);
    scroll.heightAnchor().constraintGreaterThanOrEqualToConstant(160.0).setActive(true);
    (table, target, scroll)
}

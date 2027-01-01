//! What AppKit calls for an outline: its lines as a tree of numbers.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{
    NSControlTextEditingDelegate, NSLineBreakMode, NSOutlineView, NSOutlineViewDataSource, NSOutlineViewDelegate, NSScrollView, NSTableColumn, NSTextField,
    NSUserInterfaceItemIdentification, NSView,
};
use objc2_foundation::{NSIndexSet, NSInteger, NSNotification, NSNumber, NSObject, NSObjectProtocol, NSString};
use rattleview::{Event, Line};

use crate::send;
use crate::tables::Lines;
use crate::views::keep;

#[derive(Default)]
struct Tree {
    lines: Vec<Line>,
    titles: HashMap<u32, String>,
    /// The lines in each, and those in none.
    below: HashMap<Option<u32>, Vec<u32>>,
    /// AppKit knows a line by its object, so a line keeps it for good.
    objects: HashMap<u32, Retained<NSNumber>>,
}

impl Tree {
    fn set(&mut self, lines: &[Line]) {
        self.titles.clear();
        self.below.clear();
        let mut around: Vec<(u32, u32)> = Vec::new();
        for Line { line, level, title } in lines {
            // AppKit can't have a line in two places: the first one counts.
            if self.titles.contains_key(line) {
                continue;
            }
            while around.last().is_some_and(|(_, outer)| outer >= level) {
                around.pop();
            }
            self.below.entry(around.last().map(|(line, _)| *line)).or_default().push(*line);
            self.titles.insert(*line, title.clone());
            self.objects.entry(*line).or_insert_with(|| NSNumber::new_u32(*line));
            around.push((*line, *level));
        }
        self.objects.retain(|line, _| self.titles.contains_key(line));
        self.lines = lines.to_vec();
    }

    fn below(&self, line: Option<u32>) -> &[u32] {
        self.below.get(&line).map_or(&[], |v| v)
    }
}

pub(crate) struct OutlineIvars {
    id: u32,
    item: u32,
    tree: RefCell<Tree>,
    quiet: Cell<bool>,
}

fn number(item: Option<&AnyObject>) -> Option<u32> {
    item.and_then(|i| i.downcast_ref::<NSNumber>()).map(|n| n.as_u32())
}

define_class!(
    // SAFETY: NSObject has no rules for subclasses, and this has no Drop.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "RattleViewOutlineTarget"]
    #[ivars = OutlineIvars]
    pub(crate) struct OutlineTarget;

    unsafe impl NSObjectProtocol for OutlineTarget {}

    unsafe impl NSControlTextEditingDelegate for OutlineTarget {}

    unsafe impl NSOutlineViewDataSource for OutlineTarget {
        #[unsafe(method(outlineView:numberOfChildrenOfItem:))]
        fn count(&self, _outline: &NSOutlineView, item: Option<&AnyObject>) -> NSInteger {
            self.ivars().tree.borrow().below(number(item)).len() as NSInteger
        }

        #[unsafe(method_id(outlineView:child:ofItem:))]
        fn child(&self, _outline: &NSOutlineView, index: NSInteger, item: Option<&AnyObject>) -> Retained<AnyObject> {
            let tree = self.ivars().tree.borrow();
            let line = usize::try_from(index).ok().and_then(|i| tree.below(number(item)).get(i).copied());
            let object = line.and_then(|line| tree.objects.get(&line).cloned()).unwrap_or_else(|| NSNumber::new_u32(u32::MAX));
            object.into()
        }

        #[unsafe(method(outlineView:isItemExpandable:))]
        fn opens(&self, _outline: &NSOutlineView, item: &AnyObject) -> bool {
            !self.ivars().tree.borrow().below(number(Some(item))).is_empty()
        }
    }

    unsafe impl NSOutlineViewDelegate for OutlineTarget {
        #[unsafe(method_id(outlineView:viewForTableColumn:item:))]
        fn view_for(&self, outline: &NSOutlineView, _column: Option<&NSTableColumn>, item: &AnyObject) -> Option<Retained<NSView>> {
            let name = NSString::from_str("line");
            // SAFETY: a look-up by identifier, whose owner may be nil.
            let used = unsafe { outline.makeViewWithIdentifier_owner(&name, None) }.and_then(|v| v.downcast::<NSTextField>().ok());
            let label = used.unwrap_or_else(|| {
                let label = NSTextField::labelWithString(&NSString::new(), self.mtm());
                label.setIdentifier(Some(&name));
                label.setLineBreakMode(NSLineBreakMode::ByTruncatingTail);
                label
            });
            label.setStringValue(&NSString::from_str(&self.title(number(Some(item)))));
            Some(Retained::into_super(Retained::into_super(label)))
        }

        #[unsafe(method(outlineViewSelectionDidChange:))]
        fn selection_did_change(&self, notification: &NSNotification) {
            if self.ivars().quiet.get() {
                return;
            }
            if let Some(outline) = notification.object().and_then(|o| o.downcast::<NSOutlineView>().ok()) {
                self.pick(selected(&outline));
            }
        }
    }
);

/// The line that a row shows.
pub(crate) fn line_at(outline: &NSOutlineView, row: NSInteger) -> Option<u32> {
    number(outline.itemAtRow(row).as_deref())
}

fn selected(outline: &NSOutlineView) -> Option<u32> {
    number(outline.itemAtRow(outline.selectedRow()).as_deref())
}

impl OutlineTarget {
    fn pick(&self, line: Option<u32>) {
        send(Event::Pick { id: self.ivars().id, item: self.ivars().item, line });
    }

    fn title(&self, line: Option<u32>) -> String {
        line.and_then(|line| self.ivars().tree.borrow().titles.get(&line).cloned()).unwrap_or_default()
    }

    /// The row of a line, unless a closed line hides it.
    pub(crate) fn row(&self, outline: &NSOutlineView, line: u32) -> Option<usize> {
        let object = self.ivars().tree.borrow().objects.get(&line).cloned()?;
        // SAFETY: one of this outline's own items.
        usize::try_from(unsafe { outline.rowForItem(Some(&object)) }).ok()
    }

    /// Shows these lines. What the user closed stays closed, what is
    /// selected stays so while it's there, and new lines are open.
    pub(crate) fn show(&self, outline: &NSOutlineView, lines: &[Line]) {
        let same = {
            let tree = self.ivars().tree.borrow();
            tree.lines.len() == lines.len() && tree.lines.iter().zip(lines).all(|(a, b)| a.line == b.line && a.level == b.level)
        };
        let before: HashSet<u32> = self.ivars().tree.borrow().below.keys().flatten().copied().collect();
        self.ivars().tree.borrow_mut().set(lines);
        if same {
            for row in 0..outline.numberOfRows() {
                if let Some(label) = outline.viewAtColumn_row_makeIfNecessary(0, row, false).and_then(|v| v.downcast::<NSTextField>().ok()) {
                    label.setStringValue(&NSString::from_str(&self.title(number(outline.itemAtRow(row).as_deref()))));
                }
            }
            return;
        }
        let was = selected(outline);
        self.ivars().quiet.set(true);
        outline.reloadData();
        // In the order of the lines: a line can open once what it's in has.
        let opening: Vec<_> = {
            let tree = self.ivars().tree.borrow();
            let new = |l: &&Line| !before.contains(&l.line) && !tree.below(Some(l.line)).is_empty();
            lines.iter().filter(new).filter_map(|l| tree.objects.get(&l.line).cloned()).collect()
        };
        for object in opening {
            // SAFETY: one of this outline's own items.
            unsafe { outline.expandItem(Some(&object)) };
        }
        match was.and_then(|line| self.row(outline, line)) {
            Some(row) => outline.selectRowIndexes_byExtendingSelection(&NSIndexSet::indexSetWithIndex(row), false),
            // SAFETY: no sender.
            None => unsafe { outline.deselectAll(None) },
        }
        self.ivars().quiet.set(false);
        if selected(outline) != was {
            self.pick(selected(outline));
        }
    }
}

pub(crate) fn outline(id: u32, item: u32, lines: &[Line], mtm: MainThreadMarker) -> (Retained<NSOutlineView>, Retained<OutlineTarget>, Retained<NSScrollView>) {
    let outline: Retained<NSOutlineView> = Retained::into_super(Lines::new(mtm));
    let column = NSTableColumn::initWithIdentifier(NSTableColumn::alloc(mtm), &NSString::from_str("line"));
    outline.addTableColumn(&column);
    // SAFETY: a column that the outline has.
    unsafe { outline.setOutlineTableColumn(Some(&column)) };
    outline.setHeaderView(None);
    outline.setRowHeight(22.0);
    let target = OutlineTarget::alloc(mtm).set_ivars(OutlineIvars { id, item, tree: RefCell::default(), quiet: Cell::new(false) });
    // SAFETY: NSObject's init; and the target lives as long as the outline (`keep`).
    let target: Retained<OutlineTarget> = unsafe { msg_send![super(target), init] };
    unsafe {
        outline.setDataSource(Some(ProtocolObject::from_ref(&*target)));
        outline.setDelegate(Some(ProtocolObject::from_ref(&*target)));
    }
    keep(&outline, &target);
    target.show(&outline, lines);
    let scroll = NSScrollView::new(mtm);
    scroll.setHasVerticalScroller(true);
    scroll.setDocumentView(Some(&outline));
    (outline, target, scroll)
}

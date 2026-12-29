//! What the user drags: files onto a window, and a row by its grip.

use std::cell::Cell;
use std::ffi::c_void;
use std::path::PathBuf;
use std::ptr::NonNull;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Bool, ProtocolObject};
use objc2::{AnyThread, ClassType, DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{
    NSAccessibility, NSAccessibilityCustomAction, NSColor, NSCursor, NSDragOperation, NSDraggingInfo, NSEvent, NSImageView, NSPasteboard, NSPasteboardTypeFileURL,
    NSPasteboardURLReadingContentsConformToTypesKey, NSPasteboardURLReadingFileURLsOnlyKey, NSScrollView, NSTextView, NSView,
};
use objc2_foundation::{NSArray, NSComparisonResult, NSDictionary, NSNumber, NSObject, NSObjectProtocol, NSPoint, NSString, NSURL};
use rattlekit::{Dialog, Drops, Event, Show};

use crate::pane::Pane;
use crate::views::{Content, symbol_image};
use crate::{dialogs, send, shell};

pub(crate) type Info = ProtocolObject<dyn NSDraggingInfo>;

/// Files, which is all that a window takes.
pub(crate) fn listen(content: &Content) {
    // SAFETY: AppKit's own constant.
    content.registerForDraggedTypes(&NSArray::from_slice(&[unsafe { NSPasteboardTypeFileURL }]));
}

/// What the app takes on this window now. A question that waits is on the first one.
fn wanted(pane: &Pane) -> Drops {
    let Some(shell) = shell().filter(|_| pane.window.attachedSheet().is_none()) else { return Drops::Nothing };
    shell.drops(pane.id)
}

/// The dragged files that are of the kind that the app takes.
fn files(drops: Drops, board: &NSPasteboard) -> Vec<PathBuf> {
    let kind = match drops {
        Drops::Nothing => return Vec::new(),
        // Any file but a folder. One that isn't text says so when it's read.
        Drops::Text { .. } => "public.data",
        Drops::Picture { .. } => "public.image",
    };
    let kinds = NSArray::from_retained_slice(&[NSString::from_str(kind)]);
    // SAFETY: the keys are AppKit's own constants, with values of the types that it names for them.
    let found = unsafe {
        let options = NSDictionary::from_slices::<NSString>(
            &[NSPasteboardURLReadingFileURLsOnlyKey, NSPasteboardURLReadingContentsConformToTypesKey],
            &[&*NSNumber::new_bool(true) as &AnyObject, &*kinds as &AnyObject],
        );
        board.readObjectsForClasses_options(&NSArray::from_slice(&[NSURL::class()]), Some(&options))
    };
    let path = |found: Retained<AnyObject>| Some(PathBuf::from(found.downcast::<NSURL>().ok()?.path()?.to_string()));
    found.map_or_else(Vec::new, |found| found.iter().filter_map(path).collect())
}

/// Files come over a window: whether the app takes any of them.
pub(crate) fn over(pane: &Pane, info: &Info) -> NSDragOperation {
    let takes = !files(wanted(pane), &info.draggingPasteboard()).is_empty();
    show_target(&pane.content, takes);
    if takes { NSDragOperation::Copy } else { NSDragOperation::None }
}

/// The user lets go of them: the app gets each as if chosen in a file panel.
pub(crate) fn dropped(pane: &Pane, info: &Info) -> bool {
    show_target(&pane.content, false);
    let drops = wanted(pane);
    let files = files(drops, &info.draggingPasteboard());
    for file in &files {
        let dialog = match drops {
            Drops::Nothing => break,
            Drops::Text { id } => Dialog::Open { id },
            Drops::Picture { id } => Dialog::Picture { id },
        };
        dialogs::finish(dialog, Some(file.display().to_string()));
    }
    !files.is_empty()
}

/// A line around the window's content, as long as what is dragged can be dropped there.
pub(crate) fn show_target(content: &Content, is_target: bool) {
    content.setWantsLayer(true);
    if let Some(layer) = content.layer() {
        layer.setBorderColor(Some(&NSColor::controlAccentColor().CGColor()));
        layer.setBorderWidth(if is_target { 3.0 } else { 0.0 });
    }
}

define_class!(
    /// A text view, which by itself takes a file and puts its path in the text. If the app takes
    /// files, they are for the window.
    // SAFETY: NSTextView's rules for subclasses are kept, and this has no Drop.
    #[unsafe(super(NSTextView))]
    #[thread_kind = MainThreadOnly]
    #[name = "RattlekitEditor"]
    pub(crate) struct Editor;

    impl Editor {
        #[unsafe(method(draggingEntered:))]
        fn entered(&self, info: &Info) -> NSDragOperation {
            match self.window_for(info) {
                Some(pane) => over(&pane, info),
                None => unsafe { msg_send![super(self), draggingEntered: info] },
            }
        }

        #[unsafe(method(draggingUpdated:))]
        fn updated(&self, info: &Info) -> NSDragOperation {
            match self.window_for(info) {
                Some(pane) => over(&pane, info),
                None => unsafe { msg_send![super(self), draggingUpdated: info] },
            }
        }

        #[unsafe(method(draggingExited:))]
        fn exited(&self, info: Option<&Info>) {
            match info.and_then(|info| self.window_for(info)) {
                Some(pane) => show_target(&pane.content, false),
                None => unsafe { msg_send![super(self), draggingExited: info] },
            }
        }

        #[unsafe(method(prepareForDragOperation:))]
        fn prepare(&self, info: &Info) -> bool {
            self.window_for(info).is_some() || unsafe { msg_send![super(self), prepareForDragOperation: info] }
        }

        #[unsafe(method(performDragOperation:))]
        fn perform(&self, info: &Info) -> bool {
            match self.window_for(info) {
                Some(pane) => dropped(&pane, info),
                None => unsafe { msg_send![super(self), performDragOperation: info] },
            }
        }

        #[unsafe(method(concludeDragOperation:))]
        fn conclude(&self, info: Option<&Info>) {
            if info.and_then(|info| self.window_for(info)).is_none() {
                unsafe { msg_send![super(self), concludeDragOperation: info] }
            }
        }
    }
);

impl Editor {
    /// An editor, and the view that scrolls it.
    pub(crate) fn scrolling(_mtm: MainThreadMarker) -> (Retained<NSTextView>, Retained<NSScrollView>) {
        // SAFETY: NSTextView's own class method, which makes one of the class that it's called on.
        let scroll: Retained<NSScrollView> = unsafe { msg_send![Self::class(), scrollableTextView] };
        let editor = scroll.documentView().and_then(|v| v.downcast::<Editor>().ok()).expect("it scrolls one of these");
        (Retained::into_super(editor), scroll)
    }

    /// This editor's window, if it takes files and there are some.
    fn window_for(&self, info: &Info) -> Option<std::rc::Rc<Pane>> {
        // SAFETY: AppKit's own constant.
        let has_files = info.draggingPasteboard().types().is_some_and(|types| types.containsObject(unsafe { NSPasteboardTypeFileURL }));
        let window = self.window().filter(|_| has_files)?;
        shell()?.panes().into_iter().find(|p| p.window == window && shell().is_some_and(|s| s.drops(p.id) != Drops::Nothing))
    }
}

pub(crate) struct GripIvars {
    id: u32,
    item: u32,
    /// Where in the grip the user took hold of it.
    held: Cell<Option<f64>>,
}

define_class!(
    /// What the user drags a row by. The rows change places while they do.
    // SAFETY: NSImageView's rules for subclasses are kept, and this has no Drop.
    #[unsafe(super(NSImageView))]
    #[thread_kind = MainThreadOnly]
    #[name = "RattlekitGrip"]
    #[ivars = GripIvars]
    pub(crate) struct Grip;

    impl Grip {
        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, event: &NSEvent) {
            self.ivars().held.set(Some(self.convertPoint_fromView(event.locationInWindow(), None).y - self.bounds().size.height / 2.0));
            NSCursor::closedHandCursor().push();
            self.setContentTintColor(Some(&NSColor::controlAccentColor()));
        }

        #[unsafe(method(mouseDragged:))]
        fn mouse_dragged(&self, event: &NSEvent) {
            let Some(held) = self.ivars().held.get() else { return };
            // At the end of a long list, it scrolls on.
            self.autoscroll(event);
            // SAFETY: reads the view's parent, on the main thread.
            let Some(parent) = (unsafe { self.superview() }) else { return };
            self.drag_to(parent.convertPoint_fromView(event.locationInWindow(), None).y - if self.isFlipped() { held } else { -held });
        }

        #[unsafe(method(mouseUp:))]
        fn mouse_up(&self, _event: &NSEvent) {
            if self.ivars().held.take().is_some() {
                NSCursor::pop_class();
                self.setContentTintColor(Some(&NSColor::tertiaryLabelColor()));
            }
        }

        /// So that the window doesn't move with it.
        #[unsafe(method(mouseDownCanMoveWindow))]
        fn moves_window(&self) -> bool {
            false
        }

        #[unsafe(method(resetCursorRects))]
        fn reset_cursors(&self) {
            self.addCursorRect_cursor(self.bounds(), &NSCursor::openHandCursor());
        }
    }
);

impl Grip {
    pub(crate) fn new(id: u32, item: u32, mtm: MainThreadMarker) -> Retained<Grip> {
        let this = Self::alloc(mtm).set_ivars(GripIvars { id, item, held: Cell::new(None) });
        // SAFETY: NSImageView's init.
        let this: Retained<Grip> = unsafe { msg_send![super(this), init] };
        this.setImage(symbol_image("line.3.horizontal", "Move").as_deref());
        this.setContentTintColor(Some(&NSColor::tertiaryLabelColor()));
        this.setAccessibilityLabel(Some(&NSString::from_str("Move")));
        // VoiceOver can't drag, and has these in its actions menu.
        let action = |name: &str, down: bool| {
            let act = RcBlock::new(move || Bool::new(step(id, item, down)));
            NSAccessibilityCustomAction::initWithName_handler(NSAccessibilityCustomAction::alloc(), &NSString::from_str(name), Some(&act))
        };
        this.setAccessibilityCustomActions(Some(&NSArray::from_retained_slice(&[action("Move Up", false), action("Move Down", true)])));
        this
    }

    /// The user has the grip's middle at `y` in its parent. It goes past each other whose middle that is beyond.
    fn drag_to(&self, y: f64) {
        let (id, item) = (self.ivars().id, self.ivars().item);
        let grips = grips(id, item);
        let Some(at) = grips.iter().position(|(other, _)| *other == item) else { return };
        let below = grips.iter().skip(at + 1).rev().find(|(_, middle)| *middle < y);
        let above = grips.iter().take(at).find(|(_, middle)| *middle > y);
        if let Some((to, _)) = below.or(above) {
            send(Event::Move { id, item, to: *to });
        }
    }
}

/// The grips that this one can change places with, with their middles, from the top.
fn grips(id: u32, item: u32) -> Vec<(u32, f64)> {
    let Some(pane) = shell().and_then(|s| s.pane_of(id, item)) else { return Vec::new() };
    let mut all: Vec<(u32, Retained<NSView>)> = Vec::new();
    for (node, native) in pane.shown.borrow().nodes().iter().zip(pane.natives.borrow().iter()) {
        if node.id == id && node.show == Show::Grip {
            all.extend(native.outer().map(|view| (node.item, view)));
        }
    }
    // SAFETY: reads the views' parents, on the main thread.
    let parent = |view: &NSView| unsafe { view.superview() };
    let own = all.iter().find(|(other, _)| *other == item).and_then(|(_, view)| parent(view));
    let mut grips: Vec<(u32, f64)> = all.iter().filter(|(_, view)| parent(view) == own).map(|(item, view)| (*item, view.frame().origin.y + view.frame().size.height / 2.0)).collect();
    grips.sort_by(|a, b| a.1.total_cmp(&b.1));
    grips
}

/// Moves a row by one place: whether there is one.
fn step(id: u32, item: u32, down: bool) -> bool {
    let grips = grips(id, item);
    let Some(at) = grips.iter().position(|(other, _)| *other == item) else { return false };
    let to = if down { grips.get(at + 1) } else { at.checked_sub(1).and_then(|at| grips.get(at)) };
    if let Some((to, _)) = to {
        send(Event::Move { id, item, to: *to });
    }
    to.is_some()
}

/// Puts a view's own views in this order, which VoiceOver reads them in. None leaves the window,
/// so the focus stays too.
pub(crate) fn sort(parent: &NSView, order: &[Retained<NSView>]) {
    let now = parent.subviews();
    if now.iter().eq(order.iter().cloned()) {
        return;
    }
    let places: std::collections::HashMap<*const NSView, usize> = order.iter().enumerate().map(|(at, view)| (Retained::as_ptr(view), at)).collect();
    unsafe extern "C-unwind" fn compare(a: NonNull<NSView>, b: NonNull<NSView>, places: *mut c_void) -> NSComparisonResult {
        // SAFETY: the map below, which outlives the sorting.
        let places = unsafe { &*places.cast::<std::collections::HashMap<*const NSView, usize>>() };
        let place = |view: NonNull<NSView>| places.get(&view.as_ptr().cast_const()).copied().unwrap_or(usize::MAX);
        place(a).cmp(&place(b)).into()
    }
    // SAFETY: the function only reads the map, and AppKit calls it only until this returns.
    unsafe { parent.sortSubviewsUsingFunction_context(compare, (&raw const places).cast_mut().cast()) };
}

define_class!(
    /// Stands in for AppKit's side of a drag, with what the shell asks it for.
    // SAFETY: NSObject has no rules for subclasses, and this has no Drop.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "RattlekitCheckDrag"]
    #[ivars = Retained<NSPasteboard>]
    struct CheckDrag;

    unsafe impl NSObjectProtocol for CheckDrag {}

    impl CheckDrag {
        #[unsafe(method_id(draggingPasteboard))]
        fn board(&self) -> Retained<NSPasteboard> {
            self.ivars().clone()
        }
    }
);

/// For checks: drags a file to a point of a window and lets go, as AppKit would. Whether the app took it.
pub(crate) fn drop_file(pane: &Pane, at: NSPoint, file: &std::path::Path) -> bool {
    if wanted(pane) == Drops::Nothing {
        return false;
    }
    let mtm = pane.window.mtm();
    let board = NSPasteboard::pasteboardWithUniqueName();
    let url = NSURL::fileURLWithPath(&NSString::from_str(&file.display().to_string()));
    board.clearContents();
    board.writeObjects(&NSArray::from_retained_slice(&[ProtocolObject::from_retained(url)]));
    // SAFETY: NSObject's init.
    let drag: Retained<CheckDrag> = unsafe { msg_send![super(CheckDrag::alloc(mtm).set_ivars(board.clone())), init] };
    // SAFETY: `wanted` isn't `Nothing`, so all that gets this only asks it for its pasteboard.
    let info: &Info = unsafe { &*Retained::as_ptr(&drag).cast() };
    // The innermost view there that takes files, as AppKit finds it. The content has the window's origin.
    let mut view = pane.content.hitTest(pane.content.convertPoint_toView(at, None));
    // SAFETY: AppKit's own constant.
    let file_type = unsafe { NSPasteboardTypeFileURL };
    while let Some(now) = view.clone().filter(|v| !v.registeredDraggedTypes().containsObject(file_type)) {
        // SAFETY: reads the view's parent, on the main thread.
        view = unsafe { now.superview() };
    }
    let Some(view) = view else { return false };
    // SAFETY: a view that is registered for drags has these.
    let took = unsafe {
        let entered: NSDragOperation = msg_send![&view, draggingEntered: info];
        let updated: NSDragOperation = msg_send![&view, draggingUpdated: info];
        entered == NSDragOperation::Copy && updated == entered && msg_send![&view, prepareForDragOperation: info] && msg_send![&view, performDragOperation: info]
    };
    // SAFETY: gives up a pasteboard that only this made, and nothing uses again.
    let () = unsafe { msg_send![&board, releaseGlobally] };
    took
}

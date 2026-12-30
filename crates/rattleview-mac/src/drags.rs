//! What the user drags: files and pictures onto a window, and a row by its grip or in its table.

use std::cell::Cell;
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::ptr::NonNull;

use block2::RcBlock;
use objc2::rc::{Retained, Weak};
use objc2::runtime::{AnyObject, Bool, ProtocolObject};
use objc2::{AnyThread, ClassType, DefinedClass, MainThreadMarker, MainThreadOnly, Message, define_class, msg_send};
use objc2_app_kit::{
    NSAccessibility, NSAccessibilityCustomAction, NSColor, NSCursor, NSDragOperation, NSDraggingInfo, NSEvent, NSFilePromiseProvider, NSFilePromiseReceiver, NSImageView,
    NSPasteboard, NSPasteboardItem, NSPasteboardTypeFileURL, NSPasteboardWriting, NSTableView, NSTableViewDropOperation, NSTextField, NSWorkspace,
    NSPasteboardURLReadingContentsConformToTypesKey, NSPasteboardURLReadingFileURLsOnlyKey, NSScrollView, NSTextView, NSView,
};
use objc2_foundation::{NSArray, NSComparisonResult, NSData, NSDictionary, NSError, NSInteger, NSNumber, NSOperationQueue, NSObject, NSObjectProtocol, NSPoint, NSString, NSURL};
use rattleview::{Dialog, Drops, Event, Show};

use crate::pane::Pane;
use crate::views::{Content, Native, Target, symbol_image};
use crate::{dialogs, send, shell};

pub(crate) type Info = ProtocolObject<dyn NSDraggingInfo>;

/// A table's row, on the way to another place in it.
const ROW: &str = "dev.rattleview.row";

/// The kinds of picture that a drag can hold itself, the best first, with what a file of each ends in.
const DATA: [(&str, &str); 6] =
    [("public.png", "png"), ("public.jpeg", "jpg"), ("com.compuserve.gif", "gif"), ("public.heic", "heic"), ("org.webmproject.webp", "webp"), ("public.tiff", "tiff")];

fn names(names: impl IntoIterator<Item = &'static str>) -> Retained<NSArray<NSString>> {
    NSArray::from_retained_slice(&names.into_iter().map(NSString::from_str).collect::<Vec<_>>())
}

/// All that some app may take: files, files that are only promised, and pictures.
pub(crate) fn listen(content: &Content) {
    let mut kinds = names(DATA.map(|(kind, _)| kind)).to_vec();
    kinds.extend(NSFilePromiseReceiver::readableDraggedTypes().to_vec());
    // SAFETY: AppKit's own constant.
    kinds.push(unsafe { NSPasteboardTypeFileURL }.retain());
    content.registerForDraggedTypes(&NSArray::from_retained_slice(&kinds));
}

/// A table takes only its own rows. What else is dragged over it is for the window.
pub(crate) fn listen_for_rows(table: &NSTableView) {
    table.registerForDraggedTypes(&names([ROW]));
    table.setDraggingSourceOperationMask_forLocal(NSDragOperation::Move, true);
    table.setDraggingSourceOperationMask_forLocal(NSDragOperation::None, false);
}

pub(crate) fn row_item(row: usize) -> Retained<ProtocolObject<dyn NSPasteboardWriting>> {
    let item = NSPasteboardItem::new();
    item.setString_forType(&NSString::from_str(&row.to_string()), &NSString::from_str(ROW));
    ProtocolObject::from_retained(item)
}

/// VoiceOver can't drag, and has these in its actions menu.
fn moves(act: impl Fn(bool) -> bool + Clone + 'static) -> Retained<NSArray<NSAccessibilityCustomAction>> {
    let action = |name: &str, down: bool| {
        let act = act.clone();
        let act = RcBlock::new(move || Bool::new(act(down)));
        NSAccessibilityCustomAction::initWithName_handler(NSAccessibilityCustomAction::alloc(), &NSString::from_str(name), Some(&act))
    };
    NSArray::from_retained_slice(&[action("Move Up", false), action("Move Down", true)])
}

/// Gives a cell of a table the actions that move its row.
pub(crate) fn let_move(cell: &NSTextField, id: u32, item: u32) {
    let own = Weak::new(cell);
    cell.setAccessibilityCustomActions(Some(&moves(move |down| {
        let table = shell().and_then(|s| s.native(id, item));
        matches!((own.load(), table), (Some(cell), Some(Native::Table(table, target, _))) if target.step_row(&table, &cell, down))
    })));
}

/// What the app takes on this window now. None while a question waits on it.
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

/// Something dragged that the app takes.
enum Found {
    File(PathBuf),
    /// A picture in a file that isn't there yet, as from Photos.
    Promise(Retained<NSFilePromiseReceiver>),
    /// A picture that is in no file, and its kind.
    Data(Retained<NSPasteboardItem>, &'static str, &'static str),
}

/// All that is dragged and that the app takes. A drag can hold the same picture in many ways, of
/// which the first that there is counts.
fn found(drops: Drops, board: &NSPasteboard) -> Vec<Found> {
    let files = files(drops, board);
    if !files.is_empty() || !matches!(drops, Drops::Picture { .. }) {
        return files.into_iter().map(Found::File).collect();
    }
    let workspace = NSWorkspace::sharedWorkspace();
    // Its successor needs another framework, and does the same.
    #[allow(deprecated)]
    let is_picture = |kind: &NSString| workspace.type_conformsToType(kind, &NSString::from_str("public.image"));
    // SAFETY: no options, so none of a wrong type.
    let promised = unsafe { board.readObjectsForClasses_options(&NSArray::from_slice(&[NSFilePromiseReceiver::class()]), None) };
    let promised = promised.map_or_else(Vec::new, |all| all.iter().filter_map(|one| one.downcast::<NSFilePromiseReceiver>().ok()).collect());
    let promised: Vec<Found> = promised.into_iter().filter(|one| one.fileTypes().iter().any(|kind| is_picture(&kind))).map(Found::Promise).collect();
    if !promised.is_empty() {
        return promised;
    }
    let data = |item: Retained<NSPasteboardItem>| {
        let kinds = item.types();
        let (kind, ending) = DATA.into_iter().find(|(kind, _)| kinds.containsObject(&NSString::from_str(kind)))?;
        Some(Found::Data(item, kind, ending))
    };
    board.pasteboardItems().map_or_else(Vec::new, |items| items.iter().filter_map(data).collect())
}

/// Something comes over a window: whether the app takes any of it.
pub(crate) fn over(pane: &Pane, info: &Info) -> NSDragOperation {
    let takes = !found(wanted(pane), &info.draggingPasteboard()).is_empty();
    show_target(&pane.content, takes);
    if takes { NSDragOperation::Copy } else { NSDragOperation::None }
}

/// The user lets go of it: the app gets each as if chosen in a file panel.
pub(crate) fn dropped(pane: &Pane, info: &Info) -> bool {
    show_target(&pane.content, false);
    let drops = wanted(pane);
    let found = found(drops, &info.draggingPasteboard());
    let any = !found.is_empty();
    let (id, dialog) = match drops {
        Drops::Nothing => return false,
        Drops::Text { id } => (id, Dialog::Open { id }),
        Drops::Picture { id } => (id, Dialog::Picture { id }),
    };
    for one in found {
        match one {
            Found::File(file) => dialogs::finish(dialog.clone(), Some(file.display().to_string())),
            Found::Promise(promise) => receive(id, &promise),
            Found::Data(item, kind, ending) => {
                let kept = item.dataForType(&NSString::from_str(kind)).ok_or_else(|| "The picture didn\u{2019}t come.".to_string());
                let Some(shell) = shell() else { return false };
                send(match kept.and_then(|data| shell.pictures.choose_data(&data, ending)) {
                    Ok(name) => Event::Pictured { id, name },
                    Err(message) => Event::Failed { id, message },
                });
            }
        }
    }
    any
}

/// Has the other app write a picture that it promised, in a folder that goes once the app has its copy.
fn receive(id: u32, promise: &NSFilePromiseReceiver) {
    thread_local! {
        static COUNT: Cell<u32> = const { Cell::new(0) };
        // Not the main one, which would wait here for the other app.
        static QUEUE: Retained<NSOperationQueue> = NSOperationQueue::new();
    }
    COUNT.set(COUNT.get() + 1);
    let folder = std::env::temp_dir().join(format!("rattleview-drop-{}-{}", std::process::id(), COUNT.get()));
    if let Err(e) = std::fs::create_dir_all(&folder) {
        return send(Event::Failed { id, message: e.to_string() });
    }
    let url = NSURL::fileURLWithPath(&NSString::from_str(&folder.display().to_string()));
    let arrived = RcBlock::new(move |file: NonNull<NSURL>, error: *mut NSError| {
        // SAFETY: AppKit gives a file, and an error or null, that are there until this returns.
        let (path, error) = unsafe { (file.as_ref().path().map(|p| p.to_string()), error.as_ref().map(|e| e.localizedDescription().to_string())) };
        let folder = folder.clone();
        let tell = RcBlock::new(move || {
            match &error {
                Some(message) => send(Event::Failed { id, message: message.clone() }),
                None => dialogs::finish(Dialog::Picture { id }, path.clone()),
            }
            let _ = std::fs::remove_dir_all(&folder);
        });
        // SAFETY: the block owns what it uses, which is only strings and a number.
        unsafe { NSOperationQueue::mainQueue().addOperationWithBlock(&tell) };
    });
    // SAFETY: no options, and a block that owns what it uses and may run on any thread.
    QUEUE.with(|queue| unsafe { promise.receivePromisedFilesAtDestination_options_operationQueue_reader(&url, &NSDictionary::new(), queue, &arrived) });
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
    /// them, it's for the window. It's also what the user types with in a field.
    // SAFETY: NSTextView's rules for subclasses are kept, and this has no Drop.
    #[unsafe(super(NSTextView))]
    #[thread_kind = MainThreadOnly]
    #[name = "RattleViewEditor"]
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

    /// One that a window's fields share, as AppKit has it.
    pub(crate) fn for_fields(mtm: MainThreadMarker) -> Retained<NSTextView> {
        // SAFETY: NSTextView's init.
        let editor: Retained<Editor> = unsafe { msg_send![Self::alloc(mtm), init] };
        editor.setFieldEditor(true);
        Retained::into_super(editor)
    }

    /// This editor's window, if what is dragged is for the app and not for the text.
    fn window_for(&self, info: &Info) -> Option<std::rc::Rc<Pane>> {
        // SAFETY: AppKit's own constant.
        let has_files = info.draggingPasteboard().types().is_some_and(|types| types.containsObject(unsafe { NSPasteboardTypeFileURL }));
        let (shell, window) = shell().zip(self.window())?;
        let pane = shell.panes().into_iter().find(|p| p.window == window)?;
        let drops = shell.drops(pane.id);
        // A web page's picture has its address too, which is text.
        (drops != Drops::Nothing && (has_files || !found(drops, &info.draggingPasteboard()).is_empty())).then_some(pane)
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
    #[name = "RattleViewGrip"]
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
        this.setAccessibilityCustomActions(Some(&moves(move |down| step(id, item, down))));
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
    #[name = "RattleViewCheckDrag"]
    #[ivars = (Retained<NSPasteboard>, Option<Retained<NSTableView>>)]
    struct CheckDrag;

    unsafe impl NSObjectProtocol for CheckDrag {}

    impl CheckDrag {
        #[unsafe(method_id(draggingPasteboard))]
        fn board(&self) -> Retained<NSPasteboard> {
            self.ivars().0.clone()
        }

        #[unsafe(method_id(draggingSource))]
        fn source(&self) -> Option<Retained<NSTableView>> {
            self.ivars().1.clone()
        }
    }
);

/// For checks: whether there is something to drag with. In a sandbox, macOS gives out no pasteboard.
pub(crate) fn can_drag() -> bool {
    // SAFETY: AppKit's own method, which can give null.
    let board: Option<Retained<NSPasteboard>> = unsafe { msg_send![NSPasteboard::class(), pasteboardWithUniqueName] };
    if let Some(board) = &board {
        // SAFETY: gives up a pasteboard that only this made, and nothing uses again.
        let () = unsafe { msg_send![board, releaseGlobally] };
    }
    board.is_some()
}

/// For checks: drags this from a table, or from another app, and does `act` with it.
fn dragging<T>(what: Retained<ProtocolObject<dyn NSPasteboardWriting>>, from: Option<&NSTableView>, mtm: MainThreadMarker, act: impl FnOnce(&Info) -> T) -> T {
    let board = NSPasteboard::pasteboardWithUniqueName();
    board.clearContents();
    board.writeObjects(&NSArray::from_retained_slice(&[what]));
    // SAFETY: NSObject's init.
    let drag: Retained<CheckDrag> = unsafe { msg_send![super(CheckDrag::alloc(mtm).set_ivars((board.clone(), from.map(|t| t.retain())))), init] };
    // SAFETY: all of ours that gets this only asks it for its pasteboard and its source.
    let done = act(unsafe { &*Retained::as_ptr(&drag).cast() });
    // SAFETY: gives up a pasteboard that only this made, and nothing uses again.
    let () = unsafe { msg_send![&board, releaseGlobally] };
    done
}

/// For checks: drags a file to a point of a window and lets go, as AppKit would. Whether the app took it.
pub(crate) fn drop_file(pane: &Pane, at: NSPoint, file: &Path) -> bool {
    drop_on(pane, at, ProtocolObject::from_retained(NSURL::fileURLWithPath(&NSString::from_str(&file.display().to_string()))))
}

/// For checks: the same with a picture as a web page gives it, which has its address too.
pub(crate) fn drop_data(pane: &Pane, at: NSPoint, file: &Path) -> bool {
    let (Ok(bytes), Some(ending)) = (std::fs::read(file), file.extension().and_then(|e| e.to_str())) else { return false };
    let Some((kind, _)) = DATA.into_iter().find(|(_, own)| *own == ending) else { return false };
    let item = NSPasteboardItem::new();
    item.setData_forType(&NSData::with_bytes(&bytes), &NSString::from_str(kind));
    for kind in ["public.url", "public.utf8-plain-text"] {
        item.setString_forType(&NSString::from_str("https://example.com/picture"), &NSString::from_str(kind));
    }
    drop_on(pane, at, ProtocolObject::from_retained(item))
}

/// For checks: whether a window takes a picture that another app only promises. AppKit has it
/// written in a real drag alone, so this doesn't let go.
pub(crate) fn takes_promise(pane: &Pane) -> bool {
    let promise = NSFilePromiseProvider::new();
    promise.setFileType(&NSString::from_str("public.jpeg"));
    let takes = dragging(ProtocolObject::from_retained(promise), None, pane.window.mtm(), |info| over(pane, info) == NSDragOperation::Copy);
    show_target(&pane.content, false);
    takes
}

fn drop_on(pane: &Pane, at: NSPoint, what: Retained<ProtocolObject<dyn NSPasteboardWriting>>) -> bool {
    if wanted(pane) == Drops::Nothing {
        return false;
    }
    dragging(what, None, pane.window.mtm(), |info| {
        let kinds = info.draggingPasteboard().types().map_or_else(Vec::new, |kinds| kinds.to_vec());
        // The innermost view there that takes any of it, as AppKit finds it. The content has the window's origin.
        let mut view = pane.content.hitTest(pane.content.convertPoint_toView(at, None));
        while let Some(now) = view.clone().filter(|v| !v.registeredDraggedTypes().iter().any(|kind| kinds.contains(&kind))) {
            // SAFETY: reads the view's parent, on the main thread.
            view = unsafe { now.superview() };
        }
        let Some(view) = view else { return false };
        // SAFETY: a view that is registered for drags has these.
        unsafe {
            let entered: NSDragOperation = msg_send![&view, draggingEntered: info];
            let updated: NSDragOperation = msg_send![&view, draggingUpdated: info];
            entered == NSDragOperation::Copy && updated == entered && msg_send![&view, prepareForDragOperation: info] && msg_send![&view, performDragOperation: info]
        }
    })
}

/// For checks: drags a row to where it is at `to`, with what AppKit asks the table's source.
pub(crate) fn drag_row(table: &NSTableView, target: &Target, row: usize, to: usize) -> bool {
    let above = (if to > row { to + 1 } else { to }) as NSInteger;
    let on = NSTableViewDropOperation::Above;
    // SAFETY: the source's own methods.
    let what: Option<Retained<ProtocolObject<dyn NSPasteboardWriting>>> = unsafe { msg_send![target, tableView: table, pasteboardWriterForRow: row as NSInteger] };
    let Some(what) = what else { return false };
    dragging(what, Some(table), table.mtm(), |info| unsafe {
        let over: NSDragOperation = msg_send![target, tableView: table, validateDrop: info, proposedRow: above, proposedDropOperation: on];
        over == NSDragOperation::Move && msg_send![target, tableView: table, acceptDrop: info, row: above, dropOperation: on]
    })
}

//! One window, and the controls in it.

use std::cell::{Cell, OnceCell, RefCell};
use std::rc::Rc;

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{NSApplication, NSBackingStoreType, NSTextField, NSTextView, NSView, NSWindow, NSWindowDelegate, NSWindowOrderingMode, NSWindowStyleMask};
use objc2_foundation::{NSNotification, NSObject, NSObjectProtocol, NSPoint, NSRect, NSSize, NSString};
use rattleview::{Difference, Event, Show, Size, View, Window, difference, place};

use crate::drags::{Editor, listen, sort};
use crate::store::save_soon;
use crate::{send, shell};
use crate::views::{Content, Native, keep};

/// Free space around everything in the window.
const EDGE: f64 = 20.0;

pub(crate) struct Pane {
    /// None for the app's first window.
    pub(crate) id: Option<u32>,
    pub(crate) window: Retained<NSWindow>,
    pub(crate) content: Retained<Content>,
    /// The size that the app says it first has.
    first: NSSize,
    pub(crate) shown: RefCell<View>,
    /// The control for each node of `shown`. Shared, so that none is
    /// borrowed while AppKit runs, which may call back.
    pub(crate) natives: RefCell<Rc<Vec<Native>>>,
    /// The size that AppKit says each control is.
    sizes: RefCell<Vec<Size>>,
    /// Counts the controls that are made, in all windows.
    made: Rc<Cell<usize>>,
    /// The window's toolbar.
    pub(crate) bar: crate::toolbar::Bar,
}

struct About {
    /// None for the app's first window.
    id: Option<u32>,
    /// What the user types with in the window's fields.
    typing: OnceCell<Retained<NSTextView>>,
}

define_class!(
    // SAFETY: NSObject has no rules for subclasses, and this has no Drop.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "RattleViewWindowDelegate"]
    #[ivars = About]
    struct Delegate;

    unsafe impl NSObjectProtocol for Delegate {}

    unsafe impl NSWindowDelegate for Delegate {
        /// The app decides about its other windows. Without the first there is no app.
        #[unsafe(method(windowShouldClose:))]
        fn should_close(&self, window: &NSWindow) -> bool {
            match self.ivars().id {
                Some(window) => send(Event::Close { window }),
                // It lives on in the menu bar.
                None if shell().is_some_and(|shell| shell.bar.is_home()) => window.orderOut(None),
                None => NSApplication::sharedApplication(self.mtm()).terminate(None),
            }
            false
        }

        /// AppKit's own puts a dropped file's path in the text, also if the app takes the file.
        #[unsafe(method_id(windowWillReturnFieldEditor:toObject:))]
        fn field_editor(&self, _window: &NSWindow, client: Option<&AnyObject>) -> Option<Retained<AnyObject>> {
            let is_field = client.is_some_and(|c| c.downcast_ref::<NSTextField>().is_some());
            is_field.then(|| self.ivars().typing.get_or_init(|| Editor::for_fields(self.mtm())).clone().into())
        }

        #[unsafe(method(windowDidBecomeKey:))]
        fn used(&self, _notification: &NSNotification) {
            if let Some(shell) = shell() {
                shell.used.set(self.ivars().id);
            }
        }

        #[unsafe(method(windowDidMove:))]
        fn moved(&self, notification: &NSNotification) {
            self.note(notification);
        }

        #[unsafe(method(windowDidResize:))]
        fn resized(&self, notification: &NSNotification) {
            self.note(notification);
        }
    }
);

impl Delegate {
    fn note(&self, notification: &NSNotification) {
        if let Some((shell, window)) = shell().zip(notification.object().and_then(|o| o.downcast::<NSWindow>().ok())) {
            shell.frames.note(self.ivars().id, &window);
            save_soon(&shell);
        }
    }
}

impl Pane {
    pub(crate) fn new(id: Option<u32>, about: &Window, made: Rc<Cell<usize>>, mtm: MainThreadMarker) -> Pane {
        let style = NSWindowStyleMask::Titled | NSWindowStyleMask::Closable | NSWindowStyleMask::Miniaturizable | NSWindowStyleMask::Resizable;
        let frame = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(f64::from(about.width), f64::from(about.height)));
        // SAFETY: a plain window; `Retained` owns it, so closing mustn't free it.
        let window = unsafe {
            let window = NSWindow::initWithContentRect_styleMask_backing_defer(NSWindow::alloc(mtm), frame, style, NSBackingStoreType::Buffered, false);
            window.setReleasedWhenClosed(false);
            window
        };
        window.setTitle(&NSString::from_str(&about.title));
        // Tab goes through the controls by where they are.
        window.setAutorecalculatesKeyViewLoop(true);
        let content = Content::new(mtm);
        window.setContentView(Some(&content));
        listen(&content);
        // SAFETY: NSObject's init.
        let delegate: Retained<Delegate> = unsafe { msg_send![super(Delegate::alloc(mtm).set_ivars(About { id, typing: OnceCell::new() })), init] };
        window.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
        keep(&window, &delegate);
        let pane = Pane { id, window, content, first: frame.size, shown: RefCell::new(rattleview::column(vec![])), natives: RefCell::default(), sizes: RefCell::default(), made, bar: crate::toolbar::Bar::new(mtm) };
        pane.clear();
        pane
    }

    /// Takes out all that it shows.
    pub(crate) fn clear(&self) {
        for view in self.natives.borrow().iter().filter_map(Native::outer) {
            view.removeFromSuperview();
        }
        self.shown.replace(rattleview::column(vec![]));
        self.natives.replace(Rc::new(vec![Native::Nothing]));
        self.sizes.replace(vec![Size { width: 0, height: 0 }]);
    }

    /// Gives it the size and the place that it has if the user never gave it others.
    pub(crate) fn center(&self) {
        let least = self.window.contentMinSize();
        self.window.setContentSize(NSSize::new(self.first.width.max(least.width), self.first.height.max(least.height)));
        self.window.center();
    }

    pub(crate) fn set_title(&self, title: &str) {
        if self.window.title().to_string() != title {
            self.window.setTitle(&NSString::from_str(title));
        }
    }

    /// Changes the controls so that they show `new`.
    pub(crate) fn show(&self, new: View) {
        let difference = difference(&self.shown.borrow(), &new);
        match difference {
            Difference::Changes(changes) => {
                let old = self.shown.replace(new);
                let natives = self.natives.borrow().clone();
                let mut moved = false;
                for (at, node) in changes {
                    natives[at].show(&node);
                    if !node.called.is_empty() || node.called != old.nodes()[at].called {
                        natives[at].call(&node.called, &node.show);
                    }
                    if node.tip != old.nodes()[at].tip {
                        natives[at].tip(&node.tip);
                    }
                    if node.menu != old.nodes()[at].menu {
                        natives[at].offer(&node);
                    }
                    let size = natives[at].size(&node.show);
                    moved |= std::mem::replace(&mut self.sizes.borrow_mut()[at], size) != size;
                    // Its divider is elsewhere now.
                    moved |= matches!(node.show, Show::Split { .. });
                }
                if moved {
                    self.lay_out();
                }
            }
            Difference::Rearrange(plan) => self.rearrange(new, plan),
        }
    }

    /// Has a control show what the app says, and not what the user did.
    pub(crate) fn correct(&self, id: u32, item: u32) {
        let Some(native) = self.native(id, item) else { return };
        let node = self.shown.borrow().nodes().iter().find(|n| n.id == id && n.item == item && matches!(n.show, Show::Field { .. } | Show::Editor { .. } | Show::Toggle { .. } | Show::Slider { .. } | Show::Popup { .. } | Show::Tabs { .. } | Show::Table { .. } | Show::DatePicker { .. })).cloned();
        if let Some(node) = node {
            native.correct(&node);
        }
    }

    /// Shows a view of another shape. A control that the plan keeps stays in
    /// the window all the while, so it keeps the focus, the caret and its scroll.
    fn rearrange(&self, new: View, plan: Vec<Option<usize>>) {
        let old = self.natives.borrow().clone();
        let mut kept = vec![false; old.len()];
        let (mut natives, mut sizes) = (Vec::with_capacity(plan.len()), Vec::with_capacity(plan.len()));
        for (node, from) in new.nodes().iter().zip(plan) {
            let from = from.filter(|&at| !std::mem::replace(&mut kept[at], true));
            let native = match from {
                Some(at) => {
                    if self.shown.borrow().nodes()[at] == *node {
                        // Nor has its size changed, which is slow to ask for.
                        natives.push(old[at].clone());
                        sizes.push(self.sizes.borrow()[at]);
                        continue;
                    }
                    old[at].show(node);
                    if !node.called.is_empty() || node.called != self.shown.borrow().nodes()[at].called {
                        old[at].call(&node.called, &node.show);
                    }
                    if node.tip != self.shown.borrow().nodes()[at].tip {
                        old[at].tip(&node.tip);
                    }
                    if node.menu != self.shown.borrow().nodes()[at].menu {
                        old[at].offer(node);
                    }
                    old[at].clone()
                }
                None => {
                    self.made.set(self.made.get() + 1);
                    let native = Native::new(node, self.window.mtm());
                    if !node.called.is_empty() {
                        native.call(&node.called, &node.show);
                    }
                    if !node.tip.is_empty() {
                        native.tip(&node.tip);
                    }
                    native.offer(node);
                    native
                }
            };
            sizes.push(native.size(&node.show));
            natives.push(native);
        }
        let natives = Rc::new(natives);
        self.shown.replace(new);
        self.sizes.replace(sizes);
        self.natives.replace(natives.clone());

        for (native, _) in old.iter().zip(&kept).filter(|(_, kept)| !**kept) {
            if let Some(view) = native.outer() {
                view.removeFromSuperview();
            }
        }
        self.nest(&natives);
        self.lay_out();
    }

    /// Puts each control in the scroll that holds it, or else in the window.
    /// Rows and columns are only places, not views: a control that goes from
    /// one to another isn't touched.
    fn nest(&self, natives: &[Native]) {
        let layout = place(&self.shown.borrow(), &self.sizes.borrow(), Size { width: 0, height: 0 });
        // The control before, in the same parent: new ones go in after it,
        // since VoiceOver reads them in this order.
        let mut before: Vec<(Option<usize>, Retained<NSView>)> = Vec::new();
        let mut orders: Vec<(Retained<NSView>, Vec<Retained<NSView>>)> = Vec::new();
        for (native, at) in natives.iter().zip(&layout.places) {
            let Some(view) = native.outer() else { continue };
            let parent = self.parent(natives, at.inside);
            let last = before.iter_mut().find(|(inside, _)| *inside == at.inside);
            // SAFETY: reads the view's parent, on the main thread.
            let is_there = unsafe { view.superview() }.is_some_and(|now| now == parent);
            if !is_there {
                parent.addSubview_positioned_relativeTo(&view, NSWindowOrderingMode::Above, last.as_ref().map(|(_, view)| &**view));
            }
            match orders.iter_mut().find(|(other, _)| *other == parent) {
                Some((_, order)) => order.push(view.clone()),
                None => orders.push((parent, vec![view.clone()])),
            }
            match last {
                Some(last) => last.1 = view,
                None => before.push((at.inside, view)),
            }
        }
        // Rows that changed places.
        for (parent, order) in orders {
            sort(&parent, &order);
        }
    }

    fn parent(&self, natives: &[Native], inside: Option<usize>) -> Retained<NSView> {
        match inside.and_then(|at| natives.get(at)) {
            Some(Native::Scroll(_, document)) => Retained::into_super(document.clone()),
            _ => Retained::into_super(self.content.clone()),
        }
    }

    /// Gives every control its place, as the kit works it out.
    pub(crate) fn lay_out(&self) {
        let natives = self.natives.borrow().clone();
        let points = |length: f64| (length - 2.0 * EDGE).max(0.0) as u32;
        let find = || {
            let room = self.content.frame().size;
            place(&self.shown.borrow(), &self.sizes.borrow(), Size { width: points(room.width), height: points(room.height) })
        };
        let mut layout = find();

        let least = NSSize::new(f64::from(layout.least.width) + 2.0 * EDGE, f64::from(layout.least.height) + 2.0 * EDGE);
        if self.window.contentMinSize() != least {
            self.window.setContentMinSize(least);
        }
        let now = self.content.frame().size;
        if now.width < least.width || now.height < least.height {
            // This lays out too, from the content's new size.
            self.window.setContentSize(NSSize::new(now.width.max(least.width), now.height.max(least.height)));
            layout = find();
        }

        let frame = |at: &rattleview::Place| {
            let edge = if at.inside.is_some() { 0.0 } else { EDGE };
            NSRect::new(NSPoint::new(f64::from(at.x) + edge, f64::from(at.y) + edge), NSSize::new(f64::from(at.width), f64::from(at.height)))
        };
        for (place, (native, at)) in natives.iter().zip(&layout.places).enumerate() {
            match (native, layout.places.get(place + 1)) {
                // A split's place is all of it, and its first part comes next.
                (Native::Divider(divider), Some(first)) => divider.put(frame(at), frame(first)),
                _ => native.place(frame(at)),
            }
        }
        // What scrolls is as large as the view in it.
        for (at, native) in natives.iter().enumerate() {
            if let (Native::Scroll(_, document), Some(inner)) = (native, layout.places.get(at + 1)) {
                let size = NSSize::new(f64::from(inner.width), f64::from(inner.height));
                if document.frame().size != size {
                    document.setFrameSize(size);
                }
            }
        }
    }

    /// The control for a view, unless there is none.
    pub(crate) fn native(&self, id: u32, item: u32) -> Option<Native> {
        let shown = self.shown.borrow();
        let is_control = |show: &Show| !matches!(show, Show::Column { .. } | Show::Row { .. } | Show::Space);
        let at = shown.nodes().iter().position(|n| n.id == id && n.item == item && is_control(&n.show))?;
        self.natives.borrow().get(at).cloned()
    }
}

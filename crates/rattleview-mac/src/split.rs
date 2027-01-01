//! The divider of a `split`, which the user drags. Where it then is, the app says, as for all else.

use std::cell::Cell;

use block2::RcBlock;
use objc2::rc::{Retained, Weak};
use objc2::runtime::Bool;
use objc2::{AnyThread, DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{NSAccessibility, NSAccessibilityCustomAction, NSAccessibilitySplitterRole, NSBezierPath, NSColor, NSCursor, NSEvent, NSEventModifierFlags, NSEventType, NSView};
use objc2_foundation::{NSArray, NSPoint, NSRect, NSSize, NSString};
use rattleview::Event;

use crate::send;

/// The kit's gap between two views, which the divider has.
const GAP: f64 = 8.0;
/// How far VoiceOver's actions move it.
const STEP: f64 = 20.0;

pub(crate) struct DividerIvars {
    id: u32,
    item: u32,
    /// Whether the first part is above the other, and not beside it.
    down: bool,
    /// How wide the first part is now, or how high.
    first: Cell<f64>,
    /// Where the mouse went down, along the two parts, and what the first part was then.
    held: Cell<Option<(f64, f64)>>,
}

define_class!(
    // SAFETY: NSView's rules for subclasses are kept, and this has no Drop.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "RattleViewDivider"]
    #[ivars = DividerIvars]
    pub(crate) struct Divider;

    impl Divider {
        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, event: &NSEvent) {
            self.ivars().held.set(self.along(event).map(|at| (at, self.ivars().first.get())));
        }

        #[unsafe(method(mouseDragged:))]
        fn mouse_dragged(&self, event: &NSEvent) {
            // From where it was taken: the app may not have moved it as far as the mouse went.
            if let Some(((from, first), now)) = self.ivars().held.get().zip(self.along(event)) {
                self.want(first + now - from);
            }
        }

        #[unsafe(method(mouseUp:))]
        fn mouse_up(&self, _event: &NSEvent) {
            self.ivars().held.set(None);
        }

        /// So that the window doesn't move with it.
        #[unsafe(method(mouseDownCanMoveWindow))]
        fn moves_window(&self) -> bool {
            false
        }

        #[unsafe(method(resetCursorRects))]
        fn reset_cursors(&self) {
            // Their successors need macOS 15, and apps run on 14.
            #[allow(deprecated)]
            let cursor = if self.ivars().down { NSCursor::resizeUpDownCursor() } else { NSCursor::resizeLeftRightCursor() };
            self.addCursorRect_cursor(self.bounds(), &cursor);
        }

        /// A short bar in its middle, to take it by.
        #[unsafe(method(drawRect:))]
        fn draw(&self, _dirty: NSRect) {
            let all = self.bounds().size;
            let bar = if self.ivars().down { NSSize::new(all.width.min(24.0), 3.0) } else { NSSize::new(3.0, all.height.min(24.0)) };
            let place = NSRect::new(NSPoint::new((all.width - bar.width) / 2.0, (all.height - bar.height) / 2.0), bar);
            NSColor::tertiaryLabelColor().setFill();
            NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(place, 1.5, 1.5).fill();
        }
    }
);

impl Divider {
    pub(crate) fn new(id: u32, item: u32, down: bool, mtm: MainThreadMarker) -> Retained<Divider> {
        let this = Self::alloc(mtm).set_ivars(DividerIvars { id, item, down, first: Cell::new(0.0), held: Cell::new(None) });
        // SAFETY: NSView's init.
        let this: Retained<Divider> = unsafe { msg_send![super(this), init] };
        this.setAccessibilityElement(true);
        // SAFETY: AppKit's own constant.
        this.setAccessibilityRole(Some(unsafe { NSAccessibilitySplitterRole }));
        this.setAccessibilityLabel(Some(&NSString::from_str("Divider")));
        // VoiceOver can't drag, and has these in its actions menu.
        let own = Weak::new(&*this);
        let action = |name: &str, by: f64| {
            let own = own.clone();
            let act = RcBlock::new(move || {
                let own = own.load();
                if let Some(own) = &own {
                    own.want(own.ivars().first.get() + by);
                }
                Bool::new(own.is_some())
            });
            NSAccessibilityCustomAction::initWithName_handler(NSAccessibilityCustomAction::alloc(), &NSString::from_str(name), Some(&act))
        };
        let names = if down { ["Move Up", "Move Down"] } else { ["Move Left", "Move Right"] };
        this.setAccessibilityCustomActions(Some(&NSArray::from_retained_slice(&[action(names[0], -STEP), action(names[1], STEP)])));
        this
    }

    /// Where the mouse is along the two parts, from where they begin or from anywhere else that stays put.
    fn along(&self, event: &NSEvent) -> Option<f64> {
        // SAFETY: reads the view's parent, on the main thread.
        let parent = unsafe { self.superview() }?;
        // It counts from the top, as the kit does.
        let at = parent.convertPoint_fromView(event.locationInWindow(), None);
        Some(if self.ivars().down { at.y } else { at.x })
    }

    /// Asks the app for a first part that is this long.
    fn want(&self, first: f64) {
        send(Event::Divide { id: self.ivars().id, item: self.ivars().item, at: first.round().clamp(0.0, 100_000.0) as u32 });
    }

    /// Puts it after the first part, across all of the split.
    pub(crate) fn put(&self, all: NSRect, first: NSRect) {
        let (frame, length) = if self.ivars().down {
            (NSRect::new(NSPoint::new(all.origin.x, first.origin.y + first.size.height), NSSize::new(all.size.width, GAP)), first.size.height)
        } else {
            (NSRect::new(NSPoint::new(first.origin.x + first.size.width, all.origin.y), NSSize::new(GAP, all.size.height)), first.size.width)
        };
        self.ivars().first.set(length);
        if self.frame() != frame {
            self.setFrame(frame);
        }
    }

    /// How wide the first part is on the screen, or how high.
    pub(crate) fn first(&self) -> f64 {
        self.ivars().first.get()
    }

    /// For checks: drags it with the mouse to where the first part is this long. False if it's in no window.
    pub(crate) fn drag_to(&self, first: f64) -> bool {
        // SAFETY: reads the view's parent, on the main thread.
        let Some((parent, window)) = unsafe { self.superview() }.zip(self.window()) else { return false };
        let frame = self.frame();
        let middle = NSPoint::new(frame.origin.x + frame.size.width / 2.0, frame.origin.y + frame.size.height / 2.0);
        let by = first - self.first();
        let end = if self.ivars().down { NSPoint::new(middle.x, middle.y + by) } else { NSPoint::new(middle.x + by, middle.y) };
        let event = |kind: NSEventType, at: NSPoint| {
            NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
                kind, parent.convertPoint_toView(at, None), NSEventModifierFlags::empty(), 0.0, window.windowNumber(), None, 0, 1, 1.0,
            )
        };
        let (Some(down), Some(dragged), Some(up)) = (event(NSEventType::LeftMouseDown, middle), event(NSEventType::LeftMouseDragged, end), event(NSEventType::LeftMouseUp, end)) else { return false };
        self.mouseDown(&down);
        self.mouseDragged(&dragged);
        self.mouseUp(&up);
        true
    }
}

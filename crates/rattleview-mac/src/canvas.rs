//! What an app draws, and the mouse and the keys in it.

use std::cell::{Cell, RefCell};

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{
    NSAccessibility, NSAccessibilityImageRole, NSApplication, NSBezierPath, NSColorSpace, NSCompositingOperation, NSEvent, NSEventModifierFlags, NSEventType, NSFocusRingType,
    NSFontAttributeName, NSForegroundColorAttributeName, NSLineCapStyle, NSLineJoinStyle, NSResponder, NSStringDrawing, NSView,
};
use objc2_foundation::{NSDictionary, NSPoint, NSRect, NSSize, NSString};
use rattleview::{Align, Color, Event, Key, Point, Shape};

use crate::send;
use crate::views::{color_of, font_of, picture_image};

pub(crate) struct CanvasIvars {
    /// 0 if the user can only look at it.
    id: u32,
    item: u32,
    shapes: RefCell<Vec<Shape>>,
    /// Whether the mouse went down in it, and isn't up yet.
    held: Cell<bool>,
}

define_class!(
    // SAFETY: NSView's rules for subclasses are kept, and this has no Drop.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "RattleViewCanvas"]
    #[ivars = CanvasIvars]
    pub(crate) struct Canvas;

    impl Canvas {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }

        #[unsafe(method(drawRect:))]
        fn draw(&self, _dirty: NSRect) {
            // Since macOS 14, views draw outside their place too unless they say so.
            NSBezierPath::clipRect(self.bounds());
            for shape in self.ivars().shapes.borrow().iter() {
                draw(shape);
            }
        }

        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, event: &NSEvent) {
            if self.ivars().id == 0 {
                // As if it weren't there.
                // SAFETY: NSView's own, with the same event.
                return unsafe { msg_send![super(self), mouseDown: event] };
            }
            if let Some(window) = self.window() {
                window.makeFirstResponder(Some(self));
            }
            self.ivars().held.set(true);
            let (id, item, Point { x, y }) = self.at(event);
            send(Event::Press { id, item, x, y });
        }

        #[unsafe(method(mouseDragged:))]
        fn mouse_dragged(&self, event: &NSEvent) {
            if self.ivars().held.get() {
                let (id, item, Point { x, y }) = self.at(event);
                send(Event::Drag { id, item, x, y });
            }
        }

        #[unsafe(method(mouseUp:))]
        fn mouse_up(&self, event: &NSEvent) {
            if self.ivars().held.replace(false) {
                let (id, item, Point { x, y }) = self.at(event);
                send(Event::Release { id, item, x, y });
            }
        }

        /// So that the window doesn't move with it.
        #[unsafe(method(mouseDownCanMoveWindow))]
        fn moves_window(&self) -> bool {
            self.ivars().id == 0
        }

        #[unsafe(method(acceptsFirstResponder))]
        fn takes_keys(&self) -> bool {
            self.ivars().id != 0
        }

        #[unsafe(method(canBecomeKeyView))]
        fn takes_tab(&self) -> bool {
            self.ivars().id != 0
        }

        #[unsafe(method(becomeFirstResponder))]
        fn gets_keys(&self) -> bool {
            // Whoever came with Tab has to see where they are. A click says that itself.
            let by_key = NSApplication::sharedApplication(self.mtm()).currentEvent().is_some_and(|e| e.r#type() == NSEventType::KeyDown);
            self.setFocusRingType(if by_key { NSFocusRingType::Exterior } else { NSFocusRingType::None });
            true
        }

        #[unsafe(method(drawFocusRingMask))]
        fn draw_ring(&self) {
            NSBezierPath::fillRect(self.bounds());
        }

        #[unsafe(method(focusRingMaskBounds))]
        fn ring_bounds(&self) -> NSRect {
            self.bounds()
        }

        #[unsafe(method(keyDown:))]
        fn key_down(&self, event: &NSEvent) {
            const TAB: u16 = 48;
            if event.keyCode() == TAB && let Some(window) = self.window() {
                if event.modifierFlags().contains(NSEventModifierFlags::Shift) {
                    window.selectPreviousKeyView(None);
                } else {
                    window.selectNextKeyView(None);
                }
                return;
            }
            match key_of(event) {
                Some(key) => self.press(key),
                // SAFETY: NSView's own, with the same event.
                None => unsafe { msg_send![super(self), keyDown: event] },
            }
        }
    }
);

fn key_of(event: &NSEvent) -> Option<Key> {
    if event.modifierFlags().intersects(NSEventModifierFlags::Command | NSEventModifierFlags::Control) {
        return None;
    }
    Some(match event.keyCode() {
        126 => Key::Up,
        125 => Key::Down,
        123 => Key::Left,
        124 => Key::Right,
        36 | 76 => Key::Return,
        53 => Key::Escape,
        51 | 117 => Key::Delete,
        _ => {
            let text = event.characters()?.to_string();
            // AppKit has letters of its own for keys such as F1 and Page Up.
            let is_own = |c: char| c.is_control() || ('\u{f700}'..='\u{f8ff}').contains(&c);
            (!text.is_empty() && !text.contains(is_own)).then_some(Key::Text { text })?
        }
    })
}

fn rect(x: i32, y: i32, width: u32, height: u32) -> NSRect {
    NSRect::new(NSPoint::new(f64::from(x), f64::from(y)), NSSize::new(f64::from(width), f64::from(height)))
}

pub(crate) fn draw(shape: &Shape) {
    let along = |points: &[Point]| {
        let line = NSBezierPath::bezierPath();
        for (at, Point { x, y }) in points.iter().enumerate() {
            let point = NSPoint::new(f64::from(*x), f64::from(*y));
            if at == 0 { line.moveToPoint(point) } else { line.lineToPoint(point) }
        }
        line
    };
    match shape {
        Shape::Rectangle { x, y, width, height, round, color } => {
            color_of(*color).set();
            let rect = rect(*x, *y, *width, *height);
            // More than half of a side isn't a corner any more.
            let round = f64::from(*round).min(rect.size.width / 2.0).min(rect.size.height / 2.0);
            NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(rect, round, round).fill();
        }
        Shape::Oval { x, y, width, height, color } => {
            color_of(*color).set();
            NSBezierPath::bezierPathWithOvalInRect(rect(*x, *y, *width, *height)).fill();
        }
        Shape::Path { points, thick, color } => {
            color_of(*color).set();
            let thick = f64::from(*thick);
            if let [Point { x, y }] = points[..] {
                let corner = NSPoint::new(f64::from(x) - thick / 2.0, f64::from(y) - thick / 2.0);
                return NSBezierPath::bezierPathWithOvalInRect(NSRect::new(corner, NSSize::new(thick, thick))).fill();
            }
            // AppKit takes a width of 0 for the thinnest line there is.
            if points.is_empty() || thick == 0.0 {
                return;
            }
            let line = along(points);
            line.setLineWidth(thick);
            line.setLineCapStyle(NSLineCapStyle::Round);
            line.setLineJoinStyle(NSLineJoinStyle::Round);
            line.stroke();
        }
        Shape::Area { points, color } if points.len() > 2 => {
            color_of(*color).set();
            let line = along(points);
            line.closePath();
            line.fill();
        }
        Shape::Area { .. } => {}
        Shape::Words { text, x, y, align, font, color } => {
            let (text, font, color) = (NSString::from_str(text), font_of(*font), color_of(*color));
            // SAFETY: AppKit's own names, each with an object of the class that it's for.
            unsafe {
                let look = NSDictionary::from_slices::<NSString>(&[NSFontAttributeName, NSForegroundColorAttributeName], &[&*font as &AnyObject, &*color as &AnyObject]);
                let width = text.sizeWithAttributes(Some(&look)).width;
                let left = f64::from(*x) - match align {
                    Align::Left => 0.0,
                    Align::Middle => width / 2.0,
                    Align::Right => width,
                };
                text.drawAtPoint_withAttributes(NSPoint::new(left, f64::from(*y)), Some(&look));
            }
        }
        Shape::Image { name, x, y, width, height } => {
            let (Some(image), room) = (picture_image(name), rect(*x, *y, *width, *height)) else { return };
            let own = image.size();
            if own.width <= 0.0 || own.height <= 0.0 {
                return;
            }
            let scale = (room.size.width / own.width).min(room.size.height / own.height);
            let size = NSSize::new(own.width * scale, own.height * scale);
            let corner = NSPoint::new(room.origin.x + (room.size.width - size.width) / 2.0, room.origin.y + (room.size.height - size.height) / 2.0);
            let all = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(0.0, 0.0));
            // SAFETY: no hints. An empty rectangle means all of the picture.
            unsafe { image.drawInRect_fromRect_operation_fraction_respectFlipped_hints(NSRect::new(corner, size), all, NSCompositingOperation::SourceOver, 1.0, true, None) };
        }
    }
}

/// Whether two colors are the same, give or take a little, and both of them in words.
pub(crate) fn same(seen: Option<[f64; 4]>, wanted: Option<[f64; 4]>) -> (bool, String) {
    let is_same = seen.zip(wanted).is_some_and(|(a, b)| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 0.03));
    (is_same, format!("{seen:.2?}, and should be {wanted:.2?}"))
}

impl Canvas {
    pub(crate) fn new(id: u32, item: u32, mtm: MainThreadMarker) -> Retained<Canvas> {
        let this = Self::alloc(mtm).set_ivars(CanvasIvars { id, item, shapes: RefCell::default(), held: Cell::new(false) });
        // SAFETY: NSView's init.
        let this: Retained<Canvas> = unsafe { msg_send![super(this), init] };
        this.setAccessibilityElement(true);
        // SAFETY: AppKit's own constant.
        this.setAccessibilityRole(Some(unsafe { NSAccessibilityImageRole }));
        this
    }

    pub(crate) fn show(&self, words: &str, shapes: &[Shape]) {
        if *self.ivars().shapes.borrow() != shapes {
            self.ivars().shapes.replace(shapes.to_vec());
            self.setNeedsDisplay(true);
        }
        self.setAccessibilityLabel(Some(&NSString::from_str(words)));
    }

    pub(crate) fn shapes(&self) -> Vec<Shape> {
        self.ivars().shapes.borrow().clone()
    }

    fn at(&self, event: &NSEvent) -> (u32, u32, Point) {
        let at = self.convertPoint_fromView(event.locationInWindow(), None);
        (self.ivars().id, self.ivars().item, Point { x: at.x.floor() as i32, y: at.y.floor() as i32 })
    }

    fn press(&self, key: Key) {
        send(Event::Key { id: self.ivars().id, item: self.ivars().item, key });
    }

    /// For checks: does with the mouse's own events what a user does. Whether there is a window for it.
    pub(crate) fn draw_along(&self, points: &[Point]) -> bool {
        let Some((window, (first, last))) = self.window().zip(points.first().zip(points.last())) else { return false };
        let event = |kind: NSEventType, at: &Point| {
            // The middle of the point, so that rounding gives the same one back.
            let at = self.convertPoint_toView(NSPoint::new(f64::from(at.x) + 0.5, f64::from(at.y) + 0.5), None);
            NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
                kind, at, NSEventModifierFlags::empty(), 0.0, window.windowNumber(), None, 0, 1, 1.0,
            )
        };
        // A user can't press on what is behind something else.
        let place = NSPoint::new(f64::from(first.x) + 0.5, f64::from(first.y) + 0.5);
        let is_seen = objc2_foundation::NSPointInRect(place, self.visibleRect());
        let hit = window.contentView().and_then(|all| {
            // SAFETY: the window has its content view, so what that is in is there too.
            let around = unsafe { all.superview() };
            all.hitTest(self.convertPoint_toView(place, around.as_deref()))
        });
        if is_seen && hit.is_none_or(|hit| !std::ptr::addr_eq(&*hit, self)) {
            return false;
        }
        if let Some(down) = event(NSEventType::LeftMouseDown, first) {
            self.mouseDown(&down);
        }
        for drag in points.iter().skip(1).filter_map(|at| event(NSEventType::LeftMouseDragged, at)) {
            self.mouseDragged(&drag);
        }
        if let Some(up) = event(NSEventType::LeftMouseUp, last) {
            self.mouseUp(&up);
        }
        true
    }

    /// For checks: a key's own event, sent as AppKit does. Whether it went to this drawing.
    pub(crate) fn type_key(&self, key: &Key) -> bool {
        let Some(window) = self.window().filter(|window| window.makeFirstResponder(Some(self))) else { return false };
        let (code, text) = match key {
            Key::Up => (126, "\u{f700}"),
            Key::Down => (125, "\u{f701}"),
            Key::Left => (123, "\u{f702}"),
            Key::Right => (124, "\u{f703}"),
            Key::Return => (36, "\r"),
            Key::Escape => (53, "\u{1b}"),
            Key::Delete => (51, "\u{7f}"),
            Key::Text { text } => (0, text.as_str()),
        };
        let text = NSString::from_str(text);
        let event = NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
            NSEventType::KeyDown, NSPoint::new(0.0, 0.0), NSEventModifierFlags::empty(), 0.0, window.windowNumber(), None, &text, &text, false, code,
        );
        let responder: &NSResponder = self;
        event.is_some_and(|event| {
            responder.keyDown(&event);
            true
        })
    }

    /// For checks: whether what it draws has this color at a point, and the colors there and wanted.
    pub(crate) fn paints(&self, x: i32, y: i32, color: Color) -> (bool, String) {
        let seen = self.pixel(x, y);
        // The screen has colors of its own, so the wanted one is painted the same way.
        let size = self.bounds().size;
        let all = Shape::Rectangle { x: 0, y: 0, width: size.width as u32, height: size.height as u32, round: 0, color };
        let shapes = self.ivars().shapes.replace(vec![all]);
        let wanted = self.pixel(x, y);
        self.ivars().shapes.replace(shapes);
        same(seen, wanted)
    }

    /// Red, green, blue, and how much it covers, at a point in it.
    pub(crate) fn pixel(&self, x: i32, y: i32) -> Option<[f64; 4]> {
        let bounds = self.bounds();
        if x < 0 || y < 0 || f64::from(x) >= bounds.size.width || f64::from(y) >= bounds.size.height {
            return None;
        }
        let bitmap = self.bitmapImageRepForCachingDisplayInRect(bounds)?;
        self.cacheDisplayInRect_toBitmapImageRep(bounds, &bitmap);
        let scale = bitmap.pixelsWide() as f64 / bounds.size.width;
        let at = |at: i32| ((f64::from(at) + 0.5) * scale) as isize;
        let color = bitmap.colorAtX_y(at(x), at(y))?.colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())?;
        Some([color.redComponent(), color.greenComponent(), color.blueComponent(), color.alphaComponent()])
    }
}

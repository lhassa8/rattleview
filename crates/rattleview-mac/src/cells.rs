//! A table's cell that shows more than text: a checkbox, a symbol or a picture before it. A cell of text alone is a
//! label, as it was before there were these.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{AllocAnyThread, DefinedClass, MainThreadMarker, MainThreadOnly, Message, define_class, msg_send, sel};
use objc2_app_kit::{
    NSAccessibility, NSBitmapImageRep, NSButton, NSCalibratedRGBColorSpace, NSControl, NSControlStateValueOff, NSControlStateValueOn, NSFont, NSFontWeightRegular, NSGraphicsContext, NSImage, NSImageScaling,
    NSImageSymbolConfiguration, NSImageView, NSLineBreakMode, NSTableCellView, NSTextField, NSUserInterfaceItemIdentification, NSView,
};
use objc2_foundation::{NSInteger, NSObjectProtocol, NSPoint, NSRect, NSSize, NSString};
use rattleview::Mark;

use crate::shell;
use crate::views::{Target, color_of, symbol_image};

/// How high a symbol or a picture is, in a row of 20 points.
const HIGH: f64 = 16.0;
/// A picture is at most this many times as wide.
const WIDEST: f64 = 3.0;
/// What ends the name of such a cell's view, after its column's number.
const NAMED: &str = " mark";

pub(crate) struct MarkedIvars {
    check: Retained<NSButton>,
    image: Retained<NSImageView>,
    label: Retained<NSTextField>,
    /// Where the text begins. None until the first mark shows.
    lead: Cell<Option<f64>>,
}

define_class!(
    // SAFETY: NSTableCellView's rules for subclasses are kept, and this has no Drop.
    #[unsafe(super(NSTableCellView))]
    #[thread_kind = MainThreadOnly]
    #[name = "RattleViewMarked"]
    #[ivars = MarkedIvars]
    pub(crate) struct Marked;

    impl Marked {
        /// The table gives the cell its size, also as the user drags a column wider.
        #[unsafe(method(resizeSubviewsWithOldSize:))]
        fn resized(&self, _old: NSSize) {
            self.place();
        }
    }
);

impl Marked {
    /// `target` gets `mark:` for each click on the checkbox, and has to live as long as the table.
    pub(crate) fn new(column: usize, target: &AnyObject, mtm: MainThreadMarker) -> Retained<Self> {
        let label = NSTextField::labelWithString(&NSString::new(), mtm);
        label.setLineBreakMode(NSLineBreakMode::ByTruncatingTail);
        // SAFETY: the caller's promise about the target.
        let check = unsafe { NSButton::checkboxWithTitle_target_action(&NSString::new(), Some(target), Some(sel!(mark:)), mtm) };
        check.sizeToFit();
        let image = NSImageView::new(mtm);
        // SAFETY: AppKit's own constant.
        let weight = unsafe { NSFontWeightRegular };
        image.setSymbolConfiguration(Some(&NSImageSymbolConfiguration::configurationWithPointSize_weight(NSFont::systemFontSize(), weight)));
        let this = Self::alloc(mtm).set_ivars(MarkedIvars { check: check.clone(), image: image.clone(), label: label.clone(), lead: Cell::new(None) });
        // SAFETY: NSView's init.
        let this: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(100.0, 20.0))] };
        this.setIdentifier(Some(&name(column)));
        this.addSubview(&check);
        this.addSubview(&image);
        this.addSubview(&label);
        // SAFETY: the cell has both for as long as it lives.
        unsafe {
            this.setTextField(Some(&label));
            this.setImageView(Some(&image));
        }
        this
    }

    pub(crate) fn label(&self) -> &NSTextField {
        &self.ivars().label
    }

    /// The checkbox, if the cell shows it.
    pub(crate) fn check(&self) -> Option<&NSButton> {
        Some(&*self.ivars().check).filter(|check| !check.isHidden())
    }

    /// Shows the text and a mark, which isn't `Mark::None`. A checkbox without text beside it is called as its
    /// column is.
    pub(crate) fn show(&self, text: &str, mark: &Mark, title: &str) {
        let (check, image, label) = (&self.ivars().check, &self.ivars().image, &self.ivars().label);
        label.setStringValue(&NSString::from_str(text));
        let lead = match mark {
            Mark::None => 0.0,
            Mark::Check { on } => {
                check.setState(if *on { NSControlStateValueOn } else { NSControlStateValueOff });
                check.setAccessibilityLabel(Some(&NSString::from_str(if text.is_empty() { title } else { text })));
                check.frame().size.width + 2.0
            }
            Mark::Symbol { name, words, color } => {
                self.picture(&format!("s:{name}"), words, || symbol_image(name, "").or_else(|| symbol_image("questionmark.square.dashed", "")));
                image.setImageScaling(NSImageScaling::ScaleProportionallyDown);
                image.setContentTintColor(Some(&color_of(*color)));
                HIGH + 8.0
            }
            Mark::Picture { name, words } => {
                self.picture(&format!("p:{name}"), words, || small(name));
                image.setImageScaling(NSImageScaling::ScaleProportionallyUpOrDown);
                image.setContentTintColor(None);
                let size = image.image().map_or(NSSize::new(HIGH, HIGH), |image| image.size());
                wide(size) + 6.0
            }
        };
        check.setHidden(!matches!(mark, Mark::Check { .. }));
        image.setHidden(!matches!(mark, Mark::Symbol { .. } | Mark::Picture { .. }));
        if self.ivars().lead.replace(Some(lead)) != Some(lead) {
            self.place();
        }
    }

    /// Has the image view show the picture with this name, which is made only if it's another than before.
    fn picture(&self, key: &str, words: &str, make: impl FnOnce() -> Option<Retained<NSImage>>) {
        let (image, key) = (&self.ivars().image, NSString::from_str(key));
        if image.image().is_none() || image.identifier().as_deref() != Some(&*key) {
            image.setImage(make().as_deref());
            image.setIdentifier(Some(&key));
        }
        image.setAccessibilityLabel(Some(&NSString::from_str(words)));
        // VoiceOver passes over one that says nothing: the cell's text says it then.
        image.setAccessibilityElement(!words.is_empty());
    }

    /// Puts the mark at the left, in the middle of the row, and the text in the rest.
    fn place(&self) {
        let (ivars, size) = (self.ivars(), self.bounds().size);
        let lead = ivars.lead.get().unwrap_or(0.0);
        let middle = |height: f64| ((size.height - height) / 2.0).round();
        let check = ivars.check.frame().size;
        ivars.check.setFrameOrigin(NSPoint::new(0.0, middle(check.height)));
        // A label's text begins two points in, and so does what stands for it here.
        ivars.image.setFrame(NSRect::new(NSPoint::new(2.0, middle(HIGH)), NSSize::new((lead - 6.0).max(0.0), HIGH)));
        ivars.label.setFrame(NSRect::new(NSPoint::new(lead, 0.0), NSSize::new((size.width - lead).max(0.0), size.height)));
    }

    /// Whether the real controls show this mark.
    fn agrees(&self, mark: &Mark) -> bool {
        let (check, image) = (&self.ivars().check, &self.ivars().image);
        let pictured = |key: String, words: &str| {
            let named = image.identifier().is_some_and(|name| name.to_string() == key);
            let said = image.accessibilityLabel().map(|label| label.to_string()).unwrap_or_default();
            check.isHidden() && !image.isHidden() && image.image().is_some() && named && said == words
        };
        match mark {
            Mark::None => false,
            Mark::Check { on } => !check.isHidden() && image.isHidden() && (check.state() == NSControlStateValueOn) == *on,
            Mark::Symbol { name, words, color } => pictured(format!("s:{name}"), words) && image.contentTintColor().is_some_and(|tint| tint.isEqual(Some(&*color_of(*color)))),
            Mark::Picture { name, words } => pictured(format!("p:{name}"), words) && image.contentTintColor().is_none(),
        }
    }

    /// What it shows, for when a check fails.
    fn seen(&self) -> String {
        let (check, image) = (&self.ivars().check, &self.ivars().image);
        let on = check.state() == NSControlStateValueOn;
        match (check.isHidden(), image.isHidden()) {
            (false, true) => format!("a checkbox that is {}", if on { "on" } else { "off" }),
            (true, false) => {
                let name = image.identifier().map(|name| name.to_string()).unwrap_or_default();
                let words = image.accessibilityLabel().map(|label| label.to_string()).unwrap_or_default();
                let kind = if name.starts_with("s:") { "the symbol" } else { "the picture" };
                format!("{kind} {:?}, with the words {words:?}", name.get(2..).unwrap_or_default())
            }
            _ => "nothing".to_string(),
        }
    }
}

/// The name of the view of a column's cells that have a mark. A cell of text alone has the column's number.
pub(crate) fn name(column: usize) -> Retained<NSString> {
    NSString::from_str(&format!("{column}{NAMED}"))
}

/// The app's own number of the column that a cell's view is for, wherever the user moved the column.
pub(crate) fn column_of(view: &NSView) -> Option<usize> {
    let name = view.identifier()?.to_string();
    name.strip_suffix(NAMED).unwrap_or(&name).parse().ok()
}

/// The app's own number of the column that a cell's label is in: the label is the cell's view, or is in it.
pub(crate) fn column_around(label: &NSTextField) -> Option<usize> {
    // SAFETY: reads the view's parent, on the main thread.
    column_of(label).or_else(|| unsafe { label.superview() }.and_then(|cell| column_of(&cell)))
}

/// The label that has a cell's text, whichever kind the cell's view is.
pub(crate) fn label_of(view: &NSView) -> Option<Retained<NSTextField>> {
    match view.downcast_ref::<Marked>() {
        Some(marked) => Some(marked.label().retain()),
        None => view.downcast_ref::<NSTextField>().map(|label| label.retain()),
    }
}

/// The text that a cell's view shows, whichever kind it is.
pub(crate) fn text_of(view: &NSView) -> Option<String> {
    label_of(view).map(|label| label.stringValue().to_string())
}

/// Lets the user change the text of a cell's label, or not. `target` then gets `editCell:` when they're done, is asked
/// about Return and Escape, and has to live as long as the table.
pub(crate) fn let_edit(label: &NSTextField, can: bool, target: &Target) {
    if label.isEditable() == can {
        return;
    }
    label.setEditable(can);
    // A label that can only be selected would still take the clicks that are for its row.
    label.setSelectable(can);
    // SAFETY: the caller's promise about the target.
    unsafe {
        label.setTarget(can.then_some(target as &AnyObject));
        label.setAction(can.then_some(sel!(editCell:)));
        label.setDelegate(can.then_some(ProtocolObject::from_ref(target)));
    }
    if let Some(cell) = label.cell() {
        // Tab and a click elsewhere are for the app too, as Return is.
        cell.setSendsActionOnEndEditing(can);
    }
}

/// Whether this is the label of a table's cell whose text the user can change.
pub(crate) fn is_cell(control: &NSControl) -> bool {
    control.action() == Some(sel!(editCell:))
}

/// Whether a cell's view really shows this mark before its text.
pub(crate) fn agrees(view: &NSView, mark: &Mark) -> bool {
    match view.downcast_ref::<Marked>() {
        Some(marked) => marked.agrees(mark),
        None => matches!(mark, Mark::None),
    }
}

/// What a cell's view shows before its text, in words.
pub(crate) fn seen(view: &NSView) -> String {
    view.downcast_ref::<Marked>().map_or_else(|| "nothing".to_string(), Marked::seen)
}

/// How wide a picture of this size is at the height of a mark.
fn wide(size: NSSize) -> f64 {
    if size.width > 0.0 && size.height > 0.0 { (size.width / size.height * HIGH).round().clamp(4.0, WIDEST * HIGH) } else { HIGH }
}

thread_local! {
    /// The pictures that cells showed, as small as they show them. A photo is read and made small once, and
    /// not each time a row scrolls into view.
    static SMALL: RefCell<HashMap<String, Retained<NSImage>>> = RefCell::default();
}

/// So many small pictures are kept. They're all made anew after that, which a table of thousands of photos can bear.
const KEPT: usize = 512;

/// A picture of the app's at the size of a mark, or a gray sign that it isn't there.
fn small(name: &str) -> Option<Retained<NSImage>> {
    if let Some(kept) = SMALL.with_borrow(|small| small.get(name).cloned()) {
        return Some(kept);
    }
    let whole = shell().and_then(|shell| shell.pictures.image(name)).filter(|whole| whole.size().width > 0.0 && whole.size().height > 0.0);
    let Some(whole) = whole else { return symbol_image("photo", "") };
    let size = NSSize::new(wide(whole.size()), HIGH);
    // Twice as many dots as points, for a screen that has them.
    let (across, down) = (size.width as NSInteger * 2, size.height as NSInteger * 2);
    // SAFETY: no planes are given, so the bitmap makes its own. The name is AppKit's own constant.
    let dots = unsafe {
        NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
            NSBitmapImageRep::alloc(), std::ptr::null_mut(), across, down, 8, 4, true, false, NSCalibratedRGBColorSpace, 0, 0,
        )
    };
    // Its size in points comes first: what draws into it then counts in points too.
    let drawn = dots.and_then(|dots| {
        dots.setSize(size);
        NSGraphicsContext::graphicsContextWithBitmapImageRep(&dots).map(|context| (dots, context))
    });
    let Some((dots, context)) = drawn else { return Some(whole) };
    NSGraphicsContext::saveGraphicsState_class();
    NSGraphicsContext::setCurrentContext(Some(&context));
    whole.drawInRect(NSRect::new(NSPoint::new(0.0, 0.0), size));
    NSGraphicsContext::restoreGraphicsState_class();
    let small = NSImage::initWithSize(NSImage::alloc(), size);
    small.addRepresentation(&dots);
    SMALL.with_borrow_mut(|kept| {
        if kept.len() >= KEPT {
            kept.clear();
        }
        kept.insert(name.to_string(), small.clone());
    });
    Some(small)
}

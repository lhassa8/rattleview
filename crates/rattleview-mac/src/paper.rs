//! Pages that an app draws, for a PDF or the printer.

use objc2::rc::Retained;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2::runtime::ProtocolObject;
use objc2_app_kit::{
    NSAffineTransformNSAppKitAdditions, NSAppearance, NSAppearanceCustomization, NSAppearanceNameAqua, NSBezierPath, NSGraphicsContext, NSPDFImageRep, NSPaperOrientation, NSPrintInfo, NSPrintJobSavingURL, NSPrintOperation, NSPrintSaveJob, NSView,
};
use objc2_foundation::{NSAffineTransform, NSCopying, NSData, NSInteger, NSPoint, NSRange, NSRect, NSSize, NSString, NSURL};
use rattleview::{Color, Paper, Shape};

use crate::canvas::Canvas;

/// The longest side that a PDF's page can have, in points: 200 inches.
const LONGEST: u32 = 14_400;

define_class!(
    /// All pages, one below the other. AppKit asks where each is, and has it drawn.
    // SAFETY: NSView's rules for subclasses are kept, and this has no Drop.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "RattleViewSheets"]
    #[ivars = Paper]
    struct Sheets;

    impl Sheets {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }

        #[unsafe(method(drawRect:))]
        fn draw(&self, dirty: NSRect) {
            for (at, shapes) in self.ivars().pages.iter().enumerate() {
                let page = place(self.ivars(), at);
                if page.origin.y >= dirty.origin.y + dirty.size.height || page.origin.y + page.size.height <= dirty.origin.y {
                    continue;
                }
                NSGraphicsContext::saveGraphicsState_class();
                // Nothing shows outside its page, as in a drawing.
                NSBezierPath::clipRect(page);
                let down = NSAffineTransform::transform();
                down.translateXBy_yBy(0.0, page.origin.y);
                down.concat();
                for shape in shapes {
                    crate::canvas::draw(shape);
                }
                NSGraphicsContext::restoreGraphicsState_class();
            }
        }

        #[unsafe(method(knowsPageRange:))]
        fn knows_pages(&self, range: *mut NSRange) -> bool {
            // SAFETY: AppKit gives a range to fill in.
            unsafe { *range = NSRange::new(1, self.ivars().pages.len()) };
            true
        }

        #[unsafe(method(rectForPage:))]
        fn page(&self, page: NSInteger) -> NSRect {
            place(self.ivars(), usize::try_from(page - 1).unwrap_or(0))
        }
    }
);

fn size(paper: &Paper) -> NSSize {
    NSSize::new(f64::from(paper.width.clamp(1, LONGEST)), f64::from(paper.height.clamp(1, LONGEST)))
}

/// Where a page is among all of them.
fn place(paper: &Paper, at: usize) -> NSRect {
    let size = size(paper);
    NSRect::new(NSPoint::new(0.0, at as f64 * size.height), size)
}

/// Paper that can be printed: with no pages, it still has an empty one.
fn whole(paper: &Paper) -> Paper {
    let mut paper = paper.clone();
    if paper.pages.is_empty() {
        paper.pages.push(Vec::new());
    }
    paper
}

/// Paper is white, whatever the screen is: a color such as `Normal` is white on a dark one.
fn light() -> Option<Retained<NSAppearance>> {
    // SAFETY: AppKit's own name.
    NSAppearance::appearanceNamed(unsafe { NSAppearanceNameAqua })
}

fn sheets(paper: &Paper, mtm: MainThreadMarker) -> Retained<Sheets> {
    let paper = whole(paper);
    let all = NSSize::new(size(&paper).width, size(&paper).height * paper.pages.len() as f64);
    let this = Sheets::alloc(mtm).set_ivars(paper);
    // SAFETY: NSView's init.
    let this: Retained<Sheets> = unsafe { msg_send![super(this), init] };
    this.setFrameSize(all);
    this.setAppearance(light().as_deref());
    this
}

/// What the printer is told: pages of the paper's size, with nothing around them that the app didn't draw.
fn info(paper: &Paper) -> Retained<NSPrintInfo> {
    let info = NSPrintInfo::sharedPrintInfo().copy();
    let size = size(paper);
    info.setOrientation(if size.width > size.height { NSPaperOrientation::Landscape } else { NSPaperOrientation::Portrait });
    info.setPaperSize(size);
    info.setLeftMargin(0.0);
    info.setRightMargin(0.0);
    info.setTopMargin(0.0);
    info.setBottomMargin(0.0);
    info.setHorizontallyCentered(false);
    info.setVerticallyCentered(false);
    info
}

/// The operation that prints these pages, with AppKit's dialog.
pub(crate) fn printing(paper: &Paper, mtm: MainThreadMarker) -> Retained<NSPrintOperation> {
    NSPrintOperation::printOperationWithView_printInfo(&sheets(paper, mtm), &info(paper))
}

/// The pages as a PDF.
pub(crate) fn pdf(paper: &Paper, mtm: MainThreadMarker) -> Result<Retained<NSData>, String> {
    // AppKit writes a PDF of several pages only to a file.
    let file = std::env::temp_dir().join(format!("rattleview-{}-{}.pdf", std::process::id(), paper.pages.len()));
    let info = info(paper);
    // SAFETY: AppKit's own names.
    unsafe {
        info.setJobDisposition(NSPrintSaveJob);
        info.dictionary().setObject_forKey(&*NSURL::fileURLWithPath(&NSString::from_str(&file.display().to_string())), ProtocolObject::from_ref(NSPrintJobSavingURL));
    }
    let operation = NSPrintOperation::printOperationWithView_printInfo(&sheets(paper, mtm), &info);
    operation.setShowsPrintPanel(false);
    operation.setShowsProgressPanel(false);
    let done = operation.runOperation();
    let data = NSData::dataWithContentsOfFile(&NSString::from_str(&file.display().to_string()));
    let _ = std::fs::remove_file(&file);
    data.filter(|_| done).ok_or_else(|| "The pages can\u{2019}t be made into a PDF.".to_string())
}

/// How many pages a PDF has, and how large they are.
pub(crate) fn pages_of(data: &NSData) -> Option<(usize, NSSize)> {
    let pdf = NSPDFImageRep::imageRepWithData(data)?;
    Some((usize::try_from(pdf.pageCount()).ok()?, pdf.bounds().size))
}

/// For checks: whether a page, counted from 0, has this color at a point, and the colors there and wanted.
pub(crate) fn paints(paper: &Paper, page: usize, x: i32, y: i32, color: Color, mtm: MainThreadMarker) -> (bool, String) {
    let paper = whole(paper);
    let Some(shapes) = paper.pages.get(page) else { return (false, format!("there are {} pages", paper.pages.len())) };
    let canvas = Canvas::new(0, 0, mtm);
    canvas.setFrameSize(size(&paper));
    canvas.setAppearance(light().as_deref());
    // Both on paper: a color that lets some through looks another way on white.
    let all = |color: Color| Shape::Rectangle { x: 0, y: 0, width: paper.width, height: paper.height, round: 0, color };
    let mut drawn = vec![all(Color::Paper)];
    drawn.extend(shapes.iter().cloned());
    canvas.show("", &drawn);
    let seen = canvas.pixel(x, y);
    canvas.show("", &[all(Color::Paper), all(color)]);
    crate::canvas::same(seen, canvas.pixel(x, y))
}

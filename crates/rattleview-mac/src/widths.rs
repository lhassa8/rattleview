//! Tests alone: what the kit says of how wide text is (`lines.rt`), held against what AppKit draws. The kit's tables
//! were measured on one version of macOS, and this says so when another one's fonts differ.

use objc2::runtime::AnyObject;
use objc2_app_kit::{NSFontAttributeName, NSStringDrawing};
use objc2_foundation::{NSDictionary, NSSize, NSString};
use rattleview::lines::fine_width;
use rattleview::{Font, line_height, measure, wrap};

use crate::views::font_of;

const FONTS: [Font; 6] = [Font::Body, Font::Large, Font::Title, Font::Heading, Font::Small, Font::Code];

/// As `words` is drawn.
fn drawn(text: &str, font: Font) -> NSSize {
    let font = font_of(font);
    // SAFETY: AppKit's own name, with an object of the class that it's for.
    unsafe {
        let look = NSDictionary::from_slices::<NSString>(&[NSFontAttributeName], &[&*font as &AnyObject]);
        NSString::from_str(text).sizeWithAttributes(Some(&look))
    }
}

/// The characters that the kit has tables for, as `place_of` in lines.rt and `scripts/widths.swift` have them.
fn known() -> Vec<char> {
    let ranges = [0x20..=0x7E, 0xA0..=0x24F, 0x384..=0x3CE, 0x400..=0x45F, 0x1E00..=0x1EFF, 0x2010..=0x2044];
    let single = [0x20AC, 0x2122, 0x2190, 0x2191, 0x2192, 0x2193, 0x2212, 0x2713];
    ranges.into_iter().flatten().chain(single).filter_map(char::from_u32).collect()
}

#[test]
fn the_tables_are_this_macs_fonts() {
    let mut wrong = Vec::new();
    for font in FONTS {
        for c in known() {
            let (said, is) = (fine_width(&c.to_string(), font), (drawn(&c.to_string(), font).width * 1024.0).ceil() as u32);
            if said != is {
                wrong.push(format!("{c:?} in {font:?}: the table has {said}, and it is {is}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{} widths differ, so this macOS has other fonts than the tables were made with. Make them anew with scripts/widths.swift.\n{}", wrong.len(), wrong[..wrong.len().min(10)].join("\n"));
}

#[test]
fn no_text_is_drawn_wider_than_it_is_measured() {
    let latin = [
        "The quick brown fox jumps over the lazy dog.",
        "AVAST! To Wave, Yo. Type WAVY Tea: 1,234.50",
        "Henry David Thoreau, Walden; or, Life in the Woods (1854)",
        "fi fl ffi office difficult waffle",
        "Ünïcödé ñandú Łódź Ærø straße",
        "Привет, мир! Ελληνικά",
        "1234567890 $1,000.00 (50%) #42 €9 − 3 → ✓",
        "\"Quotes\" ‘single’ “double” — dash – en … ellipsis",
        "T.V. W.A. P. F, r. y, 'Tis LT AT VA",
        "Invoice 2027-0042: consulting, 12.5 hours at $140.00",
        "Tiếng Việt: tôi đọc sách mỗi ngày, và viết nhật ký.",
    ];
    let other = ["日本語のテキスト、漢字かな。", "中文文本，标点符号。", "한국어 텍스트", "🎉 party 👨‍👩‍👧 family 🇺🇸 ☀️ ✅", "e\u{301}cole nai\u{308}ve", "עברית", "العربية", "ไทย"];
    for font in FONTS {
        for text in latin {
            let (is, said) = (drawn(text, font).width, f64::from(fine_width(text, font)) / 1024.0);
            assert!(is <= said + 0.01, "{text:?} is {is} wide in {font:?}, and measured {said}");
            // Letters that AppKit moves together make a text narrower than the sum, by a little.
            assert!(said <= is * 1.1 + 1.0, "{text:?} is only {is} wide in {font:?}, and measured {said}");
            assert!(f64::from(measure(text, font)) >= is);
        }
        // Writing without a table is guessed on the safe side. A few rare signs are wider than the guess, such as ⅷ
        // and ‱, by a tenth or so.
        for text in other {
            let (is, said) = (drawn(text, font).width, f64::from(fine_width(text, font)) / 1024.0);
            assert!(is <= said + 0.01, "{text:?} is {is} wide in {font:?}, and measured {said}");
        }
        // Lines that are measured to fit do fit when they're drawn.
        let long = latin.join(" ");
        for width in [60, 120, 250, 468] {
            for line in wrap(&long, font, width) {
                let is = drawn(&line, font).width;
                assert!(is <= f64::from(width) + 0.01 || line.chars().count() == 1, "{line:?} is {is} wide in {font:?}, in a line of {width}");
            }
        }
    }
}

#[test]
fn a_line_is_as_high_as_said() {
    for font in FONTS {
        assert_eq!(f64::from(line_height(font)), drawn("Xg", font).height.ceil(), "{font:?}");
    }
}

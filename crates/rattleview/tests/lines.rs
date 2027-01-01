//! Lines that `wrap` breaks a text into: none is wider than asked, and no word is lost or changed.

use rattleview::lines::fine_width;
use rattleview::{Font, line_height, measure, wrap};

const FONTS: [Font; 6] = [Font::Body, Font::Large, Font::Title, Font::Heading, Font::Small, Font::Code];

struct Random(u64);

impl Random {
    fn below(&mut self, limit: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 16) as usize % limit
    }

    fn text(&mut self) -> String {
        const PARTS: [&str; 24] = [
            "a", "to", "the", "Walden", "invoice", "1,234.50", "Ünïcödé", "Привет", "日本語", "🎉", "e\u{301}", "-", "…", "supercalifragilisticexpialidocious", " ", " ", " ", "  ", "\n", "\n\n", "\t", "\r\n",
            "W", "i",
        ];
        (0..self.below(40)).map(|_| PARTS[self.below(PARTS.len())]).collect()
    }
}

fn lines(text: &str, width: u32) -> Vec<String> {
    wrap(text, Font::Body, width)
}

#[test]
fn breaks_at_spaces_and_at_new_lines() {
    assert_eq!(lines("", 100), Vec::<String>::new());
    assert_eq!(lines("Tea", 100), ["Tea"]);
    // "one two" is 49 points wide, and "one two three" is more than 60.
    assert_eq!(measure("one two", Font::Body), 49);
    assert_eq!(lines("one two three", 60), ["one two", "three"]);
    assert_eq!(lines("one two three", 49), ["one two", "three"]);
    assert_eq!(lines("one two three", 48), ["one", "two", "three"]);
    assert_eq!(lines("one two three", 400), ["one two three"]);
    // The text's own lines stay, also empty ones, and a new line at the very end starts none.
    assert_eq!(lines("one\ntwo", 400), ["one", "two"]);
    assert_eq!(lines("one\n\ntwo\n", 400), ["one", "", "two"]);
    assert_eq!(lines("\n", 400), [""]);
    assert_eq!(lines("one\r\ntwo", 400), ["one", "two"]);
    // Spaces count once, and none begins or ends a line.
    assert_eq!(lines("  one   two  ", 400), ["one two"]);
    assert_eq!(lines("one\ttwo", 400), ["one two"]);
    assert_eq!(lines("   ", 400), [""]);
}

#[test]
fn a_word_wider_than_a_line_goes_on_in_the_next() {
    assert_eq!(lines("WWWWWWWW", 40), ["WWW", "WWW", "WW"]);
    assert_eq!(lines("a WWWWWWWW b", 40), ["a", "WWW", "WWW", "WW b"]);
    // No room at all: a character to a line, and never a loop without an end.
    assert_eq!(lines("abc d", 0), ["a", "b", "c", "d"]);
    assert_eq!(lines("🎉🎉", 5), ["🎉", "🎉"]);
}

#[test]
fn no_line_is_too_wide_and_no_word_is_lost() {
    let mut random = Random(7);
    for _ in 0..3000 {
        let (text, font, width) = (random.text(), FONTS[random.below(6)], random.below(300) as u32);
        let lines = wrap(&text, font, width);
        for line in &lines {
            let one = line.chars().count() == 1;
            assert!(one || fine_width(line, font) <= width * 1024, "{line:?} is wider than {width} in {font:?}, from {text:?}");
            assert!(measure(line, font) <= width || one);
            assert!(!line.starts_with(' ') && !line.ends_with(' ') && !line.contains('\n') && !line.contains("  "), "{line:?} from {text:?}");
        }
        // The same letters in the same order, whatever became of the spaces.
        let letters = |text: &str| text.chars().filter(|c| !c.is_whitespace()).collect::<String>();
        assert_eq!(letters(&lines.concat()), letters(&text), "from {text:?} at {width}");
        // Wide enough for all of it: the text's own lines, and no others.
        let whole = wrap(&text, font, 1_000_000);
        let own: Vec<String> = text.lines().map(|line| line.split_whitespace().collect::<Vec<_>>().join(" ")).collect();
        assert_eq!(whole, own, "from {text:?}");
    }
}

#[test]
fn measures_what_the_tables_say() {
    assert_eq!(measure("", Font::Body), 0);
    // Every letter of this font is as wide as the next.
    assert_eq!(measure("iiii", Font::Code), measure("WWWW", Font::Code));
    assert!(measure("iiii", Font::Body) < measure("WWWW", Font::Body));
    // A mark on a letter takes no room of its own, and writing without a table is as wide as it's high, or so.
    assert_eq!(measure("e\u{301}", Font::Body), measure("e", Font::Body));
    assert_eq!(measure("日本語", Font::Body), 39);
    assert_eq!(measure("日本語", Font::Title), 66);
    assert!(FONTS.iter().all(|font| line_height(*font) > 10));
    // Far more text than fits in the count.
    let long = "W".repeat(400_000);
    assert_eq!(fine_width(&long, Font::Large), u32::MAX);
    assert_eq!(wrap(&long, Font::Large, u32::MAX).len(), 1);
}

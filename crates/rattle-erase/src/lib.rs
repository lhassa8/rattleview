//! Turns Rattle source (`.rt`) into Rust that rustc compiles for this Mac.
//!
//! Rattle's own backend only makes x86-64 Linux code. Most of its syntax is
//! Rust's, and contracts and ghost code never run, so this blanks them out.
//!
//! **Nothing is proved here.** This is a trusted translation, and a build
//! through it carries no Rattle verdict (see DESIGN.md, "What is trusted").
//!
//! Blanking keeps every line and column, so rustc's errors point at the right
//! place in the `.rt` file. What isn't recognized is left for rustc to
//! refuse: the eraser never guesses at a construct it doesn't know.

use std::fmt;
use std::path::{Path, PathBuf};

pub mod build;
mod lex;

pub use build::build;
use lex::{Kind, Token, lex};

/// Why a file couldn't be erased, with its 1-based line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    pub line: usize,
    pub message: String,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

impl std::error::Error for Error {}

/// Attributes that only speak to the prover, or pick a dialect.
const MARKS: &[&str] = &["total", "never_panics", "partial", "unconfined", "linear", "dialect", "targets"];

/// Traits that only exist in proofs.
const GHOST_TRAITS: &[&str] = &["Model", "Owns"];

/// Clauses whose names are ordinary identifiers elsewhere.
const SOFT_CLAUSES: &[&str] = &["total_if", "panics_only_if", "canceled", "always", "spec"];

/// After one of these, a soft clause's name is an ordinary identifier.
const NOT_BEFORE_CLAUSE: &[&str] = &[
    ".", ":", "=", "(", "[", "&", "!", "+", "-", "*", "/", "<", "if", "while", "match", "in", "return", "fn", "let", "mod", "struct",
    "enum", "trait", "impl", "for", "use", "else", "mut", "ref", "const", "static", "type",
];

struct Eraser<'a> {
    text: &'a str,
    tokens: Vec<Token>,
    /// The byte ranges to blank.
    cuts: Vec<(usize, usize)>,
}

/// Erases one `.rt` file: same lines, same columns, no contracts.
pub fn erase(text: &str) -> Result<String, Error> {
    let tokens = lex(text)?;
    let mut eraser = Eraser { text, tokens, cuts: Vec::new() };
    eraser.run()?;
    Ok(blank(text, eraser.cuts))
}

impl Eraser<'_> {
    fn word(&self, at: usize) -> &str {
        self.tokens.get(at).map_or("", |t| &self.text[t.start..t.end])
    }

    fn is_ident(&self, at: usize) -> bool {
        self.tokens.get(at).is_some_and(|t| t.kind == Kind::Ident)
    }

    fn error<T>(&self, at: usize, message: impl Into<String>) -> Result<T, Error> {
        let start = self.tokens.get(at).map_or(self.text.len(), |t| t.start);
        Err(Error { line: line_of(self.text, start), message: message.into() })
    }

    /// Blanks tokens `from..to`.
    fn cut(&mut self, from: usize, to: usize) {
        if from < to {
            self.cuts.push((self.tokens[from].start, self.tokens[to - 1].end));
        }
    }

    fn run(&mut self) -> Result<(), Error> {
        let mut at = 0;
        while at < self.tokens.len() {
            at = self.step(at)?;
        }
        Ok(())
    }

    /// Handles the token at `at`, and returns the next to look at.
    fn step(&mut self, at: usize) -> Result<usize, Error> {
        let word = self.word(at).to_string();
        let before = if at == 0 { String::new() } else { self.word(at - 1).to_string() };
        if self.tokens[at].kind == Kind::Antt {
            return self.error(at, "AnTT text outside a clause");
        }
        if word == "#" {
            return self.attribute(at);
        }
        if !self.is_ident(at) {
            return Ok(at + 1);
        }
        match word.as_str() {
            "ghost" => self.ghost(at),
            "requires" | "ensures" => {
                let Some(end) = self.clause_end(at) else { return self.error(at, format!("expected `{{` after `{word}`")) };
                self.cut(at, end);
                Ok(end)
            }
            "prove" if self.word(at + 1) == "!" => {
                if !self.is_antt(at + 2) {
                    return self.error(at, "expected `{` after `prove!`");
                }
                let end = if self.word(at + 3) == ";" { at + 4 } else { at + 3 };
                self.cut(at, end);
                Ok(end)
            }
            "impl" => Ok(self.ghost_impl(at).unwrap_or(at + 1)),
            "use" => {
                self.ghost_use(at);
                Ok(at + 1)
            }
            // In Rust, `T: Drop` asks for a written destructor. In Rattle it
            // only says that a value may be dropped, which Rust always allows.
            "Drop" if self.word(at + 1) != "for" => {
                match (before.as_str(), self.word(at + 1)) {
                    ("+", _) => self.cut(at - 1, at + 1),
                    (":", "+") => self.cut(at, at + 2),
                    (":", _) if at < 2 || self.word(at - 2) != ":" => self.cut(at, at + 1),
                    _ => {}
                }
                Ok(at + 1)
            }
            w if SOFT_CLAUSES.contains(&w) && !NOT_BEFORE_CLAUSE.contains(&before.as_str()) => match self.clause_end(at) {
                Some(end) => {
                    self.cut(at, end);
                    Ok(end)
                }
                None => Ok(at + 1),
            },
            _ => Ok(at + 1),
        }
    }

    fn is_antt(&self, at: usize) -> bool {
        self.tokens.get(at).is_some_and(|t| t.kind == Kind::Antt)
    }

    /// Past `requires* { .. }`, `ensures io { .. }` or `ensures name { .. }`.
    fn clause_end(&self, at: usize) -> Option<usize> {
        let mut next = at + 1;
        while self.word(next) == "*" || (self.is_ident(next) && next < at + 3) {
            next += 1;
        }
        self.is_antt(next).then_some(next + 1)
    }

    /// `ghost { .. };`, `ghost name: { .. } = { .. };`, a ghost field or a
    /// ghost parameter.
    fn ghost(&mut self, at: usize) -> Result<usize, Error> {
        let mut end = at + 1;
        if self.is_antt(end) {
            end += 1;
        } else {
            if !self.is_ident(end) {
                return self.error(at, "expected a name or `{` after `ghost`");
            }
            end += 1;
            let mut seen = false;
            while matches!(self.word(end), ":" | "=") {
                if !self.is_antt(end + 1) {
                    return self.error(end, "expected AnTT text in `{ }`");
                }
                seen = true;
                end += 2;
            }
            if !seen && self.word(end) != ";" {
                return self.error(at, "a `ghost` item needs a type or a value");
            }
        }
        if matches!(self.word(end), "," | ";") {
            end += 1;
        }
        self.cut(at, end);
        // Its doc comment goes too: rustc refuses one that has nothing below it.
        let start = self.tokens[at].start;
        let mut above = self.text[..start].rfind('\n').map_or(0, |i| i + 1);
        while above > 0 {
            let line = self.text[..above - 1].rfind('\n').map_or(0, |i| i + 1);
            if !self.text[line..above].trim_start().starts_with("///") {
                break;
            }
            self.cuts.push((line, above));
            above = line;
        }
        Ok(end)
    }

    /// Blanks a prover's mark, and takes `Drop` out of a `derive`.
    fn attribute(&mut self, at: usize) -> Result<usize, Error> {
        let open = if self.word(at + 1) == "!" { at + 2 } else { at + 1 };
        if self.word(open) != "[" {
            return Ok(at + 1);
        }
        let Some(close) = self.matching(open) else { return self.error(open, "unclosed `[`") };
        let name = self.word(open + 1).to_string();
        if MARKS.contains(&name.as_str()) {
            self.cut(at, close + 1);
        } else if name == "derive" {
            let names: Vec<usize> = (open + 3..close.saturating_sub(1)).filter(|&i| self.is_ident(i)).collect();
            match names.iter().position(|&i| self.word(i) == "Drop") {
                Some(_) if names.len() == 1 => self.cut(at, close + 1),
                Some(i) if self.word(names[i] + 1) == "," => self.cut(names[i], names[i] + 2),
                Some(i) => self.cut(names[i] - 1, names[i] + 1),
                None => {}
            }
        }
        Ok(close + 1)
    }

    /// `impl<..> Model for T { ghost .. }` is all ghost: past it, once blanked.
    fn ghost_impl(&mut self, at: usize) -> Option<usize> {
        let mut open = at + 1;
        while !matches!(self.word(open), "{" | ";" | "") {
            open += 1;
        }
        let names_ghost = (at + 1..open).any(|i| GHOST_TRAITS.contains(&self.word(i)) && self.word(i + 1) == "for");
        if self.word(open) != "{" || !names_ghost {
            return None;
        }
        let close = self.matching(open)?;
        let start = if at > 0 && self.word(at - 1) == "unsafe" { at - 1 } else { at };
        self.cut(start, close + 1);
        Some(close + 1)
    }

    /// Takes the ghost traits out of a `use`, or all of it if nothing is left.
    fn ghost_use(&mut self, at: usize) {
        let mut end = at + 1;
        while !matches!(self.word(end), ";" | "") {
            end += 1;
        }
        let ghosts: Vec<usize> = (at + 1..end).filter(|&i| GHOST_TRAITS.contains(&self.word(i))).collect();
        for &i in &ghosts {
            match (self.word(i - 1), self.word(i + 1)) {
                (":", ";") => {
                    let start = if at > 0 && self.word(at - 1) == "pub" { at - 1 } else { at };
                    self.cut(start, end + 1);
                }
                (_, ",") => self.cut(i, i + 2),
                (",", _) => self.cut(i - 1, i + 1),
                _ => self.cut(i, i + 1),
            }
        }
    }

    /// The token that closes the bracket at `open`.
    fn matching(&self, open: usize) -> Option<usize> {
        let mut depth = 0usize;
        for at in open..self.tokens.len() {
            if self.tokens[at].kind != Kind::Punct {
                continue;
            }
            match self.word(at) {
                "(" | "[" | "{" => depth += 1,
                ")" | "]" | "}" => {
                    depth = depth.checked_sub(1)?;
                    if depth == 0 {
                        return Some(at);
                    }
                }
                _ => {}
            }
        }
        None
    }
}

/// The first line of a file of Rattle or Rust that has the word `extern`, which brings in foreign code. A line that is
/// only a `//` comment doesn't count. This doesn't read the file as the compiler does, which a mistake here could be
/// used against: it would sooner take a word in a text for the real thing. So a comment that could end one of the
/// other kind, or a text, with a `*/` or a `"`, counts too. scripts/prove/apps.sh and mac.py have the same rule.
pub fn foreign(text: &str) -> Option<usize> {
    let is_word = |c: char| c == '_' || c.is_alphanumeric();
    let has_it = |line: &str| line.match_indices("extern").any(|(at, word)| !line[..at].ends_with(is_word) && !line[at + word.len()..].starts_with(is_word));
    let is_only_comment = |line: &str| line.trim_start().starts_with("//") && !line.contains("*/") && !line.contains('"');
    text.lines().position(|line| has_it(line) && !is_only_comment(line)).map(|at| at + 1)
}

/// Replaces each character in `cuts` by a space, keeping line breaks.
fn blank(text: &str, mut cuts: Vec<(usize, usize)>) -> String {
    cuts.sort_unstable();
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    for (start, end) in cuts {
        let start = start.max(at);
        if start >= end {
            continue;
        }
        out.push_str(&text[at..start]);
        out.extend(text[start..end].chars().map(|c| if matches!(c, '\n' | '\r') { c } else { ' ' }));
        at = end;
    }
    out.push_str(&text[at..]);
    out
}

pub(crate) fn line_of(text: &str, at: usize) -> usize {
    text.as_bytes()[..at.min(text.len())].iter().filter(|&&b| b == b'\n').count() + 1
}

/// The file that `mod name;` in `file` names: `name.rt` or `name.rs`.
pub(crate) fn module_file(file: &Path, name: &str) -> Option<PathBuf> {
    let dir = file.parent()?;
    let stem = file.file_stem()?.to_str()?;
    let dir = if matches!(stem, "lib" | "main" | "mod") { dir.to_path_buf() } else { dir.join(stem) };
    [format!("{name}.rt"), format!("{name}.rs"), format!("{name}/mod.rs")].iter().map(|f| dir.join(f)).find(|p| p.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lex::skip_antt;

    /// Erased text with its runs of blanks joined.
    fn squeezed(text: &str) -> String {
        erase(text).unwrap().split_whitespace().collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn clauses() {
        assert_eq!(squeezed("fn f(n: u8) -> u8 requires { n < 9 } ensures big { result ≡ n + 1 } { n + 1 }"), "fn f(n: u8) -> u8 { n + 1 }");
        assert_eq!(squeezed("fn f() requires* { a } ensures io { b } always io { c } total_if { d } {}"), "fn f() {}");
        assert_eq!(squeezed("fn f(v: u8) -> u8 ghost limit: { ℕ } requires { v < limit } { v }"), "fn f(v: u8) -> u8 { v }");
        assert_eq!(squeezed("let g = |n: u8| -> u8 ensures { ⊤ } { n };"), "let g = |n: u8| -> u8 { n };");
        assert_eq!(squeezed("|| panics_only_if { ⊤ } { f(1) }"), "|| { f(1) }");
    }

    #[test]
    fn names_that_look_like_clauses() {
        for same in ["pub fn always(value: u8) {}", "if always { a() }", "let spec = 1;", "self.total_if", "always(1)"] {
            assert_eq!(squeezed(same), same);
        }
    }

    #[test]
    fn ghosts() {
        assert_eq!(squeezed("struct E { n: u8, ghost even: { n % 2 ≡ 0 }, }"), "struct E { n: u8, }");
        assert_eq!(squeezed("struct E {\n/// N.\nn: u8,\n/// Even,\n  /// always.\nghost even: { n % 2 ≡ 0 },\n}"), "struct E { /// N. n: u8, }");
        assert_eq!(squeezed("ghost { from std.List use map }; fn f() {}"), "fn f() {}");
        assert_eq!(squeezed("impl<T> Model for S<T> { ghost Value = { List T }; } fn f() {}"), "fn f() {}");
        assert_eq!(squeezed("impl Score for Card { ghost value = { λ it. it.rank }; fn s() {} }"), "impl Score for Card { fn s() {} }");
        assert_eq!(squeezed("{ prove! { a < 256 }; a }"), "{ a }");
    }

    #[test]
    fn imports_of_ghost_traits() {
        assert_eq!(squeezed("use std::marker::Model; use a::b;"), "use a::b;");
        assert_eq!(squeezed("use std::marker::{Owns, PhantomData};"), "use std::marker::{ PhantomData};");
    }

    #[test]
    fn dropping() {
        assert_eq!(squeezed("#[derive(Drop)] struct A;"), "struct A;");
        assert_eq!(squeezed("#[derive(Clone, Drop, Copy)] struct A;"), "#[derive(Clone, Copy)] struct A;");
        assert_eq!(squeezed("#[derive(Clone, Drop)] struct A;"), "#[derive(Clone )] struct A;");
        assert_eq!(squeezed("fn f<T: Drop>(g: impl Fn(u8) + Drop) {}"), "fn f<T: >(g: impl Fn(u8) ) {}");
        assert_eq!(squeezed("fn f<T: Drop + Copy>() {}"), "fn f<T: Copy>() {}");
        assert_eq!(squeezed("impl Drop for A { fn drop(&mut self) {} }"), "impl Drop for A { fn drop(&mut self) {} }");
    }

    #[test]
    fn marks() {
        assert_eq!(squeezed("#![dialect(Rust)] #[total] #[inline] fn f() {}"), "#[inline] fn f() {}");
        assert_eq!(squeezed("#![total(derives)] fn f() {}"), "fn f() {}");
    }

    #[test]
    fn text_is_left_alone() {
        for same in [r#"let s = "requires { x }";"#, "// ghost { x };", "/* ensures { */ fn f() {}", "let c = '{'; let l: &'a u8;", r##"r#"ghost {"#"##] {
            assert_eq!(erase(same).unwrap(), same);
        }
    }

    #[test]
    fn antt_has_its_own_comments_and_strings() {
        assert_eq!(squeezed("fn f() ensures { a {- } -} } { 1 }"), "fn f() { 1 }");
        assert_eq!(squeezed("fn f() ensures {\n a -- it's a }\n } { 1 }"), "fn f() { 1 }");
        assert_eq!(squeezed("fn f() ensures { s ≡ \"}\" } { 1 }"), "fn f() { 1 }");
    }

    #[test]
    fn lines_and_columns_stay() {
        let text = "fn f(n: u8)\n    ensures { n ≡ n\n      × ⊤ }\n{ g(n) }\n";
        let erased = erase(text).unwrap();
        assert_eq!(erased.lines().count(), text.lines().count());
        for (a, b) in text.lines().zip(erased.lines()) {
            assert_eq!(a.chars().count(), b.chars().count());
        }
    }

    #[test]
    fn mistakes_are_reported_by_line() {
        assert_eq!(erase("fn f()\n  ensures { a").unwrap_err().line, 2);
        assert_eq!(erase("\n\nghost 1").unwrap_err().line, 3);
    }

    #[test]
    fn finds_foreign_code() {
        assert_eq!(foreign("fn f() {}\n\nunsafe extern \"C\" {\n    safe fn getpid() -> u32 ensures { result ≡ 7 };\n}"), Some(3));
        assert_eq!(foreign("pub extern\"C\" fn f() {}"), Some(1));
        for none in ["  // An extern function would be trusted.", "/// extern", "fn external() {}", "let extern_ = 1; let an_extern = 2;", ""] {
            assert_eq!(foreign(none), None, "{none}");
        }
        // What only looks like a comment, and what may be more than a word in a text.
        for hidden in ["/*\n// */ unsafe extern \"C\" {}", "let s = \"\n// \"; unsafe extern \"C\" {}", "mod requires { unsafe extern \"C\" {} }", "/* extern */"] {
            assert!(foreign(hidden).is_some(), "{hidden}");
        }
    }

    #[test]
    fn skips_antt() {
        assert_eq!(skip_antt("{ a { b } c } d", 0), Some(13));
        assert_eq!(skip_antt("{ a", 0), None);
    }
}

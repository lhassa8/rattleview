//! Just enough of Rust's tokens, with each AnTT block as one token.

use crate::{Error, line_of};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Ident,
    /// One character.
    Punct,
    /// A literal or a lifetime.
    Other,
    /// `{ .. }` holding AnTT.
    Antt,
}

#[derive(Debug, Clone, Copy)]
pub struct Token {
    pub kind: Kind,
    pub start: usize,
    pub end: usize,
}

fn is_word(c: char) -> bool {
    c == '_' || c.is_alphanumeric()
}

pub fn lex(text: &str) -> Result<Vec<Token>, Error> {
    let bytes = text.as_bytes();
    let mut tokens: Vec<Token> = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        let rest = &text[at..];
        let fail = |message: &str| Error { line: line_of(text, at), message: message.into() };
        let c = rest.chars().next().expect("in the text");
        if c.is_whitespace() {
            at += c.len_utf8();
        } else if rest.starts_with("//") {
            at += rest.find('\n').unwrap_or(rest.len());
        } else if rest.starts_with("/*") {
            at += block_comment(rest).ok_or_else(|| fail("unclosed comment"))?;
        } else if let Some(len) = string(rest) {
            let len = len.ok_or_else(|| fail("unclosed string"))?;
            tokens.push(Token { kind: Kind::Other, start: at, end: at + len });
            at += len;
        } else if c == '\'' {
            let len = quote(rest);
            tokens.push(Token { kind: Kind::Other, start: at, end: at + len });
            at += len;
        } else if c == '{' && opens_antt(text, &tokens) {
            let end = skip_antt(text, at).ok_or_else(|| fail("this AnTT text has no closing `}`"))?;
            tokens.push(Token { kind: Kind::Antt, start: at, end });
            at = end;
        } else if is_word(c) {
            let len = rest.find(|c| !is_word(c)).unwrap_or(rest.len());
            let kind = if c.is_ascii_digit() { Kind::Other } else { Kind::Ident };
            tokens.push(Token { kind, start: at, end: at + len });
            at += len;
        } else {
            tokens.push(Token { kind: Kind::Punct, start: at, end: at + c.len_utf8() });
            at += c.len_utf8();
        }
    }
    Ok(tokens)
}

/// Whether a `{` after `tokens` starts AnTT text.
fn opens_antt(text: &str, tokens: &[Token]) -> bool {
    // The word `back` tokens ago.
    let word = |back: usize| tokens.len().checked_sub(back).map_or("", |i| &text[tokens[i].start..tokens[i].end]);
    let hard = |w: &str| matches!(w, "requires" | "ensures");
    let soft = |back: usize| crate::SOFT_CLAUSES.contains(&word(back)) && !crate::NOT_BEFORE_CLAUSE.contains(&word(back + 1));
    let named = tokens.last().is_some_and(|t| t.kind == Kind::Ident);
    if word(1) == "ghost" || hard(word(1)) || soft(1) || (word(1) == "!" && word(2) == "prove") {
        return true;
    }
    if word(1) == "*" && hard(word(2)) {
        return true;
    }
    if named && (hard(word(2)) || (soft(2) && word(1) == "io")) {
        return true;
    }
    // `ghost name: {` and `ghost name = {`, or `ghost name: { .. } = {`.
    match word(1) {
        ":" => word(3) == "ghost",
        "=" => word(3) == "ghost" || (tokens.len() >= 2 && tokens[tokens.len() - 2].kind == Kind::Antt && word(5) == "ghost"),
        _ => false,
    }
}

/// Past the `{ .. }` that starts at `open`, by AnTT's rules: `--` and
/// `{- -}` comments, strings and `« »` names can hold any bracket.
pub fn skip_antt(text: &str, open: usize) -> Option<usize> {
    let mut depth = 0usize;
    let mut at = open;
    let mut before = ' ';
    while at < text.len() {
        let rest = &text[at..];
        let c = rest.chars().next()?;
        let mut len = c.len_utf8();
        if rest.starts_with("{-") {
            len = nested(rest, "{-", "-}")?;
        } else if rest.starts_with("--") && !is_word(before) {
            len = rest.find('\n').unwrap_or(rest.len());
        } else if c == '"' {
            len = quoted(rest)?;
        } else if c == '«' {
            len = rest.find('»')? + '»'.len_utf8();
        } else if c == '{' {
            depth += 1;
        } else if c == '}' {
            depth -= 1;
            if depth == 0 {
                return Some(at + 1);
            }
        }
        before = c;
        at += len;
    }
    None
}

fn nested(text: &str, open: &str, close: &str) -> Option<usize> {
    let (mut depth, mut at) = (0usize, 0);
    while at < text.len() {
        let rest = &text[at..];
        if rest.starts_with(open) {
            depth += 1;
            at += open.len();
        } else if rest.starts_with(close) {
            depth -= 1;
            at += close.len();
            if depth == 0 {
                return Some(at);
            }
        } else {
            at += rest.chars().next()?.len_utf8();
        }
    }
    None
}

fn block_comment(text: &str) -> Option<usize> {
    nested(text, "/*", "*/")
}

/// The length of the `".."` that the text starts with.
fn quoted(text: &str) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut at = 1;
    while at < bytes.len() {
        match bytes[at] {
            b'\\' => at += 2,
            b'"' => return Some(at + 1),
            _ => at += 1,
        }
    }
    None
}

/// A string literal of any kind: its length, or `Some(None)` if unclosed.
fn string(text: &str) -> Option<Option<usize>> {
    let prefix = ["br", "cr", "b", "c", "r", ""].into_iter().find(|p| {
        let rest = text.strip_prefix(p).unwrap_or("x");
        rest.starts_with('"') || (p.ends_with('r') && rest.trim_start_matches('#').starts_with('"') && rest.starts_with('#'))
    })?;
    let rest = &text[prefix.len()..];
    if !prefix.ends_with('r') {
        return Some(quoted(rest).map(|len| len + prefix.len()));
    }
    let hashes = rest.len() - rest.trim_start_matches('#').len();
    let close = format!("\"{}", "#".repeat(hashes));
    let body = hashes + 1;
    Some(rest[body..].find(&close).map(|len| prefix.len() + body + len + close.len()))
}

/// The length of the character or lifetime that the text starts with.
fn quote(text: &str) -> usize {
    let mut chars = text.char_indices().skip(1);
    match chars.next() {
        Some((_, '\\')) => {
            // Past the escaped character, which may be a quote.
            chars.next();
            chars.find(|&(_, c)| c == '\'').map_or(text.len(), |(i, _)| i + 1)
        }
        Some((_, c)) => match chars.next() {
            Some((i, '\'')) => i + 1,
            _ if is_word(c) => 1 + text[1..].find(|c| !is_word(c)).unwrap_or(text.len() - 1),
            _ => 1,
        },
        None => 1,
    }
}

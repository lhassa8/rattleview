//! The JSON reader against serde_json's, which many use.

use rattleview::{Json, encoded, quoted};
use serde_json::Value;

struct Random(u64);

impl Random {
    fn below(&mut self, limit: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 16) as usize % limit
    }

    fn pick<'a>(&mut self, of: &[&'a str]) -> &'a str {
        of[self.below(of.len())]
    }

    /// Mostly JSON, and every so often not quite.
    fn json(&mut self, depth: usize) -> String {
        const PLAIN: [&str; 27] = [
            "0", "-0", "1", "-12", "3.25", "-0.5", "1e5", "2E-3", "1.5e+10", "true", "false", "null", "01", "1.", ".5", "-", "+1", "1e", "tru", "nul", "NaN", "0x1", "1.2.3", "--1", "9007199254740993",
            "0.0", "True",
        ];
        let good = self.below(60) > 0;
        let space = self.pick(&["", "", "", " ", "\n\t", "\r\n "]);
        let value = match self.below(if depth == 0 { 4 } else { 8 }) {
            0 | 1 => PLAIN[self.below(if good { 12 } else { PLAIN.len() })].to_string(),
            2 | 3 => self.string(),
            4 | 5 => {
                let items: Vec<String> = (0..self.below(4)).map(|_| self.json(depth - 1)).collect();
                format!("[{space}{}{}", items.join(","), if good { "]" } else { self.pick(&["", "}", ",]", "]]"]) })
            }
            _ => {
                let items: Vec<String> = (0..self.below(4)).map(|i| format!("\"n{i}\"{space}{}{}", if good { ":" } else { self.pick(&[":", "", "::", ","]) }, self.json(depth - 1))).collect();
                format!("{{{}{}", items.join(","), if good { "}" } else { self.pick(&["", "]", ",}", "}"]) })
            }
        };
        format!("{space}{value}{space}")
    }

    fn string(&mut self) -> String {
        const PARTS: [&str; 20] =
            ["a", " ", "é", "漢", "🎉", "\\n", "\\\"", "\\\\", "\\/", "\\b", "\\u0041", "\\u00e9", "\\ud83c\\udf89", "\\t", "\u{7f}", "\\x", "\n", "\\u12", "\\u+041", "\\"];
        let good = self.below(40) > 0;
        let parts: String = (0..self.below(5)).map(|_| PARTS[self.below(if good { 15 } else { PARTS.len() })]).collect();
        format!("\"{parts}\"")
    }
}

/// Every value has to be there by its path, and be the same.
fn same(json: &Json, path: &str, value: &Value, text: &str) {
    let inner = |name: &str| if path.is_empty() { name.to_string() } else { format!("{path}.{name}") };
    match value {
        Value::Null => assert_eq!((json.text(path), json.count(path)), (None, 0), "{path} in {text}"),
        Value::Bool(is) => assert_eq!(json.text(path), Some(is.to_string()), "{path} in {text}"),
        Value::Number(number) => assert_eq!(json.text(path).and_then(|t| t.parse::<f64>().ok()), number.as_f64(), "{path} in {text}"),
        Value::String(string) => assert_eq!(json.text(path).as_ref(), Some(string), "{path} in {text}"),
        Value::Array(items) => {
            assert_eq!(json.count(path), items.len(), "{path} in {text}");
            assert_eq!(json.text(&inner(&items.len().to_string())), None);
            items.iter().enumerate().for_each(|(i, item)| same(json, &inner(&i.to_string()), item, text));
        }
        Value::Object(items) => {
            assert_eq!(json.count(path), items.len(), "{path} in {text}");
            assert_eq!(json.text(&inner("nothing")), None);
            items.iter().for_each(|(name, item)| same(json, &inner(name), item, text));
        }
    }
}

#[test]
fn agrees_with_serde_json() {
    let mut random = Random(0x5eed);
    let (mut good, mut bad) = (0, 0);
    for _ in 0..300_000 {
        let text = random.json(3);
        match (serde_json::from_str::<Value>(&text), Json::read(&text)) {
            (Ok(value), Some(json)) => {
                good += 1;
                same(&json, "", &value, &text);
            }
            (Err(_), None) => bad += 1,
            // Half a character, for which it refuses the whole text, and this puts in a sign.
            (Err(why), Some(_)) if why.to_string().contains("hex escape") && text.contains("\\ud") => {}
            (theirs, ours) => panic!("{text:?}: serde_json has {theirs:?}, and this {ours:?}"),
        }
    }
    assert!(good > 100_000 && bad > 5_000, "{good} {bad}");
}

#[test]
fn takes_any_text() {
    assert!(Json::read(&"[".repeat(1_000_000)).is_none());
    assert!(Json::read(&("[".repeat(100) + &"]".repeat(100))).is_some());
    for text in ["", " ", "1 2", "[1 2]", "{\"a\" 1}", "{1:2}", "[]]", "\"a", "\"\\ud800", "\u{feff}1", "{,}", "[,]", "{\"a\":}", "nulll"] {
        assert_eq!(Json::read(text), None, "{text}");
    }
    // Half a character. Others refuse the whole text for that.
    assert_eq!(Json::read("\"\\ud800x\"").unwrap().text("").unwrap(), "\u{fffd}x");
}

/// Each value is found without a look at those before it: otherwise this takes minutes.
#[test]
fn reads_large_texts() {
    const ITEMS: usize = 50_000;
    let items: Vec<String> = (0..ITEMS).map(|i| format!("{{\"key\":{i},\"lines\":[{{\"what\":\"w{i}\"}}]}}")).collect();
    let json = Json::read(&format!("{{\"items\":[{}]}}", items.join(","))).unwrap();
    assert_eq!(json.count("items"), ITEMS);
    for i in 0..ITEMS {
        assert_eq!(json.whole(&format!("items.{i}.key")), Some(i as i64));
        assert_eq!(json.text(&format!("items.{i}.lines.0.what")), Some(format!("w{i}")));
    }
    assert_eq!((json.text("items.01.key"), json.text("items.+1.key")), (None, None));
}

#[test]
fn rounds() {
    let json = Json::read("[0.4, 0.5, -0.4, -0.5, 21.49, 21.5, -7, 1e3, \"5\", 99999999999999999999, 12.05]").unwrap();
    let whole: Vec<Option<i64>> = (0..json.count("")).map(|i| json.whole(&i.to_string())).collect();
    assert_eq!(whole, [Some(0), Some(1), Some(0), Some(-1), Some(21), Some(22), Some(-7), None, None, None, Some(12)]);
}

#[test]
fn writes_what_others_read() {
    let mut random = Random(9);
    for _ in 0..50_000 {
        let text: String = (0..random.below(6)).map(|_| char::from_u32([random.below(0x80), random.below(0x11_0000)][random.below(2)] as u32).unwrap_or('"')).collect();
        assert_eq!(serde_json::from_str::<String>(&quoted(&text)).unwrap(), text);
        assert_eq!(Json::read(&quoted(&text)).unwrap().text("").unwrap(), text);
    }
    assert_eq!(encoded("São Paulo/a&b=ß~"), "S%C3%A3o%20Paulo%2Fa%26b%3D%C3%9F~");
}

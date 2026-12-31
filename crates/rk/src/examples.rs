//! The examples' source, for those who have `rk` but not the repository, such as a coding agent in an app's folder.

/// An example: its name, what it shows, and its files.
type Example = (&'static str, &'static str, &'static [(&'static str, &'static str)]);

macro_rules! example {
    ($name:literal, $shows:literal, $($file:literal),+) => {
        ($name, $shows, &[$(($file, include_str!(concat!("../../../examples/", $name, "/src/", $file)))),+])
    };
}

const EXAMPLES: &[Example] = &[
    example!("counter", "an invariant, and the least that an app is", "lib.rt"),
    example!("countdown", "a timer", "lib.rt"),
    example!("todo", "three files, opening and saving, dropping files, moving rows, old saved data", "lib.rt", "file.rt", "checks.rt"),
    example!("spending", "tables whose rows move, sums of money, two files", "lib.rt", "money.rt"),
    example!("books", "a table to search and sort, whose rows open in windows, in three files", "lib.rt", "list.rt", "checks.rt"),
    example!("notes", "an outline beside a text editor, and more windows", "lib.rt"),
    example!("diary", "days and pictures", "lib.rt"),
    example!("sketch", "a drawing that takes the mouse and the keys, undo, sliders", "lib.rt"),
    example!("water", "an app in the menu bar, a chart, tabs", "lib.rt"),
    example!("weather", "asking a server, and reading JSON", "lib.rt"),
    example!("vale", "a game with pictures as buttons, a timer, in two files", "lib.rt", "checks.rt"),
];

pub fn list() -> String {
    let mut out = String::from("`rk example NAME` prints the source of one of these. All are proved.\n\n");
    for (name, shows, files) in EXAMPLES {
        let lines: usize = files.iter().map(|(_, text)| text.lines().count()).sum();
        out += &format!("  {name:<10} {shows} ({lines} lines)\n");
    }
    out
}

pub fn source(name: &str) -> Result<String, String> {
    let (_, _, files) = EXAMPLES.iter().find(|(is, ..)| *is == name).ok_or_else(|| format!("no example is called {name}. `rk example` lists them"))?;
    Ok(files.iter().map(|(file, text)| format!("// ==== src/{file} ====\n{text}\n")).collect())
}

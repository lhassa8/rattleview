//! For a crate's `build.rs`: erases a Rattle crate into `OUT_DIR`.

use std::path::{Path, PathBuf};
use std::{env, fs, process};

use crate::{erase, module_file};

/// Erases the crate whose root is `src/lib.rt` into `OUT_DIR/rattle/`, for
/// `include!(concat!(env!("OUT_DIR"), "/rattle/lib.rs"));`. Prints what is
/// wrong and stops the build if it can't.
pub fn build() {
    let dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("run by cargo"));
    let out = PathBuf::from(env::var("OUT_DIR").expect("run by cargo")).join("rattle");
    match erase_tree(&dir.join("src/lib.rt"), &out.join("lib.rs")) {
        Ok(files) => files.iter().for_each(|f| println!("cargo::rerun-if-changed={}", f.display())),
        Err(message) => {
            // Cargo shows a failed build script's stderr.
            eprintln!("error: {message}");
            process::exit(1);
        }
    }
}

/// Writes a file, and its folder, but leaves one that is so already: cargo
/// builds again what has a new time.
pub fn write_if_changed(to: &Path, text: &str) -> Result<(), String> {
    if fs::read_to_string(to).is_ok_and(|now| now == text) {
        return Ok(());
    }
    let written = to.parent().map_or(Ok(()), fs::create_dir_all).and_then(|()| fs::write(to, text));
    written.map_err(|e| format!("{}: {e}", to.display()))
}

/// Erases `file` to `to`, and each module below it beside that. Gives the
/// files it read.
pub fn erase_tree(file: &Path, to: &Path) -> Result<Vec<PathBuf>, String> {
    let text = fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
    // A `.rs` file holds no contracts, and may use their words as names.
    let is_rattle = file.extension().is_some_and(|e| e == "rt");
    let erased = if is_rattle { erase(&text).map_err(|e| format!("{}:{}: {}", file.display(), e.line, e.message))? } else { text };
    // An included file can't have inner docs.
    let erased: String = erased.split_inclusive('\n').map(|l| if l.starts_with("//!") { l.replacen("//!", "// ", 1) } else { l.into() }).collect();
    let dir = to.parent().expect("has a folder");
    write_if_changed(to, &erased)?;

    let stem = to.file_stem().and_then(|s| s.to_str()).unwrap_or("lib");
    let below = if matches!(stem, "lib" | "main" | "mod") { dir.to_path_buf() } else { dir.join(stem) };
    let mut files = vec![file.to_path_buf()];
    for name in modules(&erased) {
        let from = module_file(file, &name).ok_or_else(|| format!("{}: no file for `mod {name};`", file.display()))?;
        files.extend(erase_tree(&from, &below.join(format!("{name}.rs")))?);
    }
    Ok(files)
}

/// The names in lines like `pub mod name;`.
fn modules(text: &str) -> Vec<String> {
    let name = |line: &str| {
        let line = line.trim().strip_suffix(';')?;
        let (before, name) = line.rsplit_once(' ')?;
        (before == "mod" || (before.starts_with("pub") && before.ends_with(" mod"))).then(|| name.to_string())
    };
    text.lines().filter_map(name).collect()
}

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
    if let Err(message) = erase_tree(&dir.join("src/lib.rt"), &out.join("lib.rs")) {
        // Cargo shows a failed build script's stderr.
        eprintln!("error: {message}");
        process::exit(1);
    }
}

/// Erases `file` to `to`, and each module below it beside that.
pub fn erase_tree(file: &Path, to: &Path) -> Result<(), String> {
    println!("cargo::rerun-if-changed={}", file.display());
    let text = fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
    // A `.rs` file holds no contracts, and may use their words as names.
    let is_rattle = file.extension().is_some_and(|e| e == "rt");
    let erased = if is_rattle { erase(&text).map_err(|e| format!("{}:{}: {}", file.display(), e.line, e.message))? } else { text };
    // An included file can't have inner docs.
    let erased: String = erased.split_inclusive('\n').map(|l| if l.starts_with("//!") { l.replacen("//!", "// ", 1) } else { l.into() }).collect();
    let dir = to.parent().expect("has a folder");
    fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    fs::write(to, &erased).map_err(|e| format!("{}: {e}", to.display()))?;

    let stem = to.file_stem().and_then(|s| s.to_str()).unwrap_or("lib");
    let below = if matches!(stem, "lib" | "main" | "mod") { dir.to_path_buf() } else { dir.join(stem) };
    for name in modules(&erased) {
        let from = module_file(file, &name).ok_or_else(|| format!("{}: no file for `mod {name};`", file.display()))?;
        erase_tree(&from, &below.join(format!("{name}.rs")))?;
    }
    Ok(())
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

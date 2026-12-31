//! An app's folder, and what is made from it.

use std::fs;
use std::path::{Path, PathBuf};

use rattle_erase::build::{erase_tree, write_if_changed};

/// The kit's crates, in the checkout that `rk` was built from.
pub const CRATES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/..");
/// As in Rattle, arithmetic never wraps silently, and a panic ends the process.
pub const PROFILES: &str = "[profile.dev]\noverflow-checks = true\npanic = \"abort\"\n\n[profile.release]\noverflow-checks = true\npanic = \"abort\"\n\n[workspace]\n";
pub const OLDEST_MACOS: &str = "14.0";

#[derive(Debug, PartialEq)]
pub struct Project {
    pub folder: PathBuf,
    /// As the user sees it.
    pub name: String,
    identifier: String,
    pub version: String,
}

impl Project {
    pub fn read(folder: &Path) -> Result<Project, String> {
        let file = folder.join("rk.toml");
        let text = fs::read_to_string(&file).map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => format!("there is no app in {}: it has no rk.toml. `rk new FOLDER` makes one", folder.display()),
            _ => format!("{}: {e}", file.display()),
        })?;
        crate::doctor::kit().map_err(|e| format!("the kit is {e}"))?;
        Project::parse(folder, &text).map_err(|e| format!("{}: {e}", file.display()))
    }

    /// `key = "value"` lines, the part of TOML that this needs.
    fn parse(folder: &Path, text: &str) -> Result<Project, String> {
        let (mut name, mut identifier, mut version) = (None, None, None);
        for (at, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let wrong = || format!("line {}: expected `key = \"value\"`", at + 1);
            let (key, value) = line.split_once('=').ok_or_else(wrong)?;
            let value = value.trim().strip_prefix('"').and_then(|v| v.strip_suffix('"')).ok_or_else(wrong)?;
            if value.contains(['"', '\\']) {
                return Err(wrong());
            }
            let slot = match key.trim() {
                "name" => &mut name,
                "identifier" => &mut identifier,
                "version" => &mut version,
                key => return Err(format!("line {}: `{key}` isn't name, identifier or version", at + 1)),
            };
            *slot = Some(value.to_string());
        }
        let name = name.ok_or("`name` is missing")?;
        let identifier = identifier.ok_or("`identifier` is missing")?;
        let version = version.ok_or("`version` is missing")?;
        // These become file names, and parts of the bundle's Info.plist.
        if name.trim().is_empty() || name.starts_with('.') || name.contains(['/', ':']) || name.contains(char::is_control) {
            return Err(format!("`{name}` can't be an app's name"));
        }
        if !identifier.contains('.') || !identifier.chars().all(|c| c.is_ascii_alphanumeric() || ".-".contains(c)) {
            return Err(format!("`{identifier}` isn't an identifier such as com.example.app"));
        }
        if !version.split('.').all(|part| !part.is_empty() && part.chars().all(|c| c.is_ascii_digit())) {
            return Err(format!("`{version}` isn't a version such as 1.0.0"));
        }
        Ok(Project { folder: folder.to_path_buf(), name, identifier, version })
    }

    /// The name as cargo allows it.
    pub fn program(&self) -> String {
        slug(&self.name)
    }

    /// A version for the cargo package that only this folder has. Cargo takes two packages of the same name and version
    /// for one, wherever they are. So if they shared a target folder, `rk check` could run the other app.
    pub fn package_version(&self) -> Result<String, String> {
        let folder = std::path::absolute(&self.folder).map_err(|e| e.to_string())?;
        // FNV-1a, which stays the same from one version of Rust to the next.
        let hash = folder.as_os_str().as_encoded_bytes().iter().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3));
        Ok(format!("0.0.0+in-{hash:016x}"))
    }

    /// Makes the cargo package, and gives its folder.
    pub fn generate(&self) -> Result<PathBuf, String> {
        let made = self.folder.join("target/rk");
        let root = self.folder.join("src/lib.rt");
        erase_tree(&root, &made.join("app/lib.rs"))?;
        let source = fs::read_to_string(&root).map_err(|e| e.to_string())?;
        if !source.contains("type Main") {
            return Err(format!("{}: say which type is the app, such as `pub type Main = MyApp;`", root.display()));
        }
        let (program, version) = (self.program(), self.package_version()?);
        let manifest = format!(
            r#"# Made by `rk`. Edit rk.toml and src instead.
[package]
name = "{program}"
version = "{version}"
edition = "2024"
publish = false

[lib]
name = "rattle_app"
path = "app/lib.rs"

[[bin]]
name = "{program}"
path = "main.rs"

[dependencies]
rattleview = {{ path = '{CRATES}/rattleview' }}
rattleview-mac = {{ path = '{CRATES}/rattleview-mac' }}

{PROFILES}"#
        );
        write_if_changed(&made.join("Cargo.toml"), &manifest)?;
        write_if_changed(&made.join("main.rs"), &format!("fn main() {{\n    rattleview_mac::main::<rattle_app::Main>({:?}, {:?});\n}}\n", self.identifier, self.pictures()?))?;
        let lock = made.join("Cargo.lock");
        if !lock.exists() {
            // The versions that the kit is tested with.
            fs::copy(format!("{CRATES}/../Cargo.lock"), &lock).map_err(|e| format!("Cargo.lock: {e}"))?;
        }
        Ok(made)
    }

    /// Where the app's own pictures are, if it has any.
    pub fn pictures(&self) -> Result<PathBuf, String> {
        std::path::absolute(self.folder.join("pictures")).map_err(|e| e.to_string())
    }

    /// A line of cargo's, about the files that the user wrote.
    pub fn in_source(&self, line: &str) -> String {
        let mut out = String::new();
        let mut rest = line;
        while let Some(at) = rest.find("app/") {
            let (before, path) = rest.split_at(at);
            out.push_str(before);
            let is_start = !before.ends_with(|c: char| c.is_alphanumeric() || "/-_.".contains(c));
            let end = path.find(".rs").filter(|end| path[..*end].chars().all(|c| c.is_alphanumeric() || "/_".contains(c)));
            match end {
                Some(end) if is_start => {
                    let stem = &path["app/".len()..end];
                    let kind = if self.folder.join(format!("src/{stem}.rt")).exists() { "rt" } else { "rs" };
                    out.push_str(&format!("{}/{stem}.{kind}", self.folder.join("src").display()));
                    rest = &path[end + ".rs".len()..];
                }
                _ => {
                    out.push_str("app/");
                    rest = &path["app/".len()..];
                }
            }
        }
        out + rest
    }

    /// The bundle's Info.plist.
    pub fn info(&self, icon: bool) -> String {
        let escaped = |text: &str| text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
        let mut keys = vec![
            ("CFBundleName", self.name.as_str()),
            ("CFBundleDisplayName", &self.name),
            ("CFBundleExecutable", &self.name),
            ("CFBundleIdentifier", &self.identifier),
            ("CFBundleShortVersionString", &self.version),
            ("CFBundleVersion", &self.version),
            ("CFBundlePackageType", "APPL"),
            ("CFBundleInfoDictionaryVersion", "6.0"),
            ("LSMinimumSystemVersion", OLDEST_MACOS),
            ("NSPrincipalClass", "NSApplication"),
        ];
        if icon {
            keys.push(("CFBundleIconFile", "icon"));
        }
        let keys: String = keys.iter().map(|(key, value)| format!("\t<key>{key}</key>\n\t<string>{}</string>\n", escaped(value))).collect();
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\">\n<dict>\n{keys}\t<key>NSHighResolutionCapable</key>\n\t<true/>\n\t<key>NSAppTransportSecurity</key>\n\t<dict>\n\t\t<key>NSAllowsLocalNetworking</key>\n\t\t<true/>\n\t</dict>\n</dict>\n</plist>\n"
        )
    }
}

fn slug(name: &str) -> String {
    let words: String = name.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect();
    let words = words.trim_matches('-');
    // Never one of Rust's words, nor empty, and it starts with a letter.
    format!("app-{words}").trim_end_matches('-').into()
}

/// Makes a small app to start from.
pub fn new(folder: &Path) -> Result<(), String> {
    let full = std::path::absolute(folder).map_err(|e| e.to_string())?;
    let name = full.file_name().and_then(|n| n.to_str()).ok_or("the folder needs a name")?;
    if folder.join("rk.toml").exists() || folder.join("src").exists() {
        return Err(format!("{} has an app already", folder.display()));
    }
    let settings = format!("name = \"{name}\"\nidentifier = \"com.example.{}\"\nversion = \"0.1.0\"\n", slug(name));
    Project::parse(folder, &settings)?;
    let files = [
        ("rk.toml", settings.as_str()),
        ("src/lib.rt", include_str!("new.rt")),
        (".gitignore", "target\n"),
        // Codex and others read the first. Claude Code reads the second, which brings in the first.
        ("AGENTS.md", include_str!("agents.md")),
        ("CLAUDE.md", "@AGENTS.md\n"),
    ];
    for (file, text) in files {
        if !folder.join(file).exists() {
            write_if_changed(&folder.join(file), text)?;
        }
    }
    let shown = folder.display().to_string();
    let typed = if shown.contains(|c: char| !(c.is_alphanumeric() || "/._-~".contains(c))) { format!("'{}'", shown.replace('\'', "'\\''")) } else { shown.clone() };
    println!("Made {shown}. Next: rk run {typed}, or rk check {typed}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> Result<Project, String> {
        Project::parse(Path::new("x"), text)
    }

    const GOOD: &str = "# mine\nname = \"To & Do\"\nidentifier = \"a.b-c\"\nversion = \"1.2\"\n";

    #[test]
    fn reads_the_settings() {
        let project = parse(GOOD).unwrap();
        assert_eq!((project.name.as_str(), project.program().as_str()), ("To & Do", "app-to---do"));
        assert!(project.info(true).contains("<string>To &amp; Do</string>"));
    }

    #[test]
    fn apps_of_one_name_are_two_packages() {
        let version = |folder: &str| Project::parse(Path::new(folder), GOOD).unwrap().package_version().unwrap();
        assert_ne!(version("one/app"), version("two/app"));
        assert_eq!(version("one/app"), version("one/app"));
        // The folder may be given as `.` from inside it.
        assert_eq!(version("."), version(&std::env::current_dir().unwrap().display().to_string()));
    }

    #[test]
    fn refuses_what_a_bundle_cant_have() {
        for (from, to) in [("To & Do", "../x"), ("To & Do", ""), ("a.b-c", "a b.c"), ("a.b-c", "plain"), ("1.2", "1.x"), ("1.2", "1."), ("name", "nam"), ("\"1.2\"", "1.2")] {
            assert!(parse(&GOOD.replace(from, to)).is_err(), "{from} -> {to}");
        }
    }

    #[test]
    fn names_the_users_files() {
        let project = parse(GOOD).unwrap();
        assert_eq!(project.in_source("  --> app/file.rs:3:9"), "  --> x/src/file.rs:3:9");
        assert_eq!(project.in_source("myapp/file.rs and app/ alone"), "myapp/file.rs and app/ alone");
    }

    #[test]
    fn every_name_gives_a_package() {
        for name in ["To Do", "9", "漢字", "Counter", "fn", "test"] {
            let slug = slug(name);
            assert!(slug.starts_with(|c: char| c.is_ascii_alphabetic()), "{name}: {slug}");
        }
    }
}

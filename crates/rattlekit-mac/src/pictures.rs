//! Where an app's pictures are: its own, which come with it, and those that the user chose.

use std::path::{Path, PathBuf};
use std::{fs, io};

use objc2::rc::Retained;
use objc2::AllocAnyThread;
use objc2_app_kit::NSImage;
use objc2_foundation::{NSBundle, NSString};

/// Starts the name of a picture that the user chose.
const CHOSEN: &str = "chosen:";

pub(crate) struct Pictures {
    own: PathBuf,
    chosen: Option<PathBuf>,
}

impl Pictures {
    /// `own` is where they are for a build that isn't in a bundle.
    pub(crate) fn new(own: &str, chosen: Option<PathBuf>) -> Pictures {
        let bundled = NSBundle::mainBundle().bundleIdentifier().and_then(|_| NSBundle::mainBundle().resourcePath());
        Pictures { own: bundled.map_or_else(|| own.into(), |path| Path::new(&path.to_string()).join("pictures")), chosen }
    }

    fn file(&self, name: &str) -> Option<PathBuf> {
        let (folder, name) = match name.strip_prefix(CHOSEN) {
            Some(name) => (self.chosen.as_ref()?, name),
            None => (&self.own, name),
        };
        // An app's text can come from anywhere, so a name never leads out of the folder.
        (!name.is_empty() && !name.starts_with('.') && !name.contains(['/', '\0'])).then(|| folder.join(name))
    }

    pub(crate) fn image(&self, name: &str) -> Option<Retained<NSImage>> {
        load(&self.file(name)?)
    }

    /// The app's own picture with this name, for checks to choose.
    pub(crate) fn own(&self, name: &str) -> PathBuf {
        self.own.join(name)
    }

    /// Copies a picture from anywhere, and gives the name that it has from now on.
    pub(crate) fn choose(&self, from: &Path) -> Result<String, String> {
        if load(from).is_none() {
            return Err("It isn\u{2019}t a picture that this Mac can show.".into());
        }
        let folder = self.chosen.as_ref().ok_or("This app can\u{2019}t keep pictures.")?;
        let copy = || -> io::Result<String> {
            let bytes = fs::read(from)?;
            let kind: String = from.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default().chars().filter(char::is_ascii_alphanumeric).collect();
            let name = format!("{:016x}{:x}.{kind}", sum(&bytes), bytes.len());
            let to = folder.join(&name);
            if !to.exists() {
                fs::create_dir_all(folder)?;
                let new = folder.join(".new");
                fs::write(&new, &bytes)?;
                fs::rename(new, to)?;
            }
            Ok(name)
        };
        copy().map(|name| format!("{CHOSEN}{name}")).map_err(|e| e.to_string())
    }
}

fn load(file: &Path) -> Option<Retained<NSImage>> {
    NSImage::initWithContentsOfFile(NSImage::alloc(), &NSString::from_str(file.to_str()?))
}

/// FNV-1a, so that the same picture chosen twice is kept once.
fn sum(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |sum, byte| (sum ^ u64::from(*byte)).wrapping_mul(0x100_0000_01b3))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_a_copy_of_what_is_chosen() {
        let folder = std::env::temp_dir().join(format!("rattlekit-pictures-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let (good, bad) = (folder.join("A photo.PNG"), folder.join("bad.png"));
        fs::copy(concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/diary/pictures/empty.png"), &good).unwrap();
        fs::write(&bad, "not a picture").unwrap();
        let pictures = Pictures { own: folder.clone(), chosen: Some(folder.join("chosen")) };
        assert!(pictures.choose(&bad).is_err() && pictures.choose(&folder).is_err() && !folder.join("chosen").exists());
        let name = pictures.choose(&good).unwrap();
        assert_eq!(pictures.choose(&good), Ok(name.clone()));
        // The copy stays when the first one goes.
        fs::remove_file(&good).unwrap();
        assert!(name.ends_with(".png") && pictures.image(&name).is_some());
        assert_eq!(fs::read_dir(folder.join("chosen")).unwrap().count(), 1);
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_name_stays_in_its_folder() {
        let pictures = Pictures { own: "/own".into(), chosen: Some("/chosen".into()) };
        assert_eq!(pictures.file("a b.png"), Some("/own/a b.png".into()));
        assert_eq!(pictures.file("chosen:1.png"), Some("/chosen/1.png".into()));
        for name in ["", "../x.png", "/etc/x", "a/../../x", ".hidden", "chosen:", "chosen:../x", "chosen:/x", "a\0b"] {
            assert_eq!(pictures.file(name), None, "{name}");
        }
    }
}

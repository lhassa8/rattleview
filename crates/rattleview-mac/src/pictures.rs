//! Where an app's pictures are: its own, which come with it, and those that the user chose.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::{fs, io};

use objc2::rc::Retained;
use objc2::AllocAnyThread;
use objc2_app_kit::{NSBitmapImageFileType, NSBitmapImageRep, NSImage};
use objc2_foundation::{NSBundle, NSData, NSDictionary, NSString};

/// Starts the name of a picture that the user chose.
const CHOSEN: &str = "chosen:";

const NOT_ONE: &str = "It isn\u{2019}t a picture that this Mac can show.";

pub(crate) struct Pictures {
    own: PathBuf,
    chosen: Option<PathBuf>,
    /// The app's own that were shown, since a board may show one of them many times. The user's
    /// aren't kept: photos are large, and there may be thousands.
    read: RefCell<HashMap<String, Retained<NSImage>>>,
}

impl Pictures {
    /// `own` is where they are for a build that isn't in a bundle.
    pub(crate) fn new(own: &str, chosen: Option<PathBuf>) -> Pictures {
        let bundled = NSBundle::mainBundle().bundleIdentifier().and_then(|_| NSBundle::mainBundle().resourcePath());
        Pictures { own: bundled.map_or_else(|| own.into(), |path| Path::new(&path.to_string()).join("pictures")), chosen, read: RefCell::default() }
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
        if let Some(image) = self.read.borrow().get(name) {
            return Some(image.clone());
        }
        let image = load(&self.file(name)?)?;
        if !name.starts_with(CHOSEN) {
            self.read.borrow_mut().insert(name.to_string(), image.clone());
        }
        Some(image)
    }

    /// The app's own picture with this name, for checks to choose.
    pub(crate) fn own(&self, name: &str) -> PathBuf {
        self.own.join(name)
    }

    /// Copies a picture from anywhere, and gives the name that it has from now on.
    pub(crate) fn choose(&self, from: &Path) -> Result<String, String> {
        if load(from).is_none() {
            return Err(NOT_ONE.into());
        }
        let kind: String = from.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default().chars().filter(char::is_ascii_alphanumeric).collect();
        self.keep(&fs::read(from).map_err(|e| e.to_string())?, &kind)
    }

    /// The same for a picture that isn't in a file, whose bytes are of a kind such as "png".
    pub(crate) fn choose_data(&self, data: &NSData, kind: &str) -> Result<String, String> {
        if kind != "tiff" {
            return match NSImage::initWithData(NSImage::alloc(), data) {
                Some(_) => self.keep(&data.to_vec(), kind),
                None => Err(NOT_ONE.into()),
            };
        }
        // What apps give each other, and many times as large as it need be.
        // SAFETY: no properties, so none of a wrong type.
        let png = NSBitmapImageRep::imageRepWithData(data).and_then(|rep| unsafe { rep.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new()) });
        self.keep(&png.ok_or(NOT_ONE)?.to_vec(), "png")
    }

    fn keep(&self, bytes: &[u8], kind: &str) -> Result<String, String> {
        let folder = self.chosen.as_ref().ok_or("This app can\u{2019}t keep pictures.")?;
        let copy = || -> io::Result<String> {
            let name = format!("{:016x}{:x}.{kind}", sum(bytes), bytes.len());
            let to = folder.join(&name);
            if !to.exists() {
                fs::create_dir_all(folder)?;
                let new = folder.join(".new");
                fs::write(&new, bytes)?;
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
        let folder = std::env::temp_dir().join(format!("rattleview-pictures-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let (good, bad) = (folder.join("A photo.PNG"), folder.join("bad.png"));
        fs::copy(concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/diary/pictures/empty.png"), &good).unwrap();
        fs::write(&bad, "not a picture").unwrap();
        let pictures = Pictures { own: folder.clone(), chosen: Some(folder.join("chosen")), read: RefCell::default() };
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
    fn keeps_what_a_web_page_gives() {
        let folder = std::env::temp_dir().join(format!("rattleview-web-{}", std::process::id()));
        let png = fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/diary/pictures/empty.png")).unwrap();
        let tiff = NSBitmapImageRep::imageRepWithData(&NSData::with_bytes(&png)).unwrap().TIFFRepresentation().unwrap();
        let pictures = Pictures { own: folder.clone(), chosen: Some(folder.clone()), read: RefCell::default() };
        for kind in ["png", "tiff"] {
            assert!(pictures.choose_data(&NSData::with_bytes(b"not a picture"), kind).is_err() && !folder.exists());
        }
        for (data, kind) in [(NSData::with_bytes(&png), "png"), (tiff, "tiff")] {
            let name = pictures.choose_data(&data, kind).unwrap();
            assert!(name.ends_with(".png") && pictures.image(&name).is_some(), "{name}");
        }
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_name_stays_in_its_folder() {
        let pictures = Pictures { own: "/own".into(), chosen: Some("/chosen".into()), read: RefCell::default() };
        assert_eq!(pictures.file("a b.png"), Some("/own/a b.png".into()));
        assert_eq!(pictures.file("chosen:1.png"), Some("/chosen/1.png".into()));
        for name in ["", "../x.png", "/etc/x", "a/../../x", ".hidden", "chosen:", "chosen:../x", "chosen:/x", "a\0b"] {
            assert_eq!(pictures.file(name), None, "{name}");
        }
    }
}

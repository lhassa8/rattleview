//! The sound that the app asks for, once each time that it asks for another.

use std::cell::RefCell;

use objc2_app_kit::{NSBeep, NSSound};
use objc2_foundation::NSString;
use rattleview::Sound;

thread_local! {
    /// What the app asked for after the last event.
    static ASKED: RefCell<Option<Sound>> = const { RefCell::new(None) };
    /// What was played last, during checks, which make no sound.
    static PLAYED: RefCell<Option<Sound>> = const { RefCell::new(None) };
}

/// Plays what the app asks for now, unless it asked for the same after the event before.
pub(crate) fn hold(wanted: Option<Sound>, is_checking: bool) {
    let before = ASKED.replace(wanted.clone());
    let Some(sound) = wanted.filter(|sound| before.as_ref() != Some(sound)) else { return };
    if is_checking {
        PLAYED.replace(Some(sound));
        return;
    }
    let named = match &sound {
        Sound::Alert => None,
        Sound::Named { name } => NSSound::soundNamed(&NSString::from_str(name)),
    };
    match named {
        Some(named) => {
            // From its start, also if it still plays from the time before.
            named.stop();
            named.play();
        }
        None => NSBeep(),
    }
}

/// The app starts anew, and may ask for the same again.
pub(crate) fn forget() {
    ASKED.replace(None);
}

/// For checks: what was played since this was last asked.
pub(crate) fn played() -> Option<Sound> {
    PLAYED.take()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Those that the kit's docs name.
    #[test]
    fn the_macs_sounds_are_there() {
        for name in ["Basso", "Blow", "Bottle", "Frog", "Funk", "Glass", "Hero", "Morse", "Ping", "Pop", "Purr", "Sosumi", "Submarine", "Tink"] {
            assert!(NSSound::soundNamed(&NSString::from_str(name)).is_some(), "{name}");
        }
        assert!(NSSound::soundNamed(&NSString::from_str("No Such Sound")).is_none());
    }

    /// Without a sound: its volume is this test's own.
    #[test]
    fn the_mac_plays_one() {
        let tink = NSSound::soundNamed(&NSString::from_str("Tink")).expect("Tink");
        tink.setVolume(0.0);
        assert!(tink.play());
        tink.stop();
    }

    #[test]
    fn a_sound_plays_once_until_another_is_asked_for() {
        let glass = || Some(rattleview::sound("Glass"));
        forget();
        assert_eq!(played(), None);
        hold(glass(), true);
        assert_eq!(played(), glass());
        hold(glass(), true);
        assert_eq!(played(), None);
        hold(None, true);
        hold(glass(), true);
        assert_eq!(played(), glass());
        hold(Some(Sound::Alert), true);
        assert_eq!(played(), Some(Sound::Alert));
        // After a new start, the same counts as new.
        forget();
        hold(Some(Sound::Alert), true);
        assert_eq!(played(), Some(Sound::Alert));
    }
}

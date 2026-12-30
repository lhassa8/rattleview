//! `rk live`: runs an app, and builds and opens it again each time that one of its files is saved.

use std::collections::BTreeMap;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant, SystemTime};
use std::{fs, thread};

use crate::project::Project;

const LOOK: Duration = Duration::from_millis(100);
/// How long the app has to save and quit.
const QUIT: Duration = Duration::from_secs(3);

/// The app's files, and when each was saved.
fn files(folder: &Path) -> BTreeMap<PathBuf, (Option<SystemTime>, u64)> {
    let (mut found, mut left) = (BTreeMap::new(), vec![folder.join("src"), folder.join("pictures"), folder.join("rk.toml")]);
    while let Some(path) = left.pop() {
        if let Ok(inside) = fs::read_dir(&path) {
            left.extend(inside.flatten().map(|it| it.path()));
        } else if let Ok(about) = fs::metadata(&path) {
            found.insert(path, (about.modified().ok(), about.len()));
        }
    }
    found
}

/// Has the app save and quit, as it does when nobody holds the other end of its input.
fn close(mut app: Child) {
    drop(app.stdin.take());
    let end = Instant::now() + QUIT;
    while matches!(app.try_wait(), Ok(None)) {
        if Instant::now() > end {
            eprintln!("The app didn't quit, so it was stopped. What changed in the last second isn't saved.");
            let _ = app.kill();
            let _ = app.wait();
            return;
        }
        thread::sleep(Duration::from_millis(5));
    }
}

fn open(folder: &Path, old: &mut Option<Child>, is_first: bool) -> Result<(), String> {
    let start = Instant::now();
    let program = crate::build(&Project::read(folder)?, false)?;
    let built = start.elapsed();
    // The old one is there until now, also if the new one doesn't build.
    if let Some(old) = old.take() {
        close(old);
    }
    let mut command = Command::new(&program);
    command.env_remove("CHECK").env("RATTLEVIEW_LIVE", if is_first { "first" } else { "again" }).stdin(Stdio::piped());
    // ⌃C ends only this, and then the app saves and quits.
    command.process_group(0);
    *old = Some(command.spawn().map_err(|e| format!("{}: {e}", program.display()))?);
    println!("Built in {:.1} s, and open", built.as_secs_f32());
    Ok(())
}

pub fn live(folder: &str) -> Result<(), String> {
    let folder = Path::new(folder);
    // Nothing to wait for if there is no app here.
    Project::read(folder)?;
    println!("Save a file, and the app is built and opened again, with what it saved. Quit the app to end this.");
    let (mut app, mut seen) = (None, files(folder));
    let mut is_first = true;
    loop {
        match open(folder, &mut app, is_first) {
            Ok(()) => is_first = false,
            Err(message) => eprintln!("error: {message}. {}", if app.is_some() { "The last one that did stays open" } else { "It opens once it does" }),
        }
        // Until something changes.
        loop {
            thread::sleep(LOOK);
            if let Some(status) = app.as_mut().and_then(|app| app.try_wait().ok().flatten()) {
                if status.success() {
                    return Ok(());
                }
                eprintln!("The app stopped: {status}. It opens again when you save a change");
                app = None;
            }
            let mut now = files(folder);
            if now != seen {
                // An editor may write more than one file, or one in parts.
                loop {
                    thread::sleep(LOOK);
                    seen = files(folder);
                    if seen == now {
                        break;
                    }
                    now = seen;
                }
                break;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sees_what_is_saved() {
        let folder = std::env::temp_dir().join(format!("rk-live-{}", std::process::id()));
        fs::create_dir_all(folder.join("src/more")).unwrap();
        fs::create_dir_all(folder.join("target")).unwrap();
        fs::write(folder.join("src/lib.rt"), "a").unwrap();
        let before = files(&folder);
        assert_eq!(before.len(), 1);
        fs::write(folder.join("target/x"), "a").unwrap();
        assert_eq!(files(&folder), before);
        fs::write(folder.join("src/more/a.rt"), "a").unwrap();
        let more = files(&folder);
        assert_ne!(more, before);
        fs::write(folder.join("src/lib.rt"), "ab").unwrap();
        assert_ne!(files(&folder), more);
        fs::remove_dir_all(folder).unwrap();
    }
}

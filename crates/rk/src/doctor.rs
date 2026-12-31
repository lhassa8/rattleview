//! `rk doctor`: what this Mac has of what the kit needs, and how to get the rest.

use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use crate::open_rattle;
use crate::project::CRATES;

/// The Rattle that all of this is tested with.
pub const RATTLE: &str = "3237c1496bb7566637d2bacf51c67d8c984d4e56";
/// What proofs run in. scripts/prove/setup.sh makes it.
pub const IMAGE: &str = "rattle-prove";
const OLDEST_RUST: (u32, u32) = (1, 88);
/// What proving Rattle's own library takes, the first time. Docker says 8.2 of these when it is set to 8 GB.
const FIRST_PROOF_GB: u64 = 8;

/// What a program prints, or none if it fails, isn't there, or takes longer than this: a Docker that
/// is half shut never answers.
pub fn quick(program: &str, args: &[&str], seconds: u64) -> Option<String> {
    let mut child = Command::new(program).args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
    let mut out = child.stdout.take()?;
    let read = thread::spawn(move || {
        let mut text = String::new();
        let _ = out.read_to_string(&mut text);
        text
    });
    let end = Instant::now() + Duration::from_secs(seconds);
    loop {
        match child.try_wait().ok()? {
            Some(status) => return status.success().then(|| read.join().unwrap_or_default().trim().to_string()),
            None if Instant::now() > end => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
            None => thread::sleep(Duration::from_millis(20)),
        }
    }
}

/// The first two numbers of a version such as "rustc 1.96.0 (ac68faa20 2026-05-25)".
fn version(text: &str) -> Option<(u32, u32)> {
    let number = text.split_whitespace().find(|word| word.starts_with(|c: char| c.is_ascii_digit()))?;
    let mut parts = number.split('.').map(|part| part.parse().ok());
    Some((parts.next()??, parts.next().flatten().unwrap_or(0)))
}

/// What Docker says of itself, in time.
pub fn docker() -> Result<(), String> {
    if quick("docker", &["--version"], 10).is_none() {
        return Err("Docker isn't installed, and Rattle's compiler runs in it: https://www.docker.com/products/docker-desktop".into());
    }
    if quick("docker", &["info"], 20).is_none() {
        // What macOS says to a program that a coding agent keeps in.
        let said = quick("sh", &["-c", "docker info 2>&1 || true"], 20).unwrap_or_default();
        if said.contains("not permitted") || said.contains("permission denied") {
            return Err("this command isn't allowed to reach Docker, which may well be running. A coding agent's sandbox does that: run the same command outside of it, and ask the user first if you have to".into());
        }
        return Err("Docker doesn't answer. Open Docker, wait until it says that it's running, and try again. If it is open, quit it and open it again".into());
    }
    Ok(())
}

pub fn doctor() -> Result<(), String> {
    let mut missing = 0;
    let mut say = |needed: bool, name: &str, state: Result<String, String>| match state {
        Ok(is) => println!("  ok       {name}: {is}"),
        Err(why) => {
            println!("  {}  {name}: {why}", if needed { "MISSING" } else { "not yet" });
            missing += u32::from(needed);
        }
    };

    println!("To make and run apps:");
    let macos = quick("sw_vers", &["-productVersion"], 10).unwrap_or_default();
    let is_new = version(&macos).is_some_and(|v| v.0 >= 14);
    say(true, "macOS", if is_new { Ok(macos) } else { Err(format!("this is {macos}, and it takes 14 or later")) });
    say(true, "Xcode's tools", quick("xcode-select", &["-p"], 10).ok_or("get them with `xcode-select --install`".into()));
    let get = "get it from https://rustup.rs, and open a new terminal";
    say(true, "Rust", match (quick("rustc", &["--version"], 20), quick("cargo", &["--version"], 20)) {
        (Some(rust), Some(_)) if version(&rust).is_some_and(|v| v >= OLDEST_RUST) => Ok(rust),
        (Some(rust), Some(_)) => Err(format!("{rust} is too old: run `rustup update`")),
        _ => Err(get.into()),
    });
    say(true, "the kit", kit().map(|()| root().display().to_string()));

    println!("To prove them (rk prove, rk compare):");
    if let Some(checkout) = open_rattle::checkout() {
        say(false, "Open Rattle", open_rattle::commit(&checkout).and_then(|commit| match open_rattle::untested(&commit) {
            Some(untested) => Err(untested),
            None => Ok("its Mac compiler is there, and `rk prove` uses it, as an experiment. The rest still uses Docker".into()),
        }));
    }
    let up = docker();
    let is_up = up.is_ok();
    say(false, "Docker", up.map(|()| "running".into()));
    if is_up {
        // Without the volume, `docker run` would make an empty one.
        let built = has_compiler() && inside("test -x /work/rattle/rattle/build/rattle").is_some();
        say(false, "Rattle's compiler", if built { compiler(inside("git -c safe.directory='*' -C /work/rattle rev-parse HEAD")) } else { Err(NOT_BUILT.into()) });
        if built && !has_made("std.typing") {
            let memory = quick("docker", &["info", "--format", "{{.MemTotal}}"], 20).and_then(|n| n.parse::<u64>().ok()).unwrap_or(0) / 1_000_000_000;
            say(false, "Rattle's library", Err(format!("not proved yet, so proofs of apps count on it. `rk library` proves it, once, in about 16 minutes. That takes {FIRST_PROOF_GB} GB of memory, and Docker has {memory}{}",
                if memory < FIRST_PROOF_GB { ": give it more in Docker's settings under Resources" } else { "" })));
        }
    }

    println!("To give them to others (rk ship):");
    let identities = quick("security", &["find-identity", "-v", "-p", "codesigning"], 20).unwrap_or_default();
    say(false, "Developer ID", if identities.contains("\"Developer ID Application: ") { Ok("there is a certificate".into()) } else { Err("no certificate in the keychain. It takes a paid Apple Developer account".into()) });

    if missing > 0 { Err(format!("{missing} of what every app needs {} missing", if missing == 1 { "is" } else { "are" })) } else { Ok(()) }
}

/// Where Docker keeps the compiler and what was proved. Tests of the setup use another.
pub fn volume() -> String {
    std::env::var("RATTLE_VOLUME").unwrap_or_else(|_| "rattle-build".into())
}

/// What a small script prints in the container.
fn inside(script: &str) -> Option<String> {
    quick("docker", &["run", "--rm", "--network", "none", "-v", &format!("{}:/work:ro", volume()), IMAGE, "bash", "-c", script], 60)
}

/// Whether the proofs have made this file yet.
pub fn has_made(file: &str) -> bool {
    has_compiler() && inside(&format!("test -e /work/prove/{file}")).is_some()
}

/// Whether Docker has the image and the volume that the compiler is in. This looks in its lists, as
/// `docker image inspect` has said "No such image" of one that `docker run` then ran.
pub fn has_compiler() -> bool {
    let lists = |args: &[&str]| quick("docker", args, 20).is_some_and(|found| !found.is_empty());
    lists(&["image", "ls", "-q", IMAGE]) && lists(&["volume", "ls", "-q", "--filter", &format!("name=^{}$", volume())])
}

pub const NOT_BUILT: &str = "Rattle's compiler isn't here yet. `rk setup` explains the choices: download an unofficial build, or make your own";

/// Gets the compiler and the part of Rattle's source that proofs read. The compiler is somebody's unofficial build, so
/// the script asks first, unless the user has said yes with `--download`.
pub fn setup(download: bool) -> Result<(), String> {
    kit()?;
    docker()?;
    let script = Path::new(CRATES).join("../scripts/prove/setup.sh");
    match Command::new("bash").arg(&script).args(download.then_some("--download")).status() {
        Ok(status) if status.success() => Ok(()),
        Ok(status) if status.code() == Some(3) => Err("the compiler wasn't downloaded. To download the unofficial build, run `rk setup --download`. A coding agent should ask the user first".into()),
        Ok(_) => Err("the setup stopped. Running it again is safe".into()),
        Err(e) => Err(format!("{}: {e}", script.display())),
    }
}

fn compiler(commit: Option<String>) -> Result<String, String> {
    match commit {
        Some(commit) if commit == RATTLE => Ok(format!("there, from {}", &RATTLE[..7])),
        Some(commit) => Err(format!("built from {}, but the kit is tested with {}. Proofs may fail that shouldn't", commit.get(..7).unwrap_or("?"), &RATTLE[..7])),
        None => Err("it's there, but doesn't say what it was built from".into()),
    }
}

/// The checkout that `rk` was built from, whose `crates/rk/..` is `CRATES`.
fn root() -> &'static Path {
    Path::new(CRATES).ancestors().nth(3).unwrap_or(Path::new(CRATES))
}

/// `rk` uses the kit where it was built.
pub fn kit() -> Result<(), String> {
    if Path::new(CRATES).join("rattleview-mac/Cargo.toml").exists() {
        return Ok(());
    }
    Err(format!("not in {} any more, where `rk` was built. Go to where it is now, and run `cargo install --path crates/rk`", root().display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_versions() {
        assert_eq!(version("rustc 1.96.0 (ac68faa20 2026-05-25)"), Some((1, 96)));
        assert_eq!((version("27.0.1"), version("14"), version("rustc"), version("")), (Some((27, 0)), Some((14, 0)), None, None));
    }

    #[test]
    fn waits_no_longer_than_it_says() {
        let start = Instant::now();
        assert_eq!(quick("sleep", &["30"], 1), None);
        assert!(start.elapsed() < Duration::from_secs(10));
        assert_eq!(quick("echo", &["yes"], 10).as_deref(), Some("yes"));
        assert_eq!((quick("false", &[], 10), quick("no-such-program", &[], 10)), (None, None));
    }

    #[test]
    fn the_script_and_the_docs_have_the_same_rattle() {
        for file in ["scripts/prove/setup.sh", "scripts/prove/compiler.sh", "docs/PROOFS.md"] {
            let text = std::fs::read_to_string(Path::new(CRATES).join("..").join(file)).unwrap();
            assert!(text.contains(RATTLE), "{file}");
        }
    }
}

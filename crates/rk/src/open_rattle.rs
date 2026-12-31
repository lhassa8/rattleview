//! An experiment: `rk prove` without Docker, with a compiler for the Mac that the user built from Open Rattle's source.
//! Only with OPEN_RATTLE set. The kit neither downloads that compiler nor hands it on.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use crate::doctor;
use crate::project::{CRATES, Project};

/// The commit that this is tested with: the head of Open Rattle's pull request 998.
const TESTED: &str = "67d85a63196b27c8b5d2e5435c4ae0926c0cd3a2";
/// What the proof may do. As in Docker, there is no network, and it can only write what it makes.
const BOX: &str = r#"(version 1) (allow default) (deny network*) (deny file-write*)
(allow file-write* (subpath (param "SHARED")) (subpath (param "OUT")) (literal "/dev/null") (regex #"/xcrun_db"))"#;

/// The checkout that OPEN_RATTLE names, if it's set.
pub fn checkout() -> Option<PathBuf> {
    env::var_os("OPEN_RATTLE").filter(|it| !it.is_empty()).map(PathBuf::from)
}

/// Whether there is a compiler in it, and which commit it is.
pub fn commit(checkout: &Path) -> Result<String, String> {
    for file in ["build/rattle", "build/libantt_facade.dylib", "rattle/bootstrap/macos/prove_macos.py"] {
        if !checkout.join(file).exists() {
            return Err(format!("OPEN_RATTLE is {}, which has no {file}. Build Open Rattle's Mac compiler there first, as docs/PROOFS.md says, or unset OPEN_RATTLE to use Docker", checkout.display()));
        }
    }
    doctor::quick("git", &["-C", &checkout.to_string_lossy(), "rev-parse", "HEAD"], 10).ok_or(format!("{} isn't a git checkout, so there's no telling which version it is", checkout.display()))
}

fn short(commit: &str) -> &str {
    commit.get(..7).unwrap_or(commit)
}

/// What to say of a version that this isn't tested with.
pub fn untested(commit: &str) -> Option<String> {
    (commit != TESTED).then(|| format!("Your copy is at commit {}, and we've only tested {}", short(commit), short(TESTED)))
}

/// What a proof by this compiler relies on, for the user.
pub fn relies_on(commit: &str) -> String {
    let untested = untested(commit).map_or(String::new(), |it| format!("\n{it}."));
    format!(
        "Experimental: this proof is by Open Rattle's Mac compiler (commit {}), a changed version of Anthropic's that is still under review.{untested}\n\
         It relies on Open Rattle's standard library doing what it promises. Three more modules of that library are marked as\n\
         unproved than in Anthropic's: ptr and sync-atomic in core, and os-linux in std.\n\
         To prove the app with Anthropic's compiler in Docker, unset OPEN_RATTLE.",
        short(commit)
    )
}

/// Where what every app needs is kept: about 1 GB.
fn shared() -> Result<PathBuf, String> {
    Ok(PathBuf::from(env::var_os("HOME").ok_or("HOME isn't set")?).join("Library/Caches/rattleview/open-rattle"))
}

pub fn has_started() -> bool {
    shared().is_ok_and(|it| it.join("rattleview.typing.key").exists())
}

/// Runs the proofs, and gives what they say.
pub fn run(project: &Project, checkout: &Path) -> Result<Output, String> {
    let full = |path: &Path| fs::canonicalize(path).map_err(|e| format!("{}: {e}", path.display()));
    let (shared, out) = (shared()?, project.folder.join("target/open-rattle"));
    for folder in [&shared, &out] {
        fs::create_dir_all(folder).map_err(|e| if crate::is_in_sandbox() { ONCE_OUTSIDE.into() } else { format!("{}: {e}", folder.display()) })?;
    }
    let (shared, out) = (full(&shared)?, full(&out)?);
    // A sandbox can't be started inside of another, and that one keeps the proof in already.
    let mut command = if crate::is_in_sandbox() {
        Command::new("/usr/bin/python3")
    } else {
        let mut command = Command::new("/usr/bin/sandbox-exec");
        command.args(["-D", &format!("SHARED={}", shared.display()), "-D", &format!("OUT={}", out.display()), "-p", BOX, "/usr/bin/python3"]);
        command
    };
    command.args(["-I", "-B"]).arg(Path::new(CRATES).join("../scripts/prove/mac.py"));
    command.args([&full(checkout)?, &shared, &full(&project.folder)?, &out]).env("TMPDIR", &out);
    command.output().map_err(|e| format!("the proof can't start: {e}"))
}

pub const ONCE_OUTSIDE: &str = "the first proof with OPEN_RATTLE prepares files in ~/Library/Caches/rattleview, which this sandbox doesn't allow. Run the same command outside of it once. After that it works inside too, until the compiler or the kit changes";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_what_a_proof_relies_on() {
        let text = relies_on(TESTED);
        assert!(text.contains("67d85a6") && text.contains("Three more modules") && !text.contains("only tested"), "{text}");
        assert!(relies_on("0123456789").contains("at commit 0123456, and we've only tested 67d85a6"));
        assert!(fs::read_to_string(Path::new(CRATES).join("../docs/PROOFS.md")).unwrap().contains(TESTED));
    }

    #[test]
    fn needs_a_compiler_that_is_built() {
        let wrong = commit(Path::new("/no/such/folder")).unwrap_err();
        assert!(wrong.contains("has no build/rattle") && wrong.contains("unset OPEN_RATTLE"), "{wrong}");
    }
}

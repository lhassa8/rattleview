//! `rk`: makes, runs, checks and bundles Mac apps written in Rattle.
//!
//! An app is a folder with `rk.toml` and `src/lib.rt`. What cargo needs is
//! made from them in the app's `target/rk`, and is never edited by hand.

mod doctor;
mod examples;
mod project;
mod live;
mod open_rattle;
mod prove;
mod ship;

use std::io::{BufRead, BufReader, IsTerminal, Write};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::{env, fs};

use project::Project;

const USAGE: &str = "\
Mac apps written in Rattle.

  rk new FOLDER      makes a small app to start from
  rk run [FOLDER]    builds the app and opens it
  rk live [FOLDER]   the same, and again each time that you save a file
  rk check [FOLDER]  builds the app and has it check itself (App::checks)
  rk shake [FOLDER [STEPS [SEED]]]
                     uses the app's window at random, and checks that it shows
                     what the app says, and that memory doesn't grow
  rk prove [FOLDER]  proves that nothing in the app can panic, overflow or run
                     forever, and that its invariants hold. Needs Docker, or a
                     Mac compiler that you built and OPEN_RATTLE names
  rk compare [FOLDER [EVENTS [SEED]]]
                     proves it, and sends it the same random events in
                     Rattle's build and in the Mac's: both have to show the same
  rk bundle [FOLDER] makes target/NAME.app, optimized and not signed
  rk ship FOLDER PROFILE
                     bundles it, signs it, has Apple notarize it, and makes
                     a zip that opens on other Macs. PROFILE is the login you
                     gave `xcrun notarytool store-credentials PROFILE`

  rk guide           prints the guide: one app, step by step
  rk reference       prints all that an app can use, on one page
  rk example [NAME]  prints the source of an example, or lists them
  rk setup [--download]
                     gets what `rk prove` and `rk compare` need, once. It asks
                     before it downloads an unofficial build of the compiler.
                     In a script, --download says yes
  rk library         proves Rattle's own library, once, which proofs count on
  rk doctor          says what is missing on this Mac, and how to get it
  rk --version

FOLDER is the current one if you leave it out.
Only `rk prove`, `rk library` and `rk compare` look at contracts. The others just build.";

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let done = match args[..] {
        ["help" | "--help" | "-h"] => {
            println!("{USAGE}");
            Ok(())
        }
        ["version" | "--version" | "-V"] => {
            println!("rk {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        ["guide"] => print(include_str!("../../../docs/GUIDE.md")),
        ["reference"] => print(include_str!("../../../docs/REFERENCE.md")),
        ["example" | "examples"] => print(&examples::list()),
        ["example", name] => examples::source(name).and_then(|source| print(&source)),
        ["doctor"] => doctor::doctor(),
        ["setup"] => doctor::setup(false),
        ["setup", "--download"] => doctor::setup(true),
        ["library"] => prove::library(),
        ["new", folder] => project::new(Path::new(folder)),
        ["run"] => run(".", false),
        ["run", folder] => run(folder, false),
        ["live"] => live::live("."),
        ["live", folder] => live::live(folder),
        ["check"] => run(".", true),
        ["check", folder] => run(folder, true),
        ["shake"] => shake(".", "1000", "1"),
        ["shake", folder] => shake(folder, "1000", "1"),
        ["shake", folder, steps] => shake(folder, steps, "1"),
        ["shake", folder, steps, seed] => shake(folder, steps, seed),
        ["prove"] => prove("."),
        ["prove", folder] => prove(folder),
        ["compare"] => compare(".", "100000", "1"),
        ["compare", folder] => compare(folder, "100000", "1"),
        ["compare", folder, events] => compare(folder, events, "1"),
        ["compare", folder, events, seed] => compare(folder, events, seed),
        ["bundle"] => unsigned("."),
        ["bundle", folder] => unsigned(folder),
        ["ship", folder, profile] => ship(folder, profile),
        _ => {
            if !args.is_empty() {
                eprintln!("error: `rk {}` isn't one of these\n", args.join(" "));
            }
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::FAILURE
        }
    }
}

/// Whether macOS keeps this process in a sandbox, as Codex and others do with what an agent runs. An app that opens a
/// file panel there is ended at once, with status 69.
fn is_in_sandbox() -> bool {
    unsafe extern "C" {
        fn sandbox_check(process: i32, operation: *const std::ffi::c_char, kind: i32, ...) -> i32;
    }
    // SAFETY: asks about this process, and with no operation it reads nothing else.
    unsafe { sandbox_check(std::process::id() as i32, std::ptr::null(), 0) != 0 }
}

/// Prints a page, of which a reader such as `head` may take only a part.
fn print(page: &str) -> Result<(), String> {
    match std::io::stdout().write_all(page.as_bytes()) {
        Err(e) if e.kind() != std::io::ErrorKind::BrokenPipe => Err(e.to_string()),
        _ => Ok(()),
    }
}

fn prove(folder: &str) -> Result<(), String> {
    prove::prove(&Project::read(Path::new(folder))?)
}

fn compare(folder: &str, events: &str, seed: &str) -> Result<(), String> {
    let number = |text: &str| text.parse().ok().filter(|n| *n > 0).ok_or(format!("`{text}` isn't a number above 0"));
    prove::compare(&Project::read(Path::new(folder))?, number(events)?, number(seed)?)
}

fn shake(folder: &str, steps: &str, seed: &str) -> Result<(), String> {
    for number in [steps, seed] {
        number.parse::<u32>().ok().filter(|n| *n > 0).ok_or(format!("`{number}` isn't a number above 0"))?;
    }
    let program = build(&Project::read(Path::new(folder))?, false)?;
    Err(format!("{}: {}", program.display(), Command::new(&program).env("CHECK", "1").env("SHAKE", format!("{steps} {seed}")).exec()))
}

/// Builds the app, and becomes it.
fn run(folder: &str, check: bool) -> Result<(), String> {
    let program = build(&Project::read(Path::new(folder))?, false)?;
    let mut command = Command::new(&program);
    if check {
        command.env("CHECK", if is_in_sandbox() { "sandbox" } else { "1" }).env_remove("SHAKE");
    } else {
        command.env_remove("CHECK");
    }
    Err(format!("{}: {}", program.display(), command.exec()))
}

/// Builds the app, and gives its program.
fn build(project: &Project, release: bool) -> Result<PathBuf, String> {
    Ok(cargo(project, &project.generate()?, release)?.join(project.program()))
}

/// Builds the package in `made`, and gives the folder of its program.
fn cargo(project: &Project, made: &Path, release: bool) -> Result<PathBuf, String> {
    // Several apps may share one, and with it the built kit.
    let target = env::var_os("CARGO_TARGET_DIR").map_or_else(|| project.folder.join("target/build"), PathBuf::from);
    let target = std::path::absolute(target).map_err(|e| e.to_string())?;
    let mut command = Command::new("cargo");
    command.args(["build", "--quiet", "--target-dir"]).arg(&target).current_dir(made).stderr(Stdio::piped());
    if release {
        command.arg("--release").env("MACOSX_DEPLOYMENT_TARGET", project::OLDEST_MACOS);
    }
    if std::io::stderr().is_terminal() {
        command.env("CARGO_TERM_COLOR", "always");
    }
    let mut cargo = command.spawn().map_err(|e| format!("cargo: {e}. `rk doctor` says how to get Rust"))?;
    for line in BufReader::new(cargo.stderr.take().expect("piped")).split(b'\n') {
        let line = line.map_err(|e| e.to_string())?;
        eprintln!("{}", project.in_source(&String::from_utf8_lossy(&line)));
    }
    if !cargo.wait().map_err(|e| e.to_string())?.success() {
        return Err("the app doesn't build".into());
    }
    Ok(target.join(if release { "release" } else { "debug" }))
}

fn unsigned(folder: &str) -> Result<(), String> {
    println!("{}", bundle(&Project::read(Path::new(folder))?)?.display());
    println!("Not signed or notarized: another Mac will refuse to open it.");
    Ok(())
}

fn ship(folder: &str, profile: &str) -> Result<(), String> {
    let project = Project::read(Path::new(folder))?;
    let zip = ship::ship(&bundle(&project)?, &project.name, &project.version, profile)?;
    println!("{}", zip.display());
    Ok(())
}

/// Makes the app's bundle, and gives its folder.
fn bundle(project: &Project) -> Result<PathBuf, String> {
    let program = build(project, true)?;
    let app = project.folder.join("target").join(format!("{}.app", project.name));
    let contents = app.join("Contents");
    let at = |path: &Path, e: std::io::Error| format!("{}: {e}", path.display());
    if app.exists() {
        // An earlier bundle of ours; anything else has no Info.plist.
        if !contents.join("Info.plist").exists() {
            return Err(format!("{} is there, and isn't a bundle", app.display()));
        }
        fs::remove_dir_all(&app).map_err(|e| at(&app, e))?;
    }
    for folder in ["MacOS", "Resources"] {
        fs::create_dir_all(contents.join(folder)).map_err(|e| at(&app, e))?;
    }
    fs::copy(&program, contents.join("MacOS").join(&project.name)).map_err(|e| at(&program, e))?;
    let pictures = project.pictures()?;
    if pictures.is_dir() {
        let to = contents.join("Resources/pictures");
        fs::create_dir_all(&to).map_err(|e| at(&to, e))?;
        for file in fs::read_dir(&pictures).map_err(|e| at(&pictures, e))? {
            let file = file.map_err(|e| at(&pictures, e))?.path();
            // Just its files: a name never leads into a folder.
            if let Some(name) = file.file_name().filter(|n| file.is_file() && !n.to_string_lossy().starts_with('.')) {
                fs::copy(&file, to.join(name)).map_err(|e| at(&file, e))?;
            }
        }
    }
    let icon = project.folder.join("icon.icns");
    if icon.exists() {
        fs::copy(&icon, contents.join("Resources/icon.icns")).map_err(|e| at(&icon, e))?;
    }
    fs::write(contents.join("Info.plist"), project.info(icon.exists())).map_err(|e| at(&app, e))?;
    Ok(app)
}

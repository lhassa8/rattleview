//! `rk`: makes, runs, checks and bundles Mac apps written in Rattle.
//!
//! An app is a folder with `rk.toml` and `src/lib.rt`. What cargo needs is
//! made from them in the app's `target/rk`, and is never edited by hand.

mod project;
mod ship;

use std::io::{BufRead, BufReader, IsTerminal};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::{env, fs};

use project::Project;

const USAGE: &str = "\
Mac apps written in Rattle.

  rk new FOLDER      makes a small app to start from
  rk run [FOLDER]    builds the app and opens it
  rk check [FOLDER]  builds the app and has it check itself (App::checks)
  rk bundle [FOLDER] makes target/NAME.app, optimized and not signed
  rk ship FOLDER PROFILE
                     bundles it, signs it, has Apple notarise it, and makes
                     a zip that opens on other Macs. PROFILE is the login you
                     gave `xcrun notarytool store-credentials PROFILE`

FOLDER is the current one if you leave it out.
A build says nothing about proofs: contracts aren't checked yet.";

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let done = match args[..] {
        ["new", folder] => project::new(Path::new(folder)),
        ["run"] => run(".", false),
        ["run", folder] => run(folder, false),
        ["check"] => run(".", true),
        ["check", folder] => run(folder, true),
        ["bundle"] => unsigned("."),
        ["bundle", folder] => unsigned(folder),
        ["ship", folder, profile] => ship(folder, profile),
        _ => {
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

/// Builds the app, and becomes it.
fn run(folder: &str, check: bool) -> Result<(), String> {
    let program = build(&Project::read(Path::new(folder))?, false)?;
    let mut command = Command::new(&program);
    if check {
        command.env("CHECK", "1");
    } else {
        command.env_remove("CHECK");
    }
    Err(format!("{}: {}", program.display(), command.exec()))
}

/// Builds the app, and gives its program.
fn build(project: &Project, release: bool) -> Result<PathBuf, String> {
    let made = project.generate()?;
    // Several apps may share one, and with it the built kit.
    let target = env::var_os("CARGO_TARGET_DIR").map_or_else(|| project.folder.join("target/build"), PathBuf::from);
    let target = std::path::absolute(target).map_err(|e| e.to_string())?;
    let mut command = Command::new("cargo");
    command.args(["build", "--quiet", "--target-dir"]).arg(&target).current_dir(&made).stderr(Stdio::piped());
    if release {
        command.arg("--release").env("MACOSX_DEPLOYMENT_TARGET", project::OLDEST_MACOS);
    }
    if std::io::stderr().is_terminal() {
        command.env("CARGO_TERM_COLOR", "always");
    }
    let mut cargo = command.spawn().map_err(|e| format!("cargo: {e}"))?;
    for line in BufReader::new(cargo.stderr.take().expect("piped")).split(b'\n') {
        let line = line.map_err(|e| e.to_string())?;
        eprintln!("{}", project.in_source(&String::from_utf8_lossy(&line)));
    }
    if !cargo.wait().map_err(|e| e.to_string())?.success() {
        return Err("the app doesn't build".into());
    }
    Ok(target.join(if release { "release" } else { "debug" }).join(project.program()))
}

fn unsigned(folder: &str) -> Result<(), String> {
    println!("{}", bundle(&Project::read(Path::new(folder))?)?.display());
    println!("Not signed or notarised: another Mac will refuse to open it.");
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
    let icon = project.folder.join("icon.icns");
    if icon.exists() {
        fs::copy(&icon, contents.join("Resources/icon.icns")).map_err(|e| at(&icon, e))?;
    }
    fs::write(contents.join("Info.plist"), project.info(icon.exists())).map_err(|e| at(&app, e))?;
    Ok(app)
}

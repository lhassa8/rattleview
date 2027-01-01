//! `rk prove` and `rk compare`: what needs Rattle's own compiler, which runs in Docker. `open_rattle` has another way.

use std::fs::{self, File};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::thread;

use rattle_erase::build::write_if_changed;

use crate::doctor;
use crate::open_rattle;
use crate::project::{CRATES, Project};

/// Where the container has the app's files.
const INSIDE: &str = "myapp.crate/";

/// The command that runs a program in the container that has the compiler.
fn container(folder: Option<&Path>, made: Option<&Path>) -> Result<Command, String> {
    doctor::docker()?;
    if !doctor::has_compiler() {
        return Err(doctor::NOT_BUILT.into());
    }
    let full = |path: &Path| fs::canonicalize(path).map(|p| p.display().to_string()).map_err(|e| format!("{}: {e}", path.display()));
    let mut command = Command::new("docker");
    // Neither the compiler nor what it reads needs a network, so there is none.
    command.args(["run", "--rm", "--init", "--network", "none", "-v", &format!("{}:/work", doctor::volume())]);
    command.args(["-v", &format!("{}:/repo:ro", full(&Path::new(CRATES).join(".."))?)]);
    if let Some(folder) = folder {
        command.args(["-v", &format!("{}:/app:ro", full(folder)?)]);
    }
    if let Some(made) = made {
        command.args(["-v", &format!("{}:/made:ro", full(made)?)]);
    }
    let compiler = "/work/rattle/rattle";
    for (name, value) in [("REPO", "/repo"), ("OUT", "/work/prove"), ("CHECKOUT", compiler), ("RATTLE", &format!("{compiler}/build/rattle"))] {
        command.args(["-e", &format!("{name}={value}")]);
    }
    command.arg(doctor::IMAGE);
    Ok(command)
}

/// Runs one of the kit's scripts there. Without the trap, ⌃C would leave it running where nobody sees it.
fn script(command: &mut Command, name: &str) {
    command.args(["bash", "-c", r#"trap 'kill -9 -1' INT TERM; "$@" & wait $!"#, "-", "bash"]).arg(format!("/repo/scripts/prove/{name}"));
}

/// Runs the proofs, and with `made` also builds the program for [`compare`]. Whether Rattle's own library is
/// proved too: if not, the app's proof counts on it.
fn proofs(project: &Project, made: Option<&Path>) -> Result<bool, String> {
    let mut command = container(Some(&project.folder), made)?;
    script(&mut command, "one.sh");
    judge(project, command.arg(project.program()).output().map_err(|e| format!("docker: {e}"))?)
}

/// What the proofs' output means, for the user. The same as from [`proofs`].
fn judge(project: &Project, Output { status, stdout, stderr }: Output) -> Result<bool, String> {
    let log = project.folder.join("target/prove.log");
    let said = String::from_utf8_lossy(&stdout).into_owned() + &String::from_utf8_lossy(&stderr);
    write_if_changed(&log, &said)?;
    if status.success() {
        return Ok(!said.lines().any(|line| line == "PROVED EARLY"));
    }
    if said.lines().any(|line| line == "LIBRARY BUSY") {
        return Err("Rattle's library is being proved just now, which takes nearly all of Docker's memory. Try again when `rk library` is done".into());
    }
    if crate::is_in_sandbox() && said.lines().any(|line| line == "ONCE OUTSIDE") {
        return Err(open_rattle::ONCE_OUTSIDE.into());
    }
    if said.lines().any(|line| line == "LIBRARY NEEDED") {
        return Err("this needs Rattle's own library proved. Run `rk library` first, once, which takes about 16 minutes".into());
    }
    let problems = problems(&said, &|file| fs::read_to_string(project.folder.join(file)).unwrap_or_default());
    if problems.is_empty() {
        let end: Vec<&str> = said.lines().rev().take(20).collect();
        return Err(format!("the proof stopped:\n{}\nAll of it: {}", end.into_iter().rev().collect::<Vec<_>>().join("\n"), log.display()));
    }
    for problem in &problems {
        eprintln!("{}\n", problem.replace("src/", &format!("{}/src/", project.folder.display())));
    }
    let places = if problems.len() == 1 { "1 place".into() } else { format!("{} places", problems.len()) };
    Err(format!("not proved: {places} to look at. All that Rattle says is in {}", log.display()))
}

/// Refuses an app that brings in foreign code. Rattle takes a foreign function's contract on trust, and says so only
/// in a verdict, which neither an early proof nor Open Rattle's route has. A false one would prove anything.
fn no_foreign_code(project: &Project) -> Result<(), String> {
    fn files(folder: &Path, found: &mut Vec<PathBuf>) {
        for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                files(&path, found);
            } else if path.extension().is_some_and(|kind| kind == "rt" || kind == "rs") {
                found.push(path);
            }
        }
    }
    let mut found = Vec::new();
    files(&project.folder.join("src"), &mut found);
    found.sort();
    for file in found {
        let text = fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
        if let Some(line) = rattle_erase::foreign(&text) {
            let why = format!(
                "{}:{line}: `extern` brings in foreign code, and an app can't have any. A proof takes a foreign function's contract on trust, so nothing that leans on it would be proved. If it's only a word in a text or a comment there, write it another way",
                file.display()
            );
            write_if_changed(&project.folder.join("target/prove.log"), &format!("error: {why}\n"))?;
            return Err(format!("not proved: {why}"));
        }
    }
    Ok(())
}

pub fn prove(project: &Project) -> Result<(), String> {
    no_foreign_code(project)?;
    if let Some(checkout) = open_rattle::checkout() {
        let commit = open_rattle::commit(&checkout)?;
        let time = if open_rattle::has_started() { "about 15 seconds, or 30 for a large app" } else { "about 3 minutes this first time" };
        println!("Proving {} with Open Rattle's Mac compiler, without Docker, which takes {time}", project.name);
        judge(project, open_rattle::run(project, &checkout)?)?;
        println!("PROVED: nothing in {} can panic, overflow or run forever, and its types' invariants always hold.", project.name);
        println!("That is about its source, for any input, as long as there is memory.");
        println!("{}", open_rattle::relies_on(&commit));
        return Ok(());
    }
    println!("Proving {}, which takes {}", project.name, if doctor::has_made("rattleview.typing") { "about half a minute" } else { "about 3 minutes this first time" });
    let is_library_proved = proofs(project, None)?;
    println!("PROVED: nothing in {} can panic, overflow or run forever, and its types' invariants always hold.", project.name);
    println!("That is about its source, for any input, as long as there is memory. `rk compare` tests the Mac's build against it.");
    if !is_library_proved {
        println!("It counts on Rattle's own library doing what it promises, which isn't proved on this Mac yet. `rk library` does that, once, in about 16 minutes.");
    }
    Ok(())
}

/// Proves Rattle's own library, and shows each step as it's done.
pub fn library() -> Result<(), String> {
    println!("Proving Rattle's library, which takes about 16 minutes, once. You can stop it, and go on another time");
    let mut command = container(None, None)?;
    script(&mut command, "library.sh");
    match command.status() {
        Ok(status) if status.success() => Ok(()),
        Ok(_) => Err("Rattle's library isn't proved yet. Run `rk library` again to go on from here".into()),
        Err(e) => Err(format!("docker: {e}")),
    }
}

/// What Rattle can't prove, a paragraph for each. `source` gives a file's text.
fn problems(said: &str, source: &dyn Fn(&str) -> String) -> Vec<String> {
    let mut blocks: Vec<Vec<&str>> = Vec::new();
    for line in said.lines() {
        if line.starts_with("error") {
            blocks.push(Vec::new());
        }
        if line.starts_with("found ") || line.starts_with("FAILED ") {
            // The steps after a failed one only miss its file.
            break;
        }
        if let Some(block) = blocks.last_mut() {
            block.push(line);
        }
    }
    let mut found: Vec<String> = Vec::new();
    for block in &blocks {
        for problem in explain(block, source) {
            if !found.contains(&problem) {
                found.push(problem);
            }
        }
    }
    // As they stand in the file. A loop comes before what may only follow from it.
    let place = |problem: &String| {
        let mut parts = problem.lines().next().unwrap_or_default().splitn(3, ':');
        (parts.next().unwrap_or_default().to_string(), parts.next().and_then(|n| n.parse::<usize>().ok()).unwrap_or(0))
    };
    found.sort_by_key(place);
    found
}

/// `src/lib.rt:3: what is wrong`, and that line.
fn at(file: &str, line: usize, what: &str, source: &dyn Fn(&str) -> String) -> String {
    let text = source(file).lines().nth(line.saturating_sub(1)).unwrap_or_default().trim().to_string();
    format!("{file}:{line}: {what}\n    {text}")
}

/// The app's own methods that aren't total. Rattle then doubts those too that
/// the app leaves to the kit, so only one that is in its source counts.
fn methods(partial: &[&str], source: &dyn Fn(&str) -> String) -> Vec<String> {
    let text = source("src/lib.rt");
    let lines: Vec<&str> = text.lines().collect();
    let place = |name: &str| {
        let start = format!("fn {}(", name.rsplit("::").next().unwrap_or(name));
        lines.iter().position(|line| line.trim_start().trim_start_matches("pub ").starts_with(&start))
    };
    let is_marked = |at: usize| lines[..at].iter().rev().take_while(|l| l.trim_start().starts_with(['#', '/'])).any(|l| l.trim() == "#[total]");
    let own: Vec<String> = partial
        .iter()
        .filter_map(|name| place(name).filter(|&at| !is_marked(at)).map(|line| (name, line + 1)))
        .map(|(name, line)| at("src/lib.rt", line, &format!("`{name}` may run forever or panic: write `#[total]` above it"), source))
        .collect();
    // Never nothing: the proof did fail.
    if own.is_empty() { partial.iter().map(|name| format!("`{name}` may run forever or panic: write `#[total]` above it")).collect() } else { own }
}

fn explain(block: &[&str], source: &dyn Fn(&str) -> String) -> Vec<String> {
    let place = block.iter().find_map(|line| line.trim_start().strip_prefix("--> "));
    let in_app = place.and_then(|p| p.split_once(INSIDE)).map(|(_, p)| p);
    let mut place = in_app.unwrap_or_default().split(':');
    let file = place.next().unwrap_or_default();
    let first: usize = place.next().and_then(|n| n.parse().ok()).unwrap_or(1);

    let partial: Vec<&str> = block.iter().filter_map(|l| l.trim().strip_prefix("the contract of `")?.split_once("` lets it run forever or panic").map(|(name, _)| name)).collect();
    if in_app.is_none() {
        // The program that calls the app's methods, which the user never sees.
        return match partial[..] {
            [] => vec![block.join("\n")],
            _ => methods(&partial, source),
        };
    }
    if !block[0].contains(" has goals that ") {
        // Such as a type's error, which says enough itself.
        let block: Vec<String> = block.iter().map(|line| match line.split_once("--> ") {
            Some((before, path)) if path.contains(INSIDE) => format!("{before}--> {}", path.split_once(INSIDE).map_or(path, |(_, p)| p)),
            _ => line.to_string(),
        }).collect();
        return vec![block.join("\n").trim_end().to_string()];
    }

    let mut found: Vec<String> = Vec::new();
    let goals: Vec<(&str, usize, &str)> = block
        .iter()
        .filter_map(|line| {
            let (name, rest) = line.trim_start().strip_prefix("goal ")?.split_once(", line ")?;
            let (line, needs) = rest.split_once(" : ")?;
            Some((name, line.parse().ok()?, needs))
        })
        .collect();
    let line_of = |start: &str| goals.iter().find(|(name, ..)| name.starts_with(start)).map_or(first, |g| g.1);

    for name in &partial {
        let own = name.rsplit("::").next().unwrap_or(name);
        found.push(at(file, line_of(&format!("{own}-")), &format!("`{name}` may run forever or panic: write `#[total]` above it, or don't call it here"), source));
    }
    for given in block.iter().filter_map(|l| l.trim_start().strip_prefix("given ")) {
        let Some((it, of)) = given.split_once(" : ") else { continue };
        let Some(name) = it.strip_suffix("-measure") else { continue };
        let function = of.strip_suffix(" → ℕ").and_then(|of| of.strip_suffix(&format!("-{it}"))).unwrap_or("FUNCTION");
        found.push(format!(
            "{}\n    Use `for` if you can, which always ends. Or say what gets smaller each time, in proofs/Invariants.antt:\n\n{}",
            at(file, line_of(name), "this loop has to end, and nothing says why it does", source),
            measure(function, name)
        ));
    }
    for (name, line, needs) in &goals {
        let is_partial = partial.iter().any(|p| name.starts_with(&format!("{}-", p.rsplit("::").next().unwrap_or(p))));
        if is_partial || (name.starts_with("loop-") && ["-init", "-preserved", "-smaller", "-settled"].iter().any(|end| name.ends_with(end))) {
            continue;
        }
        let (what, needs) = goal(name, needs);
        found.push(format!("{}\n    {needs}", at(file, *line, &what, source)));
    }
    if found.is_empty() {
        found.push(at(file, first, "Rattle can't prove this function", source));
    }
    found
}

/// What a goal's name and statement mean for the user.
fn goal(name: &str, needs: &str) -> (String, String) {
    if needs.contains("-impl-PartialEq-eq-total_if") {
        return ("`==` on a type of yours may never end".into(), "Put `#![total(derives)]` at the top of src/lib.rt, below its `//!` lines, so that derived code is proved too".into());
    }
    let clean = |text: &str| text.replace("args.", "").replace(".now", "").replace(".old", "");
    let needed = || format!("needs: {}", clean(needs));
    let kinds = [
        ("overflow_add", "this sum could be too large for its type"),
        ("overflow_sub", "this could go below what its type holds"),
        ("overflow_mul", "this product could be too large for its type"),
        ("overflow_neg", "this could be too large for its type"),
        ("overflow_div", "this could be too large for its type"),
        ("overflow_sh", "this shifts by too many bits"),
        ("nonzero_", "this could divide by zero"),
        ("in_bounds", "this index could be past the end"),
        ("cast", "this number may not fit the other type"),
    ];
    if let Some((_, what)) = kinds.iter().find(|(start, _)| name.starts_with(start)) {
        return (what.to_string(), needed());
    }
    if name.starts_with("invariant_of") {
        let of = needs.split_once("-invariant").map_or("this type", |(of, _)| of);
        // A goal that is about what a loop has so far.
        if needs.split_whitespace().any(|word| word.trim_start_matches('(').starts_with("loop-")) {
            let hint = "A loop forgets what held before it. Collect what it finds in a variable of its own, and\n    change the app after the loop.";
            return (format!("the invariant of `{of}` may not hold in this loop"), format!("{hint}\n    {}", needed()));
        }
        return (format!("the invariant of `{of}` may not hold any more after this"), needed());
    }
    let inner = needs.split_once('⟦').and_then(|(_, rest)| rest.split_once('⟧'));
    let called = name.split('-').next().unwrap_or(name).replace("!abort", "!");
    if name.ends_with("-allowed") {
        let when = match inner {
            Some(("⊤", _)) | None => "it must never be reached".to_string(),
            Some((when, rest)) => {
                // Only an app with an allocator of its own can meet that one.
                let when = when.split(" ⊎ specs.vec.InSomeCall").next().unwrap_or(when);
                let of = rest.split_once(" → ").map_or("", |(of, _)| of).trim().trim_end_matches(')');
                clean(&format!("it panics if: {when} {of}")).trim_end().to_string()
            }
        };
        return (format!("`{called}` could panic here"), when);
    }
    if name.contains("-requires") {
        return (format!("what `{called}` requires may not be so here"), needed());
    }
    (format!("Rattle can't prove `{name}`"), needed())
}

/// A start for `proofs/Invariants.antt`.
fn measure(function: &str, name: &str) -> String {
    format!(
        "        from RattleGenerated.Prelude use ThisTarget
        mod invariants ⦃this_target : ThisTarget⦄ where
        from Prim.Native.Nat use ◌-◌
        from Rattle.myapp.crate.given use {function}-given

        abbrev pub {function} {{𝓁}} : {function}-given {{𝓁, _}}
        {function} = record {{
          {name} = λ _. Unit {{0}};
          {name}-measure = λ now. now.END - now.PLACE;
        }}"
    )
}

/// Sends the app the same random events twice, in Rattle's build and in the Mac's, and compares all that
/// the shell would then read.
pub fn compare(project: &Project, events: u64, seed: u64) -> Result<(), String> {
    no_foreign_code(project)?;
    let (generated, made) = (project.generate()?, project.folder.join("target/compare"));
    let program = include_str!("compare.rs").replace("SEED_HERE", &seed.to_string()).replace("EVENTS_HERE", &events.to_string());
    write_if_changed(&made.join("main.rs"), &program)?;
    let (name, version, profiles) = (project.program(), project.package_version()?, crate::project::PROFILES);
    let manifest = format!(
        "[package]\nname = \"compare-{name}\"\nversion = \"{version}\"\nedition = \"2024\"\npublish = false\n\n[[bin]]\nname = \"compare-{name}\"\npath = \"main.rs\"\n\n\
         [dependencies]\nrattleview = {{ path = '{CRATES}/rattleview' }}\nmyapp = {{ package = \"{name}\", path = \"../rk\" }}\n\n{profiles}"
    );
    write_if_changed(&made.join("Cargo.toml"), &manifest)?;
    fs::copy(generated.join("Cargo.lock"), made.join("Cargo.lock")).map_err(|e| format!("Cargo.lock: {e}"))?;

    println!("Proving {}, building it both ways, and sending each {events} events", project.name);
    let texts = [made.join("rattle.txt"), made.join("mac.txt")];
    let print = |command: &mut Command, to: &Path| {
        let file = File::create(to).map_err(|e| format!("{}: {e}", to.display()))?;
        match command.stdout(file).status() {
            Ok(status) if status.success() => Ok(()),
            Ok(status) => Err(format!("a build of the app stopped: {status}")),
            Err(e) => Err(e.to_string()),
        }
    };
    let (rattle, mac) = thread::scope(|scope| {
        let rattle = scope.spawn(|| {
            proofs(project, Some(&made))?;
            print(container(Some(&project.folder), None)?.arg(format!("/work/prove/apps/{name}/compare")), &texts[0])
        });
        let mac = crate::cargo(project, &made, true).and_then(|target| print(&mut Command::new(target.join(format!("compare-{name}"))), &texts[1]));
        (rattle.join().unwrap_or_else(|_| Err("the proof's thread stopped".into())), mac)
    });
    rattle?;
    mac?;
    let size = first_difference(&texts, events)?;
    for text in &texts {
        let _ = fs::remove_file(text);
    }
    println!("SAME: {events} random events, and {} MB of what the two builds of {} then show", size / 1_000_000, project.name);
    Ok(())
}

/// How long both texts are, if they are the same and whole.
fn first_difference(texts: &[PathBuf; 2], events: u64) -> Result<usize, String> {
    let open = |path: &Path| File::open(path).map(BufReader::new).map_err(|e| format!("{}: {e}", path.display()));
    let (mut a, mut b) = (open(&texts[0])?, open(&texts[1])?);
    let (mut size, mut seen, mut event, mut last) = (0, 0, String::new(), String::new());
    loop {
        let (mut one, mut other) = (String::new(), String::new());
        a.read_line(&mut one).and_then(|_| b.read_line(&mut other)).map_err(|e| e.to_string())?;
        if one != other {
            let short = |line: &str| line.chars().take(600).collect::<String>();
            return Err(format!(
                "the two builds differ after this event:\n  {event}  Rattle's: {}\n  the Mac's: {}\nAll of both is in {}",
                short(&one),
                short(&other),
                texts[0].parent().unwrap_or(Path::new("")).display()
            ));
        }
        if one.is_empty() {
            break;
        }
        if one.starts_with("event ") {
            seen += 1;
            event.clone_from(&one);
        }
        size += one.len();
        last = one;
    }
    if seen != events || last != format!("done {events} \n") {
        return Err(format!("both builds stopped after {seen} events of {events}"));
    }
    Ok(size)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAID: &str = "  myapp.rti: 0 s
error: `sub` has goals that its tactic doesn't prove
  --> /work/prove/apps/bad/myapp.crate/src/lib.rt:2:1
   |
    goal overflow_sub-result, line 2 : args.b ≤ args.a
    if a goal is false, fix the code, its contract or an invariant
error: `calls` has goals that its tactic doesn't prove
  --> /work/prove/apps/bad/myapp.crate/src/lib.rt:3:1
    goal partial-ends, line 3 : (calls-total_if this-call args.n) → (partial-total_if this-call args.n)
    goal remove-allowed, line 3 : (⟦length self.old ≤ index⟧ where self = args.a, index = 3) → (removes-panics_only_if this-call args.a)
    the contract of `partial` lets it run forever or panic
error: `counts` has goals that proofs/ doesn't answer
  --> /work/prove/apps/bad/myapp.crate/src/lib.rt:4:1
    given loop-i : counts-loop-i → Type κ
    given loop-i-measure : counts-loop-i-measure → ℕ
    goal loop-i-init, line 4 : counts.loop-i { }
found 3 errors
FAILED myapp.theorem after 5 s
error: can't read /work/prove/apps/bad/myapp.theorem: No such file or directory (os error 2)
";

    #[test]
    fn says_what_is_wrong_and_where() {
        let found = problems(SAID, &|_| "one\ntwo\nthree\nwhile four\n".into());
        assert_eq!(found.len(), 4, "{found:#?}");
        assert_eq!(found[0], "src/lib.rt:2: this could go below what its type holds\n    two\n    needs: b ≤ a");
        assert!(found[1].starts_with("src/lib.rt:3: `partial` may run forever or panic"), "{}", found[1]);
        assert_eq!(found[2], "src/lib.rt:3: `remove` could panic here\n    three\n    it panics if: length self ≤ index where self = a, index = 3");
        assert!(found[3].starts_with("src/lib.rt:4: this loop has to end") && found[3].contains("counts-given"), "{}", found[3]);
    }

    #[test]
    fn says_what_to_do_about_a_loop() {
        let (what, needs) = goal("invariant_of-self", "Shelf-invariant-as-written loop-line.self");
        assert!(what.contains("`Shelf` may not hold in this loop") && needs.starts_with("A loop forgets"), "{what} {needs}");
        assert!(!goal("invariant_of-self", "Shelf-invariant-as-written args.self").1.contains("loop"));
    }

    #[test]
    fn says_what_to_do_about_equality() {
        let (what, needs) = goal("vec!eq-then-not-is_empty-ends", "(impl-App-for-Greeter-view-total_if this-call self) → (Mood-impl-PartialEq-eq-total_if this-call)");
        assert!(what.contains("==") && needs.contains("#![total(derives)]"), "{what} {needs}");
    }

    #[test]
    fn names_a_method_that_isnt_total() {
        let said = "error: `main` has goals that its tactic doesn't prove\n --> /work/prove/apps/x/uses.crate/src/main.rt:8:1\n    the contract of `Counter::update` lets it run forever or panic\n";
        assert_eq!(problems(said, &|_| String::new()), ["`Counter::update` may run forever or panic: write `#[total]` above it"]);
        let said = said.to_string() + "    the contract of `Counter::cell` lets it run forever or panic\n    the contract of `Counter::new` lets it run forever or panic\n";
        let text = "impl App for Counter {\n    #[total]\n    fn new() -> Counter {\n    }\n\n    fn update(&mut self, event: Event) {\n";
        let found = problems(&said, &|_| text.into());
        assert_eq!(found, ["src/lib.rt:6: `Counter::update` may run forever or panic: write `#[total]` above it\n    fn update(&mut self, event: Event) {"]);
    }

    #[test]
    fn finds_the_first_difference() {
        let folder = std::env::temp_dir().join(format!("rk-compare-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let texts = [folder.join("a"), folder.join("b")];
        let compare = |a: &str, b: &str| {
            fs::write(&texts[0], a).unwrap();
            fs::write(&texts[1], b).unwrap();
            first_difference(&texts, 1)
        };
        assert_eq!(compare("event 1 \nview \ndone 1 \n", "event 1 \nview \ndone 1 \n"), Ok(23));
        assert!(compare("event 1 \nview \ndone 1 \n", "event 1 \nviews \ndone 1 \n").unwrap_err().contains("event 1"));
        assert!(compare("event 1 \n", "event 1 \n").is_err());
        assert!(compare("event 1 \n", "").is_err());
        fs::remove_dir_all(folder).unwrap();
    }
}

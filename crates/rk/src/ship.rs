//! `rk ship`: signs a bundle, has Apple notarise it, and makes the zip that others can open.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::{env, fs};

/// Runs a tool, and gives what it printed.
fn tool(program: &str, args: &[&str]) -> Result<String, String> {
    let done = Command::new(program).args(args).output().map_err(|e| format!("{program}: {e}"))?;
    let printed = String::from_utf8_lossy(&done.stdout).into_owned();
    if done.status.success() {
        return Ok(printed);
    }
    Err(format!("{program} {}: {}\n{printed}{}", args.first().unwrap_or(&""), done.status, String::from_utf8_lossy(&done.stderr)))
}

/// The Developer ID certificates in what `security find-identity` prints, by their hashes.
fn identities(printed: &str) -> Vec<(&str, &str)> {
    let mut found: Vec<(&str, &str)> = Vec::new();
    for line in printed.lines() {
        let Some((before, name)) = line.split_once('"') else { continue };
        let (Some(hash), Some(name)) = (before.split_whitespace().last(), name.strip_suffix('"')) else { continue };
        if name.starts_with("Developer ID Application: ") && !found.iter().any(|(other, _)| *other == hash) {
            found.push((hash, name));
        }
    }
    found
}

/// A text value in notarytool's answer, which is one flat JSON object.
fn value<'a>(json: &'a str, key: &str) -> Option<&'a str> {
    let (_, after) = json.split_once(&format!("\"{key}\""))?;
    after.trim_start().strip_prefix(':')?.trim_start().strip_prefix('"')?.split('"').next()
}

fn zip(app: &str, to: &Path) -> Result<(), String> {
    if to.exists() {
        fs::remove_file(to).map_err(|e| format!("{}: {e}", to.display()))?;
    }
    tool("ditto", &["-c", "-k", "--keepParent", app, &to.to_string_lossy()]).map(|_| ())
}

/// `app` is a bundle that was just made. `profile` names the login that
/// `xcrun notarytool store-credentials` keeps in the keychain; `rk` never sees it.
pub fn ship(app: &Path, program: &str, version: &str, profile: &str) -> Result<PathBuf, String> {
    let printed = tool("security", &["find-identity", "-v", "-p", "codesigning"])?;
    let wanted = env::var("RK_IDENTITY").ok();
    let mut found = identities(&printed);
    if let Some(wanted) = &wanted {
        found.retain(|(hash, name)| hash == wanted || name == wanted);
    }
    let (hash, name) = match found[..] {
        [one] => one,
        [] => return Err("no such Developer ID Application certificate in the keychain".into()),
        _ => return Err("several Developer ID Application certificates: put one's hash in RK_IDENTITY".into()),
    };

    let bundle = app.to_string_lossy();
    println!("Signing as {name}");
    tool("codesign", &["--force", "--options", "runtime", "--timestamp", "--sign", hash, &bundle])?;
    tool("codesign", &["--verify", "--strict", &bundle])?;
    // The hardened runtime forbids some things, so the app checks itself again before anyone gets it.
    let checked = Command::new(app.join("Contents/MacOS").join(program)).env("CHECK", "1").output().map_err(|e| e.to_string())?;
    if !checked.status.success() {
        return Err(format!("the signed app's checks fail, so it wasn't sent:\n{}", String::from_utf8_lossy(&checked.stdout)));
    }

    let zipped = app.with_file_name(format!("{program} {version}.zip"));
    zip(&bundle, &zipped)?;
    println!("Sending it to Apple, which mostly takes some minutes");
    let sent = tool("xcrun", &["notarytool", "submit", &zipped.to_string_lossy(), "--keychain-profile", profile, "--wait", "--output-format", "json"]);
    let answer = sent.and_then(|json| match (value(&json, "status"), value(&json, "id")) {
        (Some("Accepted"), _) => Ok(()),
        (status, id) => Err(format!(
            "Apple says {}. Why: xcrun notarytool log {} --keychain-profile {profile}",
            status.unwrap_or("nothing"),
            id.unwrap_or("ID")
        )),
    });
    if let Err(message) = answer {
        // It looks like the finished one, and isn't.
        let _ = fs::remove_file(&zipped);
        return Err(message);
    }

    // So that it also opens on a Mac that is offline.
    tool("xcrun", &["stapler", "staple", &bundle])?;
    tool("spctl", &["--assess", "--type", "execute", &bundle])?;
    zip(&bundle, &zipped)?;
    Ok(zipped)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_right_certificate() {
        let printed = "  1) AA \"Apple Distribution: A (T)\"\n  2) BB \"Developer ID Application: A (T)\"\n  3) BB \"Developer ID Application: A (T)\"\n     3 valid identities found\n";
        assert_eq!(identities(printed), [("BB", "Developer ID Application: A (T)")]);
        assert!(identities("     0 valid identities found\n").is_empty());
    }

    #[test]
    fn reads_apples_answer() {
        let json = "{\"id\": \"12-ab\",\"message\":\"Processing complete\", \"status\" : \"Invalid\"}";
        assert_eq!((value(json, "status"), value(json, "id"), value(json, "none")), (Some("Invalid"), Some("12-ab"), None));
    }
}

//! Checks that a finished build works: `--self-test` (the build loads its window, web
//! files, icon and file code) and `--check` (the window's commands driven over stdin and
//! stdout by scripts/check_e2e.py). Neither writes beside the app or goes online.

use std::io::{BufRead, Write};
use std::path::Path;

use crate::gedcom;
use crate::session::{self, Session};

const SAMPLE_7: &str = include_str!("../tests/fixtures/family.ged");
const SAMPLE_551: &[u8] = include_bytes!("../tests/fixtures/family-551.ged");

/// Prints a line. Never fails, because a windowed Windows build may have no stdout.
pub fn say(line: &str) {
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{line}");
    let _ = out.flush();
}

/// The file checks of the self-test: read, convert, save and export the bundled sample
/// trees in `dir`. Returns what failed; empty when everything worked.
pub fn file_checks(dir: &Path) -> Vec<String> {
    let mut problems = Vec::new();
    let mut fail = |what: String| problems.push(what);

    match gedcom::read(SAMPLE_7.as_bytes()) {
        Ok(opened) => {
            if opened.upgrade.is_some() {
                fail("GEDCOM 7 sample was converted, but should open as it is".into());
            }
            if opened.doc.to_text() != SAMPLE_7 {
                fail("GEDCOM 7 sample doesn't write back unchanged".into());
            }
            let people = opened.doc.people().len();
            let saved = dir.join("self-test.ged");
            match gedcom::save(&opened.doc, &saved).map_err(|e| e.to_string()) {
                Ok(()) => match gedcom::load(&saved) {
                    Ok(back) if back.doc.people().len() == people => {}
                    Ok(_) => {
                        fail("saved sample reads back with a different number of people".into())
                    }
                    Err(e) => fail(format!("saved sample doesn't read back: {e}")),
                },
                Err(e) => fail(format!("can't save the sample: {e}")),
            }
            let exported = dir.join("self-test-551.ged");
            match gedcom::export_551(&opened.doc, &exported, crate::VERSION) {
                Ok(_) => match gedcom::load(&exported) {
                    Ok(back) if back.doc.people().len() == people => {}
                    Ok(_) => {
                        fail("5.5.1 export reads back with a different number of people".into())
                    }
                    Err(e) => fail(format!("5.5.1 export doesn't read back: {e}")),
                },
                Err(e) => fail(format!("can't export the sample to 5.5.1: {e}")),
            }
        }
        Err(e) => fail(format!("can't read the GEDCOM 7 sample: {e}")),
    }

    match gedcom::read(SAMPLE_551) {
        Ok(opened) if opened.upgrade.is_none() => {
            fail("GEDCOM 5.5.1 sample wasn't converted".into())
        }
        Ok(opened) => {
            let issues = opened.doc.check();
            if !issues.is_empty() {
                fail(format!(
                    "converted 5.5.1 sample has link issues: {issues:?}"
                ));
            }
        }
        Err(e) => fail(format!("can't read the GEDCOM 5.5.1 sample: {e}")),
    }
    problems
}

/// The checks that need the built app: the bundled web files and icon.
pub fn app_checks<R: tauri::Runtime>(app: &tauri::AppHandle<R>) -> Vec<String> {
    let mut problems = Vec::new();
    if app.default_window_icon().is_none() {
        problems.push("app icon is missing".into());
    }
    let assets = app.asset_resolver();
    for file in ["index.html", "favicon.png"] {
        if assets.get(file.into()).is_none() {
            problems.push(format!("bundled web file {file} is missing"));
        }
    }
    problems
}

/// `--check`: reads one command per line on stdin, as JSON {"cmd": "tree_open",
/// "args": {"path": "…"}}, runs it like the window would, and writes one JSON line back:
/// {"ok": <reply>} or {"error": "<message>"}. Ends at the end of stdin.
pub fn check_mode() -> i32 {
    say(&format!(
        "{{\"ready\":\"{} v{}\"}}",
        crate::APP_NAME,
        crate::VERSION
    ));
    let mut session = Session::default();
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { return 1 };
        if line.trim().is_empty() {
            continue;
        }
        let reply = match serde_json::from_str::<serde_json::Value>(&line) {
            Ok(msg) => {
                let cmd = msg.get("cmd").and_then(|c| c.as_str()).unwrap_or("");
                let args = msg.get("args").cloned().unwrap_or(serde_json::json!({}));
                match session::dispatch(&mut session, cmd, &args) {
                    Ok(v) => serde_json::json!({ "ok": v }),
                    Err(e) => serde_json::json!({ "error": e }),
                }
            }
            Err(e) => serde_json::json!({ "error": format!("Not a JSON command: {e}") }),
        };
        say(&reply.to_string());
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn self_test_file_checks_pass_from_source() {
        let dir = std::env::temp_dir().join(format!("heritara-selftest-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let problems = file_checks(&dir);
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(problems.is_empty(), "{problems:?}");
    }

    #[test]
    fn dispatch_runs_window_commands() {
        let mut s = Session::default();
        session::dispatch(&mut s, "tree_new", &serde_json::json!({})).unwrap();
        let added = session::dispatch(
            &mut s,
            "person_add",
            &serde_json::json!({"edit": {"given": "Ann", "surname": "Lee", "sex": null,
                "birth": {"date": "", "place": ""}, "death": {"date": "", "place": ""}}}),
        )
        .unwrap();
        assert_eq!(added["id"], "I1");
        assert_eq!(added["snapshot"]["dirty"], true);
        let undone = session::dispatch(&mut s, "tree_undo", &serde_json::json!({})).unwrap();
        assert_eq!(undone["people"].as_array().unwrap().len(), 0);
        assert!(session::dispatch(&mut s, "nope", &serde_json::json!({})).is_err());
        assert!(session::dispatch(&mut s, "person_remove", &serde_json::json!({})).is_err());
    }
}

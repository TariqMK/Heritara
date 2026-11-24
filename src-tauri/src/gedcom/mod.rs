//! GEDCOM 7, Heritara's file format: reading and writing tree files on disk.
//! Files are read as UTF-8 and saved safely (a temporary file, then a rename).

pub mod date;
pub mod node;
pub mod tree;

use std::fmt;
use std::fs;
use std::io::Write;
use std::path::Path;

pub use tree::{Document, EditError, Event, Family, Person, PersonEdit, Sex};

/// Why a tree file could not be opened or saved, written for the user.
#[derive(Debug)]
pub enum FileError {
    Io(std::io::Error),
    NotUtf8,
    Parse(node::ParseError),
}

impl fmt::Display for FileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FileError::Io(e) => write!(f, "{e}"),
            FileError::NotUtf8 => write!(
                f,
                "This file isn't UTF-8 text. It may be an older GEDCOM file (ANSEL or ANSI). Save it as UTF-8 in the app that made it, then open it again."
            ),
            FileError::Parse(e) => write!(f, "This isn't a GEDCOM file Heritara can read ({e})."),
        }
    }
}

impl std::error::Error for FileError {}

impl From<std::io::Error> for FileError {
    fn from(e: std::io::Error) -> Self {
        FileError::Io(e)
    }
}

pub fn load(path: &Path) -> Result<Document, FileError> {
    let bytes = fs::read(path)?;
    let text = String::from_utf8(bytes).map_err(|_| FileError::NotUtf8)?;
    Document::from_text(&text).map_err(FileError::Parse)
}

/// Saves the tree. Writes a temporary file next to the target first, then renames it,
/// so a crash or full disk never leaves a half-written tree.
pub fn save(doc: &Document, path: &Path) -> Result<(), FileError> {
    let dir = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "tree.ged".into());
    let temp = dir.join(format!(".{name}.saving"));
    let result = (|| {
        let mut file = fs::File::create(&temp)?;
        file.write_all(doc.to_text().as_bytes())?;
        file.sync_all()?;
        fs::rename(&temp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result.map_err(FileError::Io)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("heritara-gedcom-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn save_then_load_gives_the_same_tree() {
        let dir = temp_dir("roundtrip");
        let path = dir.join("Penrose family.ged");
        let mut doc = Document::new("0.0.0-dev");
        doc.add_person(&PersonEdit {
            given: "Zoë".into(),
            surname: "Ó Briain".into(),
            ..Default::default()
        });
        save(&doc, &path).unwrap();
        assert_eq!(load(&path).unwrap(), doc);
        let names: Vec<_> = fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(names.len(), 1, "no temporary file left behind: {names:?}");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn save_replaces_an_existing_file() {
        let dir = temp_dir("replace");
        let path = dir.join("tree.ged");
        fs::write(&path, "old").unwrap();
        save(&Document::new("1.0.0"), &path).unwrap();
        assert!(fs::read_to_string(&path).unwrap().starts_with("0 HEAD\n"));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn non_utf8_file_gets_a_clear_message() {
        let dir = temp_dir("ansel");
        let path = dir.join("old.ged");
        fs::write(&path, b"0 HEAD\n1 NOTE caf\xe9\n0 TRLR\n").unwrap();
        let e = load(&path).unwrap_err();
        assert!(matches!(e, FileError::NotUtf8));
        assert!(e.to_string().contains("UTF-8"));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn missing_file_reports_the_os_error() {
        assert!(matches!(
            load(Path::new("/no/such/tree.ged")),
            Err(FileError::Io(_))
        ));
    }
}

/// Checks other people's GEDCOM 7 files without adding them to the project:
/// HERITARA_GEDCOM_DIR=/path/to/folder cargo test external_files -- --nocapture
/// Every .ged file in the folder must load and write back with the same lines.
#[cfg(test)]
mod external {
    use super::*;

    /// Lines as GEDCOM 7 defines them: any line ending, no byte order mark, no blank lines.
    fn normalise(text: &str) -> Vec<String> {
        text.trim_start_matches('\u{feff}')
            .replace("\r\n", "\n")
            .replace('\r', "\n")
            .lines()
            .filter(|l| !l.trim().is_empty())
            .map(str::to_string)
            .collect()
    }

    #[test]
    fn external_files() {
        let Ok(dir) = std::env::var("HERITARA_GEDCOM_DIR") else {
            return;
        };
        let mut failures = Vec::new();
        let mut entries: Vec<_> = fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect();
        entries.sort();
        for path in entries
            .iter()
            .filter(|p| p.extension().is_some_and(|e| e == "ged"))
        {
            let name = path.file_name().unwrap().to_string_lossy();
            let original = fs::read_to_string(path).unwrap();
            match Document::from_text(&original) {
                Err(e) => failures.push(format!("{name}: could not read: {e}")),
                Ok(doc) => {
                    let (a, b) = (normalise(&original), normalise(&doc.to_text()));
                    match a.iter().zip(&b).position(|(x, y)| x != y) {
                        Some(i) => failures.push(format!(
                            "{name}: line {} differs\n  was: {:?}\n  now: {:?}",
                            i + 1,
                            a[i],
                            b[i]
                        )),
                        None if a.len() != b.len() => {
                            failures.push(format!("{name}: {} lines became {}", a.len(), b.len()))
                        }
                        None => println!(
                            "ok  {name}: {} lines, {} people, {} families, {} issues",
                            a.len(),
                            doc.people().len(),
                            doc.families().len(),
                            doc.check().len()
                        ),
                    }
                    for issue in doc.check() {
                        println!("    issue: {issue}");
                    }
                }
            }
        }
        assert!(failures.is_empty(), "\n{}", failures.join("\n"));
    }
}

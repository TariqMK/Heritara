//! GEDCOM 7, Heritara's file format: reading and writing tree files on disk.
//! Older GEDCOM files (5.5, 5.5.1, 5.5.5) in any of their character sets are read and
//! converted to GEDCOM 7 in memory. Files are always saved as GEDCOM 7 in UTF-8, safely
//! (a temporary file, then a rename).

pub mod date;
pub mod downgrade;
pub mod encoding;
pub mod node;
pub mod tree;
pub mod upgrade;

use std::fmt;
use std::fs;
use std::io::Write;
use std::path::Path;

pub use tree::{Document, EditError, Event, Family, Person, PersonEdit, Sex};

/// Why a tree file could not be opened or saved, written for the user.
#[derive(Debug)]
pub enum FileError {
    Io(std::io::Error),
    Parse(node::ParseError),
}

impl fmt::Display for FileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FileError::Io(e) => write!(f, "{e}"),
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

/// A file as opened: the tree, and what was converted if it wasn't GEDCOM 7 in UTF-8.
#[derive(Debug)]
pub struct Opened {
    pub doc: Document,
    pub upgrade: Option<upgrade::Report>,
}

/// Reads a tree file. GEDCOM 7 files are kept exactly as they are. Older versions, and
/// files in another character set, are converted to GEDCOM 7; the file isn't changed.
pub fn load(path: &Path) -> Result<Opened, FileError> {
    read(&fs::read(path)?)
}

pub fn read(bytes: &[u8]) -> Result<Opened, FileError> {
    let decoded = encoding::decode(bytes);
    let mut doc = Document::from_text(&decoded.text).map_err(FileError::Parse)?;
    let utf8 = decoded.encoding == encoding::Encoding::Utf8;
    if doc.is_gedcom7() && utf8 {
        return Ok(Opened { doc, upgrade: None });
    }
    let mut report = upgrade::upgrade(&mut doc);
    if !utf8 {
        report.changes.insert(
            0,
            format!(
                "Text read as {} and saved as UTF-8{}",
                decoded.encoding.name(),
                if decoded.declared.is_none() {
                    " (the file doesn't say which character set it uses, so Heritara chose the most likely one)"
                } else {
                    ""
                }
            ),
        );
    }
    if decoded.text.contains('\u{FFFD}') {
        report.changes.push(
            "Some characters couldn't be read and are shown as \u{FFFD}. Check names with accents."
                .into(),
        );
    }
    Ok(Opened {
        doc,
        upgrade: Some(report),
    })
}

/// Saves the tree as GEDCOM 7.
pub fn save(doc: &Document, path: &Path) -> Result<(), FileError> {
    write_safely(path, doc.to_text().as_bytes())
}

/// Writes a GEDCOM 5.5.1 copy of the tree for apps that can't read GEDCOM 7.
/// Returns what 5.5.1 couldn't hold in a standard field.
pub fn export_551(
    doc: &Document,
    path: &Path,
    app_version: &str,
) -> Result<Vec<String>, FileError> {
    let today = chrono::Local::now()
        .format("%-d %b %Y")
        .to_string()
        .to_uppercase();
    let export = downgrade::to_gedcom_551(doc, app_version, &today);
    write_safely(path, export.text.as_bytes())?;
    Ok(export.notes)
}

/// Writes a temporary file next to the target first, then renames it,
/// so a crash or full disk never leaves a half-written file.
pub fn write_safely(path: &Path, bytes: &[u8]) -> Result<(), FileError> {
    let dir = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "file".into());
    let temp = dir.join(format!(".{name}.saving"));
    let result = (|| {
        let mut file = fs::File::create(&temp)?;
        file.write_all(bytes)?;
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
        let opened = load(&path).unwrap();
        assert_eq!(opened.doc, doc);
        assert!(opened.upgrade.is_none(), "a GEDCOM 7 file isn't converted");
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
    fn ansi_file_is_read_and_converted() {
        let opened = read(b"0 HEAD\n1 GEDC\n2 VERS 5.5.1\n1 CHAR ANSI\n0 @I1@ INDI\n1 NAME Ren\xe9 /Dub\xe9/\n0 TRLR\n").unwrap();
        let report = opened.upgrade.expect("converted");
        assert_eq!(report.from_version, "5.5.1");
        assert!(report.changes[0].contains("ANSI"), "{:?}", report.changes);
        assert_eq!(opened.doc.people()[0].given, "René");
        assert!(opened.doc.is_gedcom7());
        assert!(!opened.doc.to_text().contains("CHAR"));
    }

    #[test]
    fn gedcom7_in_another_character_set_is_converted() {
        let opened =
            read(b"0 HEAD\n1 GEDC\n2 VERS 7.0\n0 @I1@ INDI\n1 NAME G\xf6ran\n0 TRLR\n").unwrap();
        let report = opened
            .upgrade
            .expect("not UTF-8, so it needs saving as a new file");
        assert!(
            report.changes[0].contains("chose the most likely"),
            "{:?}",
            report.changes
        );
    }

    #[test]
    fn missing_file_reports_the_os_error() {
        assert!(matches!(
            load(Path::new("/no/such/tree.ged")),
            Err(FileError::Io(_))
        ));
    }
}

/// Checks other people's GEDCOM files without adding them to the project:
/// HERITARA_GEDCOM_DIR=/path/to/folder cargo test external_files -- --nocapture
/// Every GEDCOM 7 .ged file in the folder must load and write back with the same lines.
/// Every older file must convert to GEDCOM 7 that reads back as the same tree.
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
            let bytes = fs::read(path).unwrap();
            // Older versions: must convert to GEDCOM 7 that reads back the same way.
            match read(&bytes) {
                Err(e) => {
                    failures.push(format!("{name}: could not read: {e}"));
                    continue;
                }
                Ok(Opened {
                    doc,
                    upgrade: Some(report),
                }) => {
                    let text = doc.to_text();
                    match Document::from_text(&text) {
                        Ok(again) if again.is_gedcom7() && again == doc => println!(
                            "ok  {name}: GEDCOM {} converted, {} people, {} families, {} issues\n    {}",
                            report.from_version,
                            doc.people().len(),
                            doc.families().len(),
                            doc.check().len(),
                            report.changes.join("\n    ")
                        ),
                        Ok(_) => {
                            failures.push(format!("{name}: converted file reads back differently"))
                        }
                        Err(e) => {
                            failures.push(format!("{name}: converted file can't be read: {e}"))
                        }
                    }
                    for issue in doc.check() {
                        println!("    issue: {issue}");
                    }
                    continue;
                }
                Ok(_) => {}
            }
            let original = String::from_utf8(bytes).unwrap();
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

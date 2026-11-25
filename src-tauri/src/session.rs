//! The open family tree: its file, unsaved changes and undo history, and the commands
//! the window calls to open, save and edit it. Nothing is written to disk until Save.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use serde::Serialize;
use tauri::State;

use crate::gedcom::{self, Document, Event, Family, Person, PersonEdit};

const UNDO_LIMIT: usize = 100;

#[derive(Default)]
pub struct Session {
    doc: Option<Document>,
    path: Option<PathBuf>,
    /// Increases with every change; compared with `saved_revision` to know if there are unsaved changes.
    revision: u64,
    saved_revision: u64,
    next_revision: u64,
    undo: Vec<(Document, u64, &'static str)>,
    redo: Vec<(Document, u64, &'static str)>,
    notice: Option<String>,
    /// Set while the open tree was converted from an older file and not yet saved.
    upgrade: Option<Upgrade>,
}

/// An older GEDCOM file that was converted to GEDCOM 7 when it was opened.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Upgrade {
    /// The version the file was in, for example "5.5.1".
    from_version: String,
    /// The original file's name. That file is never changed.
    source_name: String,
    /// Where Save suggests the GEDCOM 7 copy goes: beside the original, with a new name.
    suggested_path: String,
    changes: Vec<String>,
}

/// "Penrose.ged" in the same folder becomes "Penrose (GEDCOM 7).ged".
pub fn suggested_path(original: &Path) -> PathBuf {
    let stem = original
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "Family tree".into());
    original.with_file_name(format!("{stem} (GEDCOM 7).ged"))
}

/// Set once the user has chosen Save or Don't Save, so closing goes ahead.
#[derive(Default)]
pub struct QuitConfirmed(pub AtomicBool);

pub type SessionState = Mutex<Session>;

/// Everything the window shows about the open tree.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    open: bool,
    file_name: Option<String>,
    path: Option<String>,
    dirty: bool,
    undo_label: Option<&'static str>,
    redo_label: Option<&'static str>,
    people: Vec<Person>,
    families: Vec<Family>,
    /// A one-time message about the file, for example that it is an older GEDCOM version.
    notice: Option<String>,
    /// Set when the open tree was converted from an older GEDCOM file and not saved yet.
    upgrade: Option<Upgrade>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Added {
    snapshot: Snapshot,
    id: String,
}

impl Session {
    pub fn is_dirty(&self) -> bool {
        self.doc.is_some() && self.revision != self.saved_revision
    }

    fn snapshot(&mut self) -> Snapshot {
        let (people, families) = match &self.doc {
            Some(d) => (d.people(), d.families()),
            None => (Vec::new(), Vec::new()),
        };
        Snapshot {
            open: self.doc.is_some(),
            file_name: self
                .path
                .as_ref()
                .and_then(|p| p.file_name())
                .map(|n| n.to_string_lossy().into_owned()),
            path: self.path.as_ref().map(|p| p.to_string_lossy().into_owned()),
            dirty: self.is_dirty(),
            undo_label: self.undo.last().map(|u| u.2),
            redo_label: self.redo.last().map(|r| r.2),
            people,
            families,
            notice: self.notice.take(),
            upgrade: self.upgrade.clone(),
        }
    }

    fn replace(&mut self, doc: Document, path: Option<PathBuf>, dirty: bool) {
        self.next_revision += 1;
        self.revision = self.next_revision;
        self.saved_revision = if dirty { 0 } else { self.revision };
        self.doc = Some(doc);
        self.path = path;
        self.undo.clear();
        self.redo.clear();
        self.upgrade = None;
    }

    /// Runs one edit with undo support. `label` names it for the Undo command, like "Add Person".
    fn edit<T>(
        &mut self,
        label: &'static str,
        f: impl FnOnce(&mut Document) -> Result<T, gedcom::EditError>,
    ) -> Result<T, String> {
        let doc = self.doc.as_mut().ok_or("No family tree is open.")?;
        let before = doc.clone();
        let result = match f(doc) {
            Ok(r) => r,
            Err(e) => {
                // Put back anything a half-finished edit changed.
                *doc = before;
                return Err(e.to_string());
            }
        };
        self.undo.push((before, self.revision, label));
        if self.undo.len() > UNDO_LIMIT {
            self.undo.remove(0);
        }
        self.redo.clear();
        self.next_revision += 1;
        self.revision = self.next_revision;
        log::info!("Edit: {label}");
        Ok(result)
    }

    fn save_to(&mut self, path: PathBuf) -> Result<(), String> {
        let doc = self.doc.as_ref().ok_or("No family tree is open.")?;
        let started = Instant::now();
        gedcom::save(doc, &path).map_err(|e| {
            log::error!("Save failed for {}: {e}", path.display());
            format!("Heritara couldn't save the tree. {e}")
        })?;
        log::info!(
            "Saved {} ({} people, {} families) in {} ms",
            path.display(),
            doc.people().len(),
            doc.families().len(),
            started.elapsed().as_millis()
        );
        self.path = Some(path);
        self.saved_revision = self.revision;
        self.upgrade = None;
        Ok(())
    }
}

/// Adds ".ged" when a save path has no extension.
pub fn with_ged_extension(path: &Path) -> PathBuf {
    match path.extension() {
        Some(_) => path.to_path_buf(),
        None => path.with_extension("ged"),
    }
}

type Reply = Result<Snapshot, String>;

fn lock<'a>(state: &'a State<'_, SessionState>) -> std::sync::MutexGuard<'a, Session> {
    state.lock().unwrap_or_else(|e| e.into_inner())
}

#[tauri::command]
pub fn tree_state(state: State<'_, SessionState>) -> Snapshot {
    lock(&state).snapshot()
}

#[tauri::command]
pub fn tree_new(state: State<'_, SessionState>) -> Snapshot {
    let mut s = lock(&state);
    s.replace(Document::new(crate::VERSION), None, false);
    log::info!("New tree");
    s.snapshot()
}

#[tauri::command]
pub fn tree_open(state: State<'_, SessionState>, path: String) -> Reply {
    let path = PathBuf::from(path);
    let started = Instant::now();
    log::info!("Opening {}", path.display());
    let opened = gedcom::load(&path).map_err(|e| {
        log::warn!("Open failed for {}: {e}", path.display());
        e.to_string()
    })?;
    let doc = opened.doc;
    let issues = doc.check();
    log::info!(
        "Opened {}: GEDCOM {}, {} people, {} families, {} issues, in {} ms",
        path.display(),
        opened
            .upgrade
            .as_ref()
            .map(|r| r.from_version.as_str())
            .unwrap_or("7"),
        doc.people().len(),
        doc.families().len(),
        issues.len(),
        started.elapsed().as_millis()
    );
    for issue in &issues {
        log::warn!("File issue: {issue}");
    }
    let mut s = lock(&state);
    match opened.upgrade {
        None => s.replace(doc, Some(path), false),
        Some(report) => {
            for change in &report.changes {
                log::info!("Converted to GEDCOM 7: {change}");
            }
            // No path: Save asks where to put the GEDCOM 7 copy, so the original stays as it was.
            s.replace(doc, None, false);
            s.upgrade = Some(Upgrade {
                from_version: report.from_version,
                source_name: path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                suggested_path: suggested_path(&path).to_string_lossy().into_owned(),
                changes: report.changes,
            });
        }
    }
    Ok(s.snapshot())
}

#[tauri::command]
pub fn tree_save(state: State<'_, SessionState>) -> Reply {
    let mut s = lock(&state);
    let path = s
        .path
        .clone()
        .ok_or("Choose where to save the tree first.")?;
    s.save_to(path)?;
    Ok(s.snapshot())
}

#[tauri::command]
pub fn tree_save_as(state: State<'_, SessionState>, path: String) -> Reply {
    let mut s = lock(&state);
    s.save_to(with_ged_extension(Path::new(&path)))?;
    Ok(s.snapshot())
}

/// Writes a GEDCOM 5.5.1 copy for apps that can't read GEDCOM 7. The open tree, its file
/// and its unsaved state don't change. Returns what 5.5.1 couldn't hold in a standard field.
#[tauri::command]
pub fn tree_export_551(
    state: State<'_, SessionState>,
    path: String,
) -> Result<Vec<String>, String> {
    let s = lock(&state);
    let doc = s.doc.as_ref().ok_or("No family tree is open.")?;
    let path = with_ged_extension(Path::new(&path));
    if s.path.as_deref() == Some(path.as_path()) {
        return Err("Choose a different file name. Exporting over the open tree would replace its GEDCOM 7 file.".into());
    }
    let notes = gedcom::export_551(doc, &path, crate::VERSION).map_err(|e| {
        log::error!("Export failed for {}: {e}", path.display());
        format!("Heritara couldn't export the tree. {e}")
    })?;
    log::info!("Exported {} as GEDCOM 5.5.1", path.display());
    for note in &notes {
        log::info!("Export note: {note}");
    }
    Ok(notes)
}

#[tauri::command]
pub fn tree_close(state: State<'_, SessionState>) -> Snapshot {
    let mut s = lock(&state);
    *s = Session::default();
    log::info!("Tree closed");
    s.snapshot()
}

#[tauri::command]
pub fn tree_undo(state: State<'_, SessionState>) -> Reply {
    let mut s = lock(&state);
    let (doc, rev, label) = s.undo.pop().ok_or("Nothing to undo.")?;
    let current = s.doc.replace(doc).expect("a tree is open");
    let current_rev = s.revision;
    s.redo.push((current, current_rev, label));
    s.revision = rev;
    log::info!("Undo: {label}");
    Ok(s.snapshot())
}

#[tauri::command]
pub fn tree_redo(state: State<'_, SessionState>) -> Reply {
    let mut s = lock(&state);
    let (doc, rev, label) = s.redo.pop().ok_or("Nothing to redo.")?;
    let current = s.doc.replace(doc).expect("a tree is open");
    let current_rev = s.revision;
    s.undo.push((current, current_rev, label));
    s.revision = rev;
    log::info!("Redo: {label}");
    Ok(s.snapshot())
}

#[tauri::command]
pub fn person_add(state: State<'_, SessionState>, edit: PersonEdit) -> Result<Added, String> {
    let mut s = lock(&state);
    let id = s.edit("Add Person", |d| Ok(d.add_person(&edit)))?;
    Ok(Added {
        snapshot: s.snapshot(),
        id,
    })
}

#[tauri::command]
pub fn person_update(state: State<'_, SessionState>, id: String, edit: PersonEdit) -> Reply {
    let mut s = lock(&state);
    // Skip edits that change nothing, so tabbing through fields doesn't fill the undo list.
    let unchanged = s.doc.as_ref().is_some_and(|d| {
        let mut copy = d.clone();
        copy.update_person(&id, &edit).is_ok() && &copy == d
    });
    if !unchanged {
        s.edit("Edit Person", |d| d.update_person(&id, &edit))?;
    }
    Ok(s.snapshot())
}

#[tauri::command]
pub fn person_remove(state: State<'_, SessionState>, id: String) -> Reply {
    let mut s = lock(&state);
    s.edit("Delete Person", |d| d.remove_person(&id))?;
    Ok(s.snapshot())
}

/// A relative to link: someone already in the tree, or a new person to add first.
/// Adding and linking a new person is one edit, so one Undo removes both.
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Relative {
    Existing(String),
    New(PersonEdit),
}

fn resolve(doc: &mut Document, relative: &Relative) -> String {
    match relative {
        Relative::Existing(id) => id.clone(),
        Relative::New(edit) => doc.add_person(edit),
    }
}

#[tauri::command]
pub fn link_parent(state: State<'_, SessionState>, child: String, parent: Relative) -> Reply {
    let mut s = lock(&state);
    s.edit("Add Parent", |d| {
        let parent = resolve(d, &parent);
        d.add_parent(&child, &parent)
    })?;
    Ok(s.snapshot())
}

#[tauri::command]
pub fn link_partner(state: State<'_, SessionState>, person: String, partner: Relative) -> Reply {
    let mut s = lock(&state);
    s.edit("Add Partner", |d| {
        let partner = resolve(d, &partner);
        d.add_partner_of(&person, &partner)
    })?;
    Ok(s.snapshot())
}

#[tauri::command]
pub fn link_child(
    state: State<'_, SessionState>,
    parent: String,
    child: Relative,
    family: Option<String>,
) -> Reply {
    let mut s = lock(&state);
    s.edit("Add Child", |d| {
        let child = resolve(d, &child);
        d.add_child_of(&parent, &child, family.as_deref())
    })?;
    Ok(s.snapshot())
}

#[tauri::command]
pub fn unlink(state: State<'_, SessionState>, family: String, person: String) -> Reply {
    let mut s = lock(&state);
    s.edit("Remove Relationship", |d| d.unlink(&family, &person))?;
    Ok(s.snapshot())
}

#[tauri::command]
pub fn family_set_marriage(state: State<'_, SessionState>, family: String, event: Event) -> Reply {
    let mut s = lock(&state);
    let unchanged = s.doc.as_ref().is_some_and(|d| {
        let mut copy = d.clone();
        copy.set_marriage(&family, &event).is_ok() && &copy == d
    });
    if !unchanged {
        s.edit("Edit Marriage", |d| d.set_marriage(&family, &event))?;
    }
    Ok(s.snapshot())
}

/// Called after the user chose Save or Don't Save in the unsaved-changes dialog.
#[tauri::command]
pub fn quit_confirmed(app: tauri::AppHandle, confirmed: State<'_, QuitConfirmed>) {
    confirmed.0.store(true, Ordering::SeqCst);
    log::info!("Closing after the unsaved-changes dialog");
    app.exit(0);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn person(given: &str) -> PersonEdit {
        PersonEdit {
            given: given.into(),
            ..Default::default()
        }
    }

    #[test]
    fn dirty_follows_edits_undo_and_save() {
        let mut s = Session::default();
        s.replace(Document::new("t"), None, false);
        assert!(!s.is_dirty());
        s.edit("Add Person", |d| Ok(d.add_person(&person("Ann"))))
            .unwrap();
        assert!(s.is_dirty());
        let (doc, rev, _) = s.undo.pop().unwrap();
        s.doc = Some(doc);
        s.revision = rev;
        assert!(!s.is_dirty(), "undoing back to the saved state is clean");
    }

    #[test]
    fn save_marks_clean_and_adds_extension() {
        let dir = std::env::temp_dir().join(format!("heritara-session-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut s = Session::default();
        s.replace(Document::new("t"), None, false);
        s.edit("Add Person", |d| Ok(d.add_person(&person("Ann"))))
            .unwrap();
        s.save_to(with_ged_extension(&dir.join("Lee family")))
            .unwrap();
        assert!(!s.is_dirty());
        assert!(dir.join("Lee family.ged").is_file());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn failed_edit_changes_nothing() {
        let mut s = Session::default();
        s.replace(Document::new("t"), None, false);
        let err = s
            .edit("Delete Person", |d| d.remove_person("I9"))
            .unwrap_err();
        assert!(err.contains("I9"));
        assert!(!s.is_dirty());
        assert!(s.undo.is_empty());
    }

    #[test]
    fn new_relative_is_one_undo_step_and_rolls_back_on_error() {
        let mut s = Session::default();
        s.replace(Document::new("t"), None, false);
        let me = s
            .edit("Add Person", |d| Ok(d.add_person(&person("Ann"))))
            .unwrap();
        let new = Relative::New(person("Bea"));
        s.edit("Add Parent", |d| {
            let p = resolve(d, &new);
            d.add_parent(&me, &p)
        })
        .unwrap();
        assert_eq!(s.doc.as_ref().unwrap().people().len(), 2);
        assert_eq!(
            s.undo.len(),
            2,
            "add person, then add parent: two steps, not three"
        );

        // Linking a new person to someone who doesn't exist adds nobody.
        let err = s.edit("Add Child", |d| {
            let c = resolve(d, &Relative::New(person("Cy")));
            d.add_child_of("I99", &c, None)
        });
        assert!(err.is_err());
        assert_eq!(s.doc.as_ref().unwrap().people().len(), 2);
    }

    #[test]
    fn relative_reads_the_json_the_window_sends() {
        // The shapes built in src/lib/tree.ts (type Relative) and src/routes/+page.svelte.
        let existing: Relative = serde_json::from_str(r#"{"existing":"I4"}"#).unwrap();
        assert!(matches!(existing, Relative::Existing(id) if id == "I4"));
        let new: Relative = serde_json::from_str(
            r#"{"new":{"given":"Bea","surname":"Lee","sex":null,
                "birth":{"date":"","place":""},"death":{"date":"","place":""}}}"#,
        )
        .unwrap();
        assert!(matches!(new, Relative::New(e) if e.given == "Bea" && e.surname == "Lee"));
    }

    #[test]
    fn suggested_path_is_beside_the_original() {
        assert_eq!(
            suggested_path(Path::new("/trees/Penrose.GED")),
            PathBuf::from("/trees/Penrose (GEDCOM 7).ged")
        );
    }

    #[test]
    fn saving_a_converted_tree_clears_the_upgrade() {
        let dir = std::env::temp_dir().join(format!("heritara-upgrade-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut s = Session::default();
        s.replace(Document::new("t"), None, false);
        s.upgrade = Some(Upgrade {
            from_version: "5.5.1".into(),
            source_name: "old.ged".into(),
            suggested_path: String::new(),
            changes: vec![],
        });
        assert!(s.snapshot().upgrade.is_some());
        s.save_to(dir.join("new.ged")).unwrap();
        assert!(s.snapshot().upgrade.is_none());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn undo_keeps_at_most_the_limit() {
        let mut s = Session::default();
        s.replace(Document::new("t"), None, false);
        for i in 0..UNDO_LIMIT + 5 {
            s.edit("Add Person", |d| Ok(d.add_person(&person(&i.to_string()))))
                .unwrap();
        }
        assert_eq!(s.undo.len(), UNDO_LIMIT);
    }
}

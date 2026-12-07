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

/// What the window can ask of the open tree. Each Tauri command below and the `--check`
/// mode (see `dispatch`) call these, so both run the same code.
impl Session {
    pub fn new_tree(&mut self) -> Snapshot {
        self.replace(Document::new(crate::VERSION), None, false);
        log::info!("New tree");
        self.snapshot()
    }

    pub fn open(&mut self, path: PathBuf) -> Reply {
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
        match opened.upgrade {
            None => self.replace(doc, Some(path), false),
            Some(report) => {
                for change in &report.changes {
                    log::info!("Converted to GEDCOM 7: {change}");
                }
                // No path: Save asks where to put the GEDCOM 7 copy, so the original stays as it was.
                self.replace(doc, None, false);
                self.upgrade = Some(Upgrade {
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
        Ok(self.snapshot())
    }

    pub fn save(&mut self) -> Reply {
        let path = self
            .path
            .clone()
            .ok_or("Choose where to save the tree first.")?;
        self.save_to(path)?;
        Ok(self.snapshot())
    }

    pub fn save_as(&mut self, path: &Path) -> Reply {
        self.save_to(with_ged_extension(path))?;
        Ok(self.snapshot())
    }

    /// Writes a GEDCOM 5.5.1 copy for apps that can't read GEDCOM 7. The open tree, its file
    /// and its unsaved state don't change. Returns what 5.5.1 couldn't hold in a standard field.
    pub fn export_551(&self, path: &Path) -> Result<Vec<String>, String> {
        let doc = self.doc.as_ref().ok_or("No family tree is open.")?;
        let path = with_ged_extension(path);
        if self.path.as_deref() == Some(path.as_path()) {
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

    pub fn close(&mut self) -> Snapshot {
        *self = Session::default();
        log::info!("Tree closed");
        self.snapshot()
    }

    pub fn undo_edit(&mut self) -> Reply {
        let (doc, rev, label) = self.undo.pop().ok_or("Nothing to undo.")?;
        let current = self.doc.replace(doc).expect("a tree is open");
        self.redo.push((current, self.revision, label));
        self.revision = rev;
        log::info!("Undo: {label}");
        Ok(self.snapshot())
    }

    pub fn redo_edit(&mut self) -> Reply {
        let (doc, rev, label) = self.redo.pop().ok_or("Nothing to redo.")?;
        let current = self.doc.replace(doc).expect("a tree is open");
        self.undo.push((current, self.revision, label));
        self.revision = rev;
        log::info!("Redo: {label}");
        Ok(self.snapshot())
    }

    pub fn add_person(&mut self, edit: &PersonEdit) -> Result<Added, String> {
        let id = self.edit("Add Person", |d| Ok(d.add_person(edit)))?;
        Ok(Added {
            snapshot: self.snapshot(),
            id,
        })
    }

    pub fn update_person(&mut self, id: &str, edit: &PersonEdit) -> Reply {
        // Skip edits that change nothing, so tabbing through fields doesn't fill the undo list.
        let unchanged = self.doc.as_ref().is_some_and(|d| {
            let mut copy = d.clone();
            copy.update_person(id, edit).is_ok() && &copy == d
        });
        if !unchanged {
            self.edit("Edit Person", |d| d.update_person(id, edit))?;
        }
        Ok(self.snapshot())
    }

    pub fn remove_person(&mut self, id: &str) -> Reply {
        self.edit("Delete Person", |d| d.remove_person(id))?;
        Ok(self.snapshot())
    }

    pub fn link_parent(&mut self, child: &str, parent: &Relative) -> Reply {
        self.edit("Add Parent", |d| {
            let parent = resolve(d, parent);
            d.add_parent(child, &parent)
        })?;
        Ok(self.snapshot())
    }

    pub fn link_partner(&mut self, person: &str, partner: &Relative) -> Reply {
        self.edit("Add Partner", |d| {
            let partner = resolve(d, partner);
            d.add_partner_of(person, &partner)
        })?;
        Ok(self.snapshot())
    }

    pub fn link_child(&mut self, parent: &str, child: &Relative, family: Option<&str>) -> Reply {
        self.edit("Add Child", |d| {
            let child = resolve(d, child);
            d.add_child_of(parent, &child, family)
        })?;
        Ok(self.snapshot())
    }

    pub fn unlink(&mut self, family: &str, person: &str) -> Reply {
        self.edit("Remove Relationship", |d| d.unlink(family, person))?;
        Ok(self.snapshot())
    }

    pub fn set_marriage(&mut self, family: &str, event: &Event) -> Reply {
        let unchanged = self.doc.as_ref().is_some_and(|d| {
            let mut copy = d.clone();
            copy.set_marriage(family, event).is_ok() && &copy == d
        });
        if !unchanged {
            self.edit("Edit Marriage", |d| d.set_marriage(family, event))?;
        }
        Ok(self.snapshot())
    }
}

/// Runs one window command by its Tauri name, with the arguments the window sends
/// (camelCase JSON). Used by the `--check` mode, which drives the app without a window.
pub fn dispatch(
    s: &mut Session,
    command: &str,
    args: &serde_json::Value,
) -> Result<serde_json::Value, String> {
    use serde::de::DeserializeOwned;
    fn arg<T: DeserializeOwned>(args: &serde_json::Value, name: &str) -> Result<T, String> {
        serde_json::from_value(args.get(name).cloned().unwrap_or(serde_json::Value::Null))
            .map_err(|e| format!("Argument {name}: {e}"))
    }
    fn json<T: Serialize>(r: Result<T, String>) -> Result<serde_json::Value, String> {
        r.and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
    }
    match command {
        "tree_state" => json(Ok(s.snapshot())),
        "tree_new" => json(Ok(s.new_tree())),
        "tree_open" => json(s.open(arg::<PathBuf>(args, "path")?)),
        "tree_save" => json(s.save()),
        "tree_save_as" => json(s.save_as(&arg::<PathBuf>(args, "path")?)),
        "tree_export_551" => json(s.export_551(&arg::<PathBuf>(args, "path")?)),
        "tree_close" => json(Ok(s.close())),
        "tree_undo" => json(s.undo_edit()),
        "tree_redo" => json(s.redo_edit()),
        "person_add" => json(s.add_person(&arg(args, "edit")?)),
        "person_update" => json(s.update_person(&arg::<String>(args, "id")?, &arg(args, "edit")?)),
        "person_remove" => json(s.remove_person(&arg::<String>(args, "id")?)),
        "link_parent" => json(s.link_parent(&arg::<String>(args, "child")?, &arg(args, "parent")?)),
        "link_partner" => {
            json(s.link_partner(&arg::<String>(args, "person")?, &arg(args, "partner")?))
        }
        "link_child" => json(s.link_child(
            &arg::<String>(args, "parent")?,
            &arg(args, "child")?,
            arg::<Option<String>>(args, "family")?.as_deref(),
        )),
        "unlink" => json(s.unlink(
            &arg::<String>(args, "family")?,
            &arg::<String>(args, "person")?,
        )),
        "family_set_marriage" => {
            json(s.set_marriage(&arg::<String>(args, "family")?, &arg(args, "event")?))
        }
        other => Err(format!("Unknown command: {other}")),
    }
}

fn lock<'a>(state: &'a State<'_, SessionState>) -> std::sync::MutexGuard<'a, Session> {
    state.lock().unwrap_or_else(|e| e.into_inner())
}

#[tauri::command]
pub fn tree_state(state: State<'_, SessionState>) -> Snapshot {
    lock(&state).snapshot()
}

#[tauri::command]
pub fn tree_new(state: State<'_, SessionState>) -> Snapshot {
    lock(&state).new_tree()
}

#[tauri::command]
pub fn tree_open(state: State<'_, SessionState>, path: String) -> Reply {
    lock(&state).open(PathBuf::from(path))
}

#[tauri::command]
pub fn tree_save(state: State<'_, SessionState>) -> Reply {
    lock(&state).save()
}

#[tauri::command]
pub fn tree_save_as(state: State<'_, SessionState>, path: String) -> Reply {
    lock(&state).save_as(Path::new(&path))
}

#[tauri::command]
pub fn tree_export_551(
    state: State<'_, SessionState>,
    path: String,
) -> Result<Vec<String>, String> {
    lock(&state).export_551(Path::new(&path))
}

/// Saves a chart image the window drew (PNG or SVG). The bytes come as the raw request
/// body and the path in the "path" header, so a large PNG isn't sent as JSON.
#[tauri::command]
pub fn export_image(request: tauri::ipc::Request<'_>) -> Result<String, String> {
    let tauri::ipc::InvokeBody::Raw(bytes) = request.body() else {
        return Err("Heritara couldn't save the image: no image data arrived.".into());
    };
    let path = request
        .headers()
        .get("path")
        .and_then(|v| v.to_str().ok())
        .map(percent_decode)
        .ok_or("Heritara couldn't save the image: no file name arrived.")?;
    let format = if bytes.starts_with(b"\x89PNG") {
        "png"
    } else {
        "svg"
    };
    let path = image_path(Path::new(&path), format);
    gedcom::write_safely(&path, bytes).map_err(|e| {
        log::error!("Image export failed for {}: {e}", path.display());
        format!("Heritara couldn't save the image. {e}")
    })?;
    log::info!(
        "Exported a {} image ({} bytes) to {}",
        format.to_uppercase(),
        bytes.len(),
        path.display()
    );
    Ok(path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default())
}

/// Adds .png or .svg when the chosen name has a different or no extension.
pub fn image_path(path: &Path, format: &str) -> PathBuf {
    let ok = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(format));
    if ok {
        path.to_path_buf()
    } else {
        let mut name = path.as_os_str().to_owned();
        name.push(".");
        name.push(format);
        PathBuf::from(name)
    }
}

/// Undoes encodeURIComponent, which the window uses so any file name fits in a header.
fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).ok();
            if let Some(b) = hex.and_then(|h| u8::from_str_radix(h, 16).ok()) {
                out.push(b);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[tauri::command]
pub fn tree_close(state: State<'_, SessionState>) -> Snapshot {
    lock(&state).close()
}

#[tauri::command]
pub fn tree_undo(state: State<'_, SessionState>) -> Reply {
    lock(&state).undo_edit()
}

#[tauri::command]
pub fn tree_redo(state: State<'_, SessionState>) -> Reply {
    lock(&state).redo_edit()
}

#[tauri::command]
pub fn person_add(state: State<'_, SessionState>, edit: PersonEdit) -> Result<Added, String> {
    lock(&state).add_person(&edit)
}

#[tauri::command]
pub fn person_update(state: State<'_, SessionState>, id: String, edit: PersonEdit) -> Reply {
    lock(&state).update_person(&id, &edit)
}

#[tauri::command]
pub fn person_remove(state: State<'_, SessionState>, id: String) -> Reply {
    lock(&state).remove_person(&id)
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
    lock(&state).link_parent(&child, &parent)
}

#[tauri::command]
pub fn link_partner(state: State<'_, SessionState>, person: String, partner: Relative) -> Reply {
    lock(&state).link_partner(&person, &partner)
}

#[tauri::command]
pub fn link_child(
    state: State<'_, SessionState>,
    parent: String,
    child: Relative,
    family: Option<String>,
) -> Reply {
    lock(&state).link_child(&parent, &child, family.as_deref())
}

#[tauri::command]
pub fn unlink(state: State<'_, SessionState>, family: String, person: String) -> Reply {
    lock(&state).unlink(&family, &person)
}

#[tauri::command]
pub fn family_set_marriage(state: State<'_, SessionState>, family: String, event: Event) -> Reply {
    lock(&state).set_marriage(&family, &event)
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
    #[test]
    fn image_path_adds_the_format_extension() {
        use super::image_path;
        use std::path::Path;
        assert_eq!(
            image_path(Path::new("a/Tree.png"), "png"),
            Path::new("a/Tree.png")
        );
        assert_eq!(
            image_path(Path::new("a/Tree.PNG"), "png"),
            Path::new("a/Tree.PNG")
        );
        assert_eq!(
            image_path(Path::new("a/Tree"), "svg"),
            Path::new("a/Tree.svg")
        );
        assert_eq!(
            image_path(Path::new("a/Smith v1.2"), "png"),
            Path::new("a/Smith v1.2.png")
        );
    }

    #[test]
    fn percent_decode_reads_encoded_names() {
        assert_eq!(
            super::percent_decode("C%3A%5CZo%C3%AB%20Tree.png"),
            "C:\\Zoë Tree.png"
        );
        assert_eq!(super::percent_decode("100%"), "100%");
        assert_eq!(super::percent_decode("a%zzb"), "a%zzb");
    }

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

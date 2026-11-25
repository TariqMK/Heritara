//! Writes a GEDCOM 7 tree as GEDCOM 5.5.1, for apps that can't read GEDCOM 7 yet.
//! The open tree isn't changed. Data that 5.5.1 has no place for is kept as an
//! extension tag (like _SDATE), which other apps may ignore; the report lists it.

use std::collections::HashSet;

use super::node::{self, Node, Value};
use super::tree::Document;
use super::upgrade::{LANGUAGES, MEDIA_TYPES};

/// The exported text and what GEDCOM 5.5.1 couldn't hold in a standard field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Export {
    pub text: String,
    pub notes: Vec<String>,
}

const EXTENSION: &str =
    "GEDCOM 7 details kept as extension tags (like _SDATE), which other apps may ignore";
const PHRASE: &str = "Phrases on dates and ages kept as _PHRASE, which other apps may ignore";
const SEX_X: &str = "Sex X (neither only male nor only female) written as U (unknown)";
const VOID: &str = "Links to unknown people (@VOID@) left out";
const OTHER_PEDIGREE: &str = "Child links of type OTHER kept as _PEDI";

/// Tags that GEDCOM 5.5.1 doesn't have.
const NEW_IN_7: [&str; 8] = [
    "EXID", "CREA", "SDATE", "TRAN", "NO", "CROP", "MIME", "INIL",
];

#[derive(Default)]
struct Notes(Vec<(&'static str, usize)>);

impl Notes {
    fn add(&mut self, what: &'static str) {
        match self.0.iter_mut().find(|(w, _)| *w == what) {
            Some((_, n)) => *n += 1,
            None => self.0.push((what, 1)),
        }
    }
}

/// Converts the tree to GEDCOM 5.5.1 text. `today` is the export date, like "25 NOV 2026".
pub fn to_gedcom_551(doc: &Document, app_version: &str, today: &str) -> Export {
    let mut roots: Vec<Node> = doc.roots().to_vec();
    let mut notes = Notes::default();

    let records: HashSet<String> = roots.iter().filter_map(|r| r.xref.clone()).collect();
    for root in roots.iter_mut() {
        if root.tag == "HEAD" || root.tag == "TRLR" {
            continue;
        }
        if root.tag == "SNOTE" {
            root.tag = "NOTE".into();
        }
        fix(root, "", &mut notes);
    }

    // 5.5.1 needs a submitter record, pointed to from the header.
    let head_subm = roots[0]
        .child("SUBM")
        .and_then(Node::pointer)
        .filter(|p| records.contains(*p))
        .map(str::to_string);
    let subm = match head_subm {
        Some(s) => s,
        None => {
            let id = (1..)
                .map(|n| format!("U{n}"))
                .find(|id| !records.contains(id))
                .expect("a free id");
            let mut rec = Node::new("SUBM");
            rec.xref = Some(id.clone());
            rec.children.push(Node::with_text("NAME", "Not known"));
            let at = roots.len() - 1;
            roots.insert(at, rec);
            id
        }
    };
    roots[0] = header(&roots[0], app_version, today, &subm);

    let mut lines: Vec<String> = notes
        .0
        .into_iter()
        .map(|(what, n)| format!("{what}: {n}"))
        .collect();
    lines.sort();
    Export {
        text: node::write_551(&roots),
        notes: lines,
    }
}

fn header(old: &Node, app_version: &str, today: &str, subm: &str) -> Node {
    let mut head = Node::new("HEAD");
    let mut sour = Node::with_text("SOUR", "HERITARA");
    sour.children.push(Node::with_text("VERS", app_version));
    sour.children.push(Node::with_text("NAME", "Heritara"));
    head.children.push(sour);
    if let Some(dest) = old.child("DEST") {
        head.children.push(dest.clone());
    }
    head.children.push(Node::with_text("DATE", today));
    head.children.push(Node::with_pointer("SUBM", subm));
    let mut gedc = Node::new("GEDC");
    gedc.children.push(Node::with_text("VERS", "5.5.1"));
    gedc.children
        .push(Node::with_text("FORM", "LINEAGE-LINKED"));
    head.children.push(gedc);
    head.children.push(Node::with_text("CHAR", "UTF-8"));
    for c in &old.children {
        match c.tag.as_str() {
            "SOUR" | "DEST" | "DATE" | "SUBM" | "GEDC" | "SCHMA" | "CHAR" => {}
            "LANG" => {
                let mut c = c.clone();
                language(&mut c);
                head.children.push(c);
            }
            _ => head.children.push(c.clone()),
        }
    }
    head
}

fn fix(node: &mut Node, parent: &str, notes: &mut Notes) {
    let tag = node.tag.clone();
    match tag.as_str() {
        "SNOTE" => node.tag = "NOTE".into(),
        "UID" => node.tag = "_UID".into(),
        t if NEW_IN_7.contains(&t) => {
            node.tag = format!("_{t}");
            notes.add(EXTENSION);
            return; // An extension's substructures are free; leave them.
        }
        "DATE" if parent != "CHAN" => date(node),
        "AGE" => age(node),
        "LANG" => language(node),
        "SEX" if node.text() == Some("X") => {
            node.value = Some(Value::Text("U".into()));
            notes.add(SEX_X);
        }
        "PEDI" => {
            if node.text() == Some("OTHER") {
                node.tag = "_PEDI".into();
                notes.add(OTHER_PEDIGREE);
                return;
            }
            lowercase(node);
        }
        "TYPE" if parent == "NAME" => user_defined(node),
        "MEDI" if parent == "FORM" => {
            node.tag = "TYPE".into();
            user_defined(node);
        }
        "MEDI" => user_defined(node),
        "ROLE" if parent == "ASSO" => {
            node.tag = "RELA".into();
            let text = take_phrase(node).unwrap_or_else(|| role_words(node.text().unwrap_or("")));
            node.value = Some(Value::Text(text));
        }
        "ROLE" => {
            let v = node.text().unwrap_or("").to_string();
            if !["CHIL", "HUSB", "WIFE", "MOTH", "FATH", "SPOU"].contains(&v.as_str()) {
                let text = take_phrase(node).unwrap_or_else(|| role_words(&v));
                node.value = Some(Value::Text(format!("({text})")));
            }
        }
        "RESN" => {
            if let Some(first) = node.text().and_then(|v| v.split(',').next()) {
                node.value = Some(Value::Text(first.trim().to_lowercase()));
            }
        }
        "FORM" if parent == "FILE" => {
            if let Some(t) = node.text() {
                // The usual extension where a type has several (jpg, not jpe).
                let ext = ["jpg", "tif", "mpg", "html", "aif"]
                    .into_iter()
                    .chain(MEDIA_TYPES.iter().map(|(ext, _)| *ext))
                    .find(|ext| MEDIA_TYPES.contains(&(ext, t)));
                if let Some(ext) = ext {
                    node.value = Some(Value::Text(ext.into()));
                }
            }
        }
        "PHRASE" => {
            node.tag = "_PHRASE".into();
            notes.add(PHRASE);
        }
        _ => {}
    }

    node.children.retain_mut(|c| {
        if c.pointer() != Some("VOID") {
            return true;
        }
        if c.tag == "SOUR" {
            // A citation with no source record: written as a 5.5.1 citation without a record.
            c.value = None;
            return true;
        }
        notes.add(VOID);
        false
    });
    for c in &mut node.children {
        fix(c, &tag, notes);
    }
}

/// Removes the PHRASE substructure and returns its text.
fn take_phrase(node: &mut Node) -> Option<String> {
    let i = node.children.iter().position(|c| c.tag == "PHRASE")?;
    node.children.remove(i).text().map(str::to_string)
}

fn lowercase(node: &mut Node) {
    if let Some(v) = node.text() {
        node.value = Some(Value::Text(v.to_lowercase()));
    }
}

/// NAME TYPE and MEDI: lower case, and OTHER becomes the words of its phrase.
fn user_defined(node: &mut Node) {
    if node.text() == Some("OTHER")
        && let Some(p) = take_phrase(node)
    {
        node.value = Some(Value::Text(p));
        return;
    }
    lowercase(node);
}

fn role_words(code: &str) -> String {
    match code {
        "GODP" => "Godparent",
        "WITN" => "Witness",
        "FRIEND" => "Friend",
        "NGHBR" => "Neighbour",
        "FATH" => "Father",
        "MOTH" => "Mother",
        "HUSB" => "Husband",
        "WIFE" => "Wife",
        "CHIL" => "Child",
        "PARENT" => "Parent",
        "SPOU" => "Spouse",
        "CLERGY" => "Clergy",
        "OFFICIATOR" => "Officiator",
        "MULTIPLE" => "Multiple",
        _ => "Other",
    }
    .into()
}

fn language(node: &mut Node) {
    if let Some(v) = node.text()
        && let Some((name, _)) = LANGUAGES.iter().find(|(_, code)| *code == v)
    {
        // The 5.5.1 names start with a capital: "english" becomes "English".
        let mut chars = name.chars();
        let name: String = chars
            .next()
            .map(|c| c.to_uppercase().chain(chars).collect())
            .unwrap_or_default();
        node.value = Some(Value::Text(name));
    }
}

/// "JULIAN 5 MAR 1700" becomes "@#DJULIAN@ 5 MAR 1700"; a date with a phrase becomes
/// "INT 1900 (phrase)", and a phrase alone becomes "(phrase)".
fn date(node: &mut Node) {
    let value = node.text().unwrap_or("").trim().to_string();
    let mut words: Vec<String> = Vec::new();
    let mut readable = true;
    for w in value.split_whitespace() {
        match w {
            "GREGORIAN" => {}
            "JULIAN" => words.push("@#DJULIAN@".into()),
            "HEBREW" => words.push("@#DHEBREW@".into()),
            "FRENCH_R" => words.push("@#DFRENCH R@".into()),
            "BCE" => words.push("B.C.".into()),
            w if w.starts_with('_') => readable = false,
            w => words.push(w.into()),
        }
    }
    let converted = words.join(" ");
    let simple = !matches!(
        words.first().map(String::as_str),
        Some("FROM" | "TO" | "BET" | "BEF" | "AFT" | "ABT" | "CAL" | "EST") | None
    );
    let has_phrase = node.child("PHRASE").is_some();
    let new = if !readable {
        let p = take_phrase(node).unwrap_or_else(|| value.clone());
        format!("({p})")
    } else if converted.is_empty() && has_phrase {
        format!("({})", take_phrase(node).unwrap_or_default())
    } else if simple && has_phrase {
        format!(
            "INT {converted} ({})",
            take_phrase(node).unwrap_or_default()
        )
    } else {
        converted
    };
    // A phrase still left (on a range like "ABT 1760") becomes _PHRASE in `fix`.
    node.value = (!new.is_empty()).then_some(Value::Text(new));
}

/// "< 8y" becomes "<8y", and weeks become days. The phrases Child, Infant and Stillborn
/// on the matching ages become the 5.5.1 words CHILD, INFANT and STILLBORN.
fn age(node: &mut Node) {
    let value = node.text().unwrap_or("").trim().to_string();
    let phrase = node
        .child_text("PHRASE")
        .map(|p| p.trim().to_lowercase())
        .unwrap_or_default();
    let word = match (value.as_str(), phrase.as_str()) {
        ("< 8y", "child") => Some("CHILD"),
        ("< 1y", "infant") => Some("INFANT"),
        ("0y", "stillborn") => Some("STILLBORN"),
        _ => None,
    };
    if let Some(w) = word {
        take_phrase(node);
        node.value = Some(Value::Text(w.into()));
        return;
    }
    if value.is_empty() {
        return; // A PHRASE alone becomes _PHRASE in `fix`.
    }
    let (bound, rest) = match value.chars().next() {
        Some(c @ ('<' | '>')) => (c.to_string(), value[1..].trim()),
        _ => (String::new(), value.as_str()),
    };
    let mut days = 0u32;
    let mut parts: Vec<String> = Vec::new();
    for p in rest.split_whitespace() {
        match p.strip_suffix('w').and_then(|n| n.parse::<u32>().ok()) {
            Some(weeks) => days += weeks * 7,
            None => match p.strip_suffix('d').and_then(|n| n.parse::<u32>().ok()) {
                Some(d) => days += d,
                None => parts.push(p.into()),
            },
        }
    }
    if days > 0 {
        parts.push(format!("{days}d"));
    }
    node.value = Some(Value::Text(format!("{bound}{}", parts.join(" "))));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn export(text: &str) -> Export {
        to_gedcom_551(&Document::from_text(text).unwrap(), "1.2.3", "25 NOV 2026")
    }

    fn lines(e: &Export) -> String {
        e.text.trim_start_matches('\u{feff}').replace("\r\n", "\n")
    }

    #[test]
    fn header_is_gedcom_551_with_a_submitter() {
        let e = export(
            "0 HEAD\n1 GEDC\n2 VERS 7.0\n1 SCHMA\n2 TAG _X https://example.com/x\n1 SOUR OTHERAPP\n1 LANG en\n0 TRLR\n",
        );
        assert_eq!(
            lines(&e),
            "0 HEAD\n1 SOUR HERITARA\n2 VERS 1.2.3\n2 NAME Heritara\n1 DATE 25 NOV 2026\n1 SUBM @U1@\n1 GEDC\n2 VERS 5.5.1\n2 FORM LINEAGE-LINKED\n1 CHAR UTF-8\n1 LANG English\n0 @U1@ SUBM\n1 NAME Not known\n0 TRLR\n"
        );
        assert!(e.text.starts_with('\u{feff}'));
        assert!(e.text.contains("\r\n"));
    }

    #[test]
    fn dates_and_phrases() {
        let e = export(
            "0 HEAD\n0 @I1@ INDI\n1 BIRT\n2 DATE JULIAN 5 MAR 1700\n1 BAPM\n2 DATE 1702\n3 PHRASE about three years later\n1 DEAT\n2 DATE\n3 PHRASE in the great frost\n1 BURI\n2 DATE ABT 1760\n3 PHRASE spring\n1 EVEN\n2 DATE 44 BCE\n0 TRLR\n",
        );
        let t = lines(&e);
        assert!(t.contains("2 DATE @#DJULIAN@ 5 MAR 1700\n"), "{t}");
        assert!(
            t.contains("2 DATE INT 1702 (about three years later)\n"),
            "{t}"
        );
        assert!(t.contains("2 DATE (in the great frost)\n"), "{t}");
        assert!(t.contains("2 DATE ABT 1760\n3 _PHRASE spring\n"), "{t}");
        assert!(t.contains("2 DATE 44 B.C.\n"), "{t}");
        assert_eq!(e.notes, vec![format!("{PHRASE}: 1")]);
    }

    #[test]
    fn values_and_tags() {
        let e = export(
            "0 HEAD\n0 @I1@ INDI\n1 NAME Ann /Lee/\n2 TYPE OTHER\n3 PHRASE nickname\n1 SEX X\n1 UID 1234\n1 EXID 99\n2 TYPE https://example.com\n1 SNOTE @N1@\n1 FAMC @F1@\n2 PEDI ADOPTED\n1 ASSO @I2@\n2 ROLE GODP\n1 DEAT\n2 AGE < 8y\n3 PHRASE Child\n1 RESN CONFIDENTIAL, LOCKED\n0 @F1@ FAM\n1 HUSB @VOID@\n1 CHIL @I1@\n0 @N1@ SNOTE Shared\n0 TRLR\n",
        );
        let t = lines(&e);
        assert!(t.contains("2 TYPE nickname\n"), "{t}");
        assert!(t.contains("1 SEX U\n"));
        assert!(
            t.contains("1 _UID 1234\n1 _EXID 99\n2 TYPE https://example.com\n"),
            "{t}"
        );
        assert!(t.contains("1 NOTE @N1@\n"));
        assert!(t.contains("0 @N1@ NOTE Shared\n"));
        assert!(t.contains("2 PEDI adopted\n"));
        assert!(t.contains("1 ASSO @I2@\n2 RELA Godparent\n"), "{t}");
        assert!(t.contains("2 AGE CHILD\n"), "{t}");
        assert!(t.contains("1 RESN confidential\n"));
        assert!(
            t.contains("0 @F1@ FAM\n1 CHIL @I1@\n"),
            "void link left out: {t}"
        );
        assert_eq!(e.notes.len(), 3, "{:?}", e.notes);
    }

    #[test]
    fn media() {
        let t = lines(&export(
            "0 HEAD\n0 @M1@ OBJE\n1 FILE photos/ann.jpg\n2 FORM image/jpeg\n3 MEDI OTHER\n4 PHRASE glass plate\n0 TRLR\n",
        ));
        assert!(
            t.contains("1 FILE photos/ann.jpg\n2 FORM jpg\n3 TYPE glass plate\n"),
            "{t}"
        );
    }

    #[test]
    fn ages() {
        let t = lines(&export(
            "0 HEAD\n0 @I1@ INDI\n1 DEAT\n2 AGE > 70y 2w 1d\n0 TRLR\n",
        ));
        assert!(t.contains("2 AGE >70y 15d\n"), "{t}");
    }

    #[test]
    fn the_open_tree_is_not_changed() {
        let text = include_str!("../../tests/fixtures/family.ged");
        let doc = Document::from_text(text).unwrap();
        let before = doc.clone();
        to_gedcom_551(&doc, "1", "1 JAN 2026");
        assert_eq!(doc, before);
    }

    #[test]
    fn round_trip_through_551_keeps_the_family() {
        let text = include_str!("../../tests/fixtures/family.ged");
        let doc = Document::from_text(text).unwrap();
        let e = to_gedcom_551(&doc, "1", "1 JAN 2026");
        let back = super::super::read(e.text.as_bytes()).unwrap();
        assert!(back.upgrade.is_some());
        let (a, b) = (doc.people(), back.doc.people());
        assert_eq!(a.len(), b.len());
        for (x, y) in a.iter().zip(&b) {
            assert_eq!(
                (&x.given, &x.surname, &x.sex),
                (&y.given, &y.surname, &y.sex)
            );
            assert_eq!(x.birth, y.birth);
            assert_eq!(x.death, y.death);
        }
        assert_eq!(doc.families(), back.doc.families());
    }
}

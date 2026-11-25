//! Converts GEDCOM 5.5, 5.5.1 and 5.5.5 data to GEDCOM 7.0 in memory.
//! Nothing is lost: data that GEDCOM 7 has no place for is kept as an extension tag
//! (like _RIN) or as a phrase, and the report lists every kind of change made.

use std::collections::{HashMap, HashSet};

use super::node::{self, Node, Value};
use super::tree::{Document, GEDCOM_VERSION};

/// What the upgrade changed, written for the user, most common first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    /// The version in the file's header, or "unknown".
    pub from_version: String,
    pub changes: Vec<String>,
}

const CALENDAR: &str = "Dates with an old calendar marker (like @#DJULIAN@) rewritten";
const DATE_FORM: &str = "Dates rewritten in the GEDCOM 7 form (capital letters, BCE)";
const DUAL_YEAR: &str =
    "Dual years (like 1699/00) saved as the later year, with the original kept as a date phrase";
const DATE_PHRASE: &str = "Dates GEDCOM 7 can't read kept as date phrases";
const AGE: &str = "Ages rewritten in the GEDCOM 7 form (like CHILD to < 8y)";
const AGE_PHRASE: &str = "Ages GEDCOM 7 can't read kept as phrases";
const SHARED_NOTE: &str = "Shared notes changed from NOTE to SNOTE";
const INLINE_SOURCE: &str = "Sources written inside a citation moved to their own source record";
const INLINE_MEDIA: &str =
    "Photos and documents written inside a record moved to their own media record";
const MEDIA_TYPE: &str = "Media file formats changed to media types (like jpg to image/jpeg)";
const IDS: &str = "Record ids changed to capital letters, digits and _";
const LANGUAGE: &str = "Language names changed to language codes (like English to en)";
const ENUM: &str = "Fixed values written in capitals (like adopted to ADOPTED)";
const ENUM_OTHER: &str =
    "Values GEDCOM 7 doesn't list saved as OTHER, with the original kept as a phrase";
const ROLE: &str = "Association relationships (RELA) changed to roles (ROLE)";
const RENAMED: &str = "Tags renamed to their GEDCOM 7 names (like EMAI to EMAIL)";
const EXTENSION: &str = "Tags GEDCOM 7 no longer has kept as extension tags (like RIN to _RIN)";
const HEADER: &str =
    "Header details GEDCOM 7 no longer uses removed (character set, form, file name)";

#[derive(Default)]
struct Changes(Vec<(&'static str, usize)>);

impl Changes {
    fn add(&mut self, what: &'static str) {
        match self.0.iter_mut().find(|(w, _)| *w == what) {
            Some((_, n)) => *n += 1,
            None => self.0.push((what, 1)),
        }
    }

    fn lines(mut self) -> Vec<String> {
        self.0.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
        self.0
            .into_iter()
            .map(|(what, n)| format!("{what}: {n}"))
            .collect()
    }
}

/// Converts the document to GEDCOM 7.0 and says what changed.
pub fn upgrade(doc: &mut Document) -> Report {
    let from_version = doc.version().unwrap_or("unknown").trim().to_string();
    let mut ch = Changes::default();
    let roots = doc.roots_mut();

    rename_ids(roots, &mut ch);
    let mut ids = IdMaker::new(roots);
    let mut new_records = Vec::new();
    for root in roots.iter_mut() {
        match root.tag.as_str() {
            "HEAD" => header(root, &mut ch),
            "TRLR" => {}
            _ => {
                if root.tag == "NOTE" {
                    root.tag = "SNOTE".into();
                    ch.add(SHARED_NOTE);
                }
                if root.tag == "OBJE" {
                    media_record(root, &mut ch);
                }
                fix(root, "", &mut ids, &mut new_records, &mut ch);
            }
        }
    }
    // Records made from inline sources and media, before TRLR.
    for mut rec in new_records {
        if rec.tag == "OBJE" {
            media_record(&mut rec, &mut ch);
        }
        let mut more = Vec::new();
        fix(&mut rec, "", &mut ids, &mut more, &mut ch);
        let at = roots.len() - 1;
        roots.insert(at, rec);
        for m in more {
            let at = roots.len() - 1;
            roots.insert(at, m);
        }
    }
    Report {
        from_version,
        changes: ch.lines(),
    }
}

// ---- Header ----

fn header(head: &mut Node, ch: &mut Changes) {
    let before = head.children.len();
    head.children.retain(|c| c.tag != "CHAR" && c.tag != "FILE");
    let mut removed = before != head.children.len();
    match head.child_mut("GEDC") {
        Some(gedc) => {
            let before = gedc.children.len();
            gedc.children.retain(|c| c.tag != "FORM");
            removed |= before != gedc.children.len();
            gedc.set_child_text("VERS", GEDCOM_VERSION);
        }
        None => {
            let mut gedc = Node::new("GEDC");
            gedc.children.push(Node::with_text("VERS", GEDCOM_VERSION));
            head.children.insert(0, gedc);
        }
    }
    if removed {
        ch.add(HEADER);
    }
    for c in &mut head.children {
        match c.tag.as_str() {
            "SUBN" => {
                c.tag = "_SUBN".into();
                ch.add(EXTENSION);
            }
            "LANG" => language(c, ch),
            "DATE" => exact_date(c, ch),
            _ => {}
        }
    }
}

// ---- Record ids ----

fn sanitize_id(id: &str) -> String {
    let s: String = id
        .chars()
        .map(|c| {
            let c = c.to_ascii_uppercase();
            if c.is_ascii_uppercase() || c.is_ascii_digit() {
                c
            } else {
                '_'
            }
        })
        .collect();
    if s == "VOID" { "VOID_".into() } else { s }
}

/// Renames ids GEDCOM 7 doesn't allow (small letters, "-" and so on) and every pointer to them.
fn rename_ids(roots: &mut [Node], ch: &mut Changes) {
    let mut used: HashSet<String> = roots
        .iter()
        .filter_map(|r| r.xref.clone())
        .filter(|x| node::is_gedcom7_id(x))
        .collect();
    let mut map: HashMap<String, String> = HashMap::new();
    for root in roots.iter() {
        let Some(x) = &root.xref else { continue };
        if (node::is_gedcom7_id(x) && x != "VOID") || map.contains_key(x) {
            continue;
        }
        let base = sanitize_id(x);
        let mut candidate = base.clone();
        let mut n = 2;
        while used.contains(&candidate) {
            candidate = format!("{base}_{n}");
            n += 1;
        }
        used.insert(candidate.clone());
        map.insert(x.clone(), candidate);
    }
    if map.is_empty() {
        return;
    }
    for root in roots.iter_mut() {
        if let Some(x) = &root.xref
            && let Some(new) = map.get(x)
        {
            root.xref = Some(new.clone());
            ch.add(IDS);
        }
        root.walk_mut(&mut |n| {
            if let Some(Value::Pointer(p)) = &mut n.value
                && p != "VOID"
            {
                if let Some(new) = map.get(p.as_str()) {
                    *p = new.clone();
                } else if !node::is_gedcom7_id(p) {
                    *p = sanitize_id(p);
                }
            }
        });
    }
}

/// New ids for records made from inline sources and media: S1, S2… and M1, M2…
struct IdMaker {
    used: HashSet<String>,
}

impl IdMaker {
    fn new(roots: &[Node]) -> Self {
        IdMaker {
            used: roots.iter().filter_map(|r| r.xref.clone()).collect(),
        }
    }

    fn make(&mut self, prefix: &str) -> String {
        let mut n = 1;
        loop {
            let id = format!("{prefix}{n}");
            if self.used.insert(id.clone()) {
                return id;
            }
            n += 1;
        }
    }
}

// ---- Structures ----

/// Tags removed from GEDCOM 7, kept as extensions so nothing is lost.
const REMOVED_TAGS: [&str; 8] = ["RIN", "AFN", "RFN", "BLOB", "SUBN", "ANCI", "DESI", "FAMF"];

const PEDI: &[&str] = &["ADOPTED", "BIRTH", "FOSTER", "SEALING"];
const NAME_TYPE: &[&str] = &[
    "AKA",
    "BIRTH",
    "IMMIGRANT",
    "MAIDEN",
    "MARRIED",
    "PROFESSIONAL",
];
const MEDI: &[&str] = &[
    "AUDIO",
    "BOOK",
    "CARD",
    "ELECTRONIC",
    "FICHE",
    "FILM",
    "MAGAZINE",
    "MANUSCRIPT",
    "MAP",
    "NEWSPAPER",
    "PHOTO",
    "TOMBSTONE",
    "VIDEO",
];
const ROLES: &[&str] = &[
    "CHIL",
    "CLERGY",
    "FATH",
    "FRIEND",
    "GODP",
    "HUSB",
    "MOTH",
    "MULTIPLE",
    "NGHBR",
    "OFFICIATOR",
    "PARENT",
    "SPOU",
    "WIFE",
    "WITN",
];

fn fix(
    node: &mut Node,
    parent: &str,
    ids: &mut IdMaker,
    new_records: &mut Vec<Node>,
    ch: &mut Changes,
) {
    let tag = node.tag.clone();
    match tag.as_str() {
        t if REMOVED_TAGS.contains(&t) => {
            node.tag = format!("_{t}");
            ch.add(EXTENSION);
        }
        "EMAI" => {
            node.tag = "EMAIL".into();
            ch.add(RENAMED);
        }
        "NOTE" if node.pointer().is_some() => {
            node.tag = "SNOTE".into();
            ch.add(SHARED_NOTE);
        }
        "DATE" if parent == "CHAN" => exact_date(node, ch),
        "DATE" => date(node, ch),
        "AGE" => age(node, ch),
        "LANG" => language(node, ch),
        "PEDI" => enumeration(node, PEDI, true, ch),
        "TYPE" if parent == "NAME" => enumeration(node, NAME_TYPE, true, ch),
        "TYPE" if parent == "FORM" => {
            node.tag = "MEDI".into();
            ch.add(RENAMED);
            enumeration(node, MEDI, true, ch);
        }
        "MEDI" => enumeration(node, MEDI, true, ch),
        "ROLE" => enumeration(node, ROLES, true, ch),
        "ADOP" if parent == "FAMC" => enumeration(node, &["HUSB", "WIFE", "BOTH"], false, ch),
        "STAT" => {
            if let Some(v) = node.text() {
                let fixed = v.trim().to_uppercase().replace([' ', '-'], "_");
                if fixed != v {
                    node.value = Some(Value::Text(fixed));
                    ch.add(ENUM);
                }
            }
        }
        "SEX" => sex(node, ch),
        "RESN" => restriction(node, ch),
        "FORM" if parent == "FILE" => media_type(node, None, ch),
        "ASSO" => association(node, ch),
        _ => {}
    }

    for i in 0..node.children.len() {
        let child = &node.children[i];
        let inline_media = child.tag == "OBJE" && child.pointer().is_none();
        let inline_source = child.tag == "SOUR" && child.pointer().is_none();
        if inline_media {
            let id = ids.make("M");
            let mut rec = std::mem::replace(&mut node.children[i], Node::with_pointer("OBJE", &id));
            rec.xref = Some(id);
            rec.value = None;
            new_records.push(rec);
            ch.add(INLINE_MEDIA);
        } else if inline_source {
            let id = ids.make("S");
            let old = std::mem::replace(&mut node.children[i], Node::with_pointer("SOUR", &id));
            let mut rec = Node::new("SOUR");
            rec.xref = Some(id);
            if let Some(title) = old.text().filter(|t| !t.trim().is_empty()) {
                rec.children.push(Node::with_text("TITL", title));
            }
            // TEXT belongs to the source record; everything else stays with the citation.
            for c in old.children {
                if c.tag == "TEXT" {
                    rec.children.push(c);
                } else {
                    node.children[i].children.push(c);
                }
            }
            new_records.push(rec);
            ch.add(INLINE_SOURCE);
        }
        fix(&mut node.children[i], &tag, ids, new_records, ch);
    }
}

// ---- Dates ----

fn set_phrase(node: &mut Node, phrase: &str) {
    if node.child("PHRASE").is_none() && !phrase.trim().is_empty() {
        node.children.push(Node::with_text("PHRASE", phrase.trim()));
    }
}

/// CHAN and HEAD dates: always "day month year", so only the capitals can need fixing.
fn exact_date(node: &mut Node, ch: &mut Changes) {
    if let Some(v) = node.text() {
        let fixed = v
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_uppercase();
        if fixed != v {
            node.value = Some(Value::Text(fixed));
            ch.add(DATE_FORM);
        }
    }
}

fn date(node: &mut Node, ch: &mut Changes) {
    let Some(original) = node.text().map(str::to_string) else {
        return;
    };
    let fixed = convert_date(&original);
    if fixed.value == original && fixed.phrase.is_none() {
        return;
    }
    node.value = (!fixed.value.is_empty()).then(|| Value::Text(fixed.value.clone()));
    if let Some(p) = &fixed.phrase {
        set_phrase(node, p);
    }
    ch.add(match fixed.kind {
        DateChange::Calendar => CALENDAR,
        DateChange::Dual => DUAL_YEAR,
        DateChange::Phrase => DATE_PHRASE,
        DateChange::Form => DATE_FORM,
    });
}

#[derive(Debug, PartialEq, Eq)]
enum DateChange {
    Form,
    Calendar,
    Dual,
    Phrase,
}

#[derive(Debug, PartialEq, Eq)]
struct DateFix {
    value: String,
    phrase: Option<String>,
    kind: DateChange,
}

/// Converts a GEDCOM 5.5.x date value to GEDCOM 7.
fn convert_date(original: &str) -> DateFix {
    let trimmed = original.trim();
    let as_phrase = |phrase: &str| DateFix {
        value: String::new(),
        phrase: Some(phrase.to_string()),
        kind: DateChange::Phrase,
    };
    // A whole date phrase: "(about the time of the flood)".
    if let Some(inner) = trimmed.strip_prefix('(').and_then(|t| t.strip_suffix(')')) {
        return as_phrase(inner);
    }
    // "INT 1900 (about 1900)": an interpreted date with the original words.
    let interpreted = trimmed
        .get(..4)
        .filter(|p| p.eq_ignore_ascii_case("INT "))
        .map(|_| &trimmed[4..]);
    let (body, mut phrase) = match interpreted {
        Some(rest) => match rest.find('(') {
            Some(i) => (
                rest[..i].to_uppercase(),
                Some(rest[i + 1..].trim_end_matches(')').trim().to_string()),
            ),
            None => (rest.to_uppercase(), None),
        },
        None => (trimmed.to_uppercase(), None),
    };

    let mut kind = DateChange::Form;
    let mut body = body;
    for (old, new) in [
        ("@#DGREGORIAN@", ""),
        ("@#DJULIAN@", "JULIAN"),
        ("@#DHEBREW@", "HEBREW"),
        ("@#DFRENCH R@", "FRENCH_R"),
    ] {
        if body.contains(old) {
            body = body.replace(old, new);
            kind = DateChange::Calendar;
        }
    }
    let mut dual = false;
    let words: Vec<String> = body
        .split_whitespace()
        .map(|w| match w {
            "B.C." | "BC" | "B.C" => "BCE".to_string(),
            w => match dual_year(w) {
                Some(y) => {
                    dual = true;
                    y.to_string()
                }
                None => w.to_string(),
            },
        })
        .collect();
    let value = words.join(" ");
    if !valid_date(&value) {
        return as_phrase(phrase.as_deref().unwrap_or(trimmed));
    }
    if dual {
        kind = DateChange::Dual;
        phrase.get_or_insert_with(|| without_calendar_markers(trimmed));
    }
    DateFix {
        value,
        phrase,
        kind,
    }
}

/// "@#DJULIAN@ 12 FEB 1699/00" gives "12 FEB 1699/00", for a phrase people read.
fn without_calendar_markers(date: &str) -> String {
    let mut out = String::new();
    let mut rest = date;
    while let Some(i) = rest.find("@#D") {
        out.push_str(&rest[..i]);
        match rest[i + 3..].find('@') {
            Some(j) => rest = &rest[i + 3 + j + 1..],
            None => {
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// "1699/00" gives 1700: the year it was in the calendar that starts in January.
fn dual_year(word: &str) -> Option<u32> {
    let (y, rest) = word.split_once('/')?;
    if y.is_empty()
        || y.len() > 4
        || rest.len() != 2
        || !y.bytes().chain(rest.bytes()).all(|b| b.is_ascii_digit())
    {
        return None;
    }
    y.parse::<u32>().ok().map(|y| y + 1)
}

const GREGORIAN_MONTHS: &[&str] = &[
    "JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG", "SEP", "OCT", "NOV", "DEC",
];
const FRENCH_MONTHS: &[&str] = &[
    "VEND", "BRUM", "FRIM", "NIVO", "PLUV", "VENT", "GERM", "FLOR", "PRAI", "MESS", "THER", "FRUC",
    "COMP",
];
const HEBREW_MONTHS: &[&str] = &[
    "TSH", "CSH", "KSL", "TVT", "SHV", "ADR", "ADS", "NSN", "IYR", "SVN", "TMZ", "AAV", "ELL",
];

fn digits(w: &str) -> bool {
    !w.is_empty() && w.bytes().all(|b| b.is_ascii_digit())
}

/// One date: [calendar] [[day] month] year [BCE].
fn valid_single(words: &[&str]) -> bool {
    let (calendar, words) = match words.first() {
        Some(&c @ ("GREGORIAN" | "JULIAN" | "FRENCH_R" | "HEBREW")) => (c, &words[1..]),
        // Extension calendars can have any months; accept them.
        Some(c) if c.starts_with('_') => return true,
        _ => ("GREGORIAN", words),
    };
    let (words, bce) = match words.split_last() {
        Some((&"BCE", rest)) => (rest, true),
        _ => (words, false),
    };
    if bce && !matches!(calendar, "GREGORIAN" | "JULIAN") {
        return false;
    }
    let months = match calendar {
        "FRENCH_R" => FRENCH_MONTHS,
        "HEBREW" => HEBREW_MONTHS,
        _ => GREGORIAN_MONTHS,
    };
    match words {
        [y] => digits(y),
        [m, y] => months.contains(m) && digits(y),
        [d, m, y] => digits(d) && d.len() <= 2 && months.contains(m) && digits(y),
        _ => false,
    }
}

/// True for a GEDCOM 7 DateValue, with single spaces between words.
fn valid_date(value: &str) -> bool {
    let w: Vec<&str> = value.split(' ').filter(|w| !w.is_empty()).collect();
    let split = |rest: &[&str], word: &str| -> bool {
        match rest.iter().position(|x| *x == word) {
            Some(i) => valid_single(&rest[..i]) && valid_single(&rest[i + 1..]),
            None => false,
        }
    };
    match w.as_slice() {
        [] => true,
        ["FROM", rest @ ..] if rest.contains(&"TO") => split(rest, "TO"),
        [
            "FROM" | "TO" | "BEF" | "AFT" | "ABT" | "CAL" | "EST",
            rest @ ..,
        ] => valid_single(rest),
        ["BET", rest @ ..] => split(rest, "AND"),
        all => valid_single(all),
    }
}

// ---- Ages ----

fn age(node: &mut Node, ch: &mut Changes) {
    let Some(original) = node.text().map(str::to_string) else {
        return;
    };
    let (value, phrase) = match convert_age(&original) {
        Some(fixed) => fixed,
        None => {
            node.value = None;
            set_phrase(node, &original);
            ch.add(AGE_PHRASE);
            return;
        }
    };
    if value != original {
        node.value = Some(Value::Text(value));
        if let Some(p) = phrase {
            set_phrase(node, p);
        }
        ch.add(AGE);
    }
}

/// "CHILD" gives "< 8y" with the phrase "Child"; "<8Y 3M" gives "< 8y 3m".
fn convert_age(original: &str) -> Option<(String, Option<&'static str>)> {
    let upper = original.trim().to_uppercase();
    match upper.as_str() {
        "CHILD" => return Some(("< 8y".into(), Some("Child"))),
        "INFANT" => return Some(("< 1y".into(), Some("Infant"))),
        "STILLBORN" => return Some(("0y".into(), Some("Stillborn"))),
        _ => {}
    }
    let lower = upper.to_lowercase();
    let (bound, rest) = match lower.chars().next() {
        Some(c @ ('<' | '>')) => (Some(c), lower[1..].trim()),
        _ => (None, lower.as_str()),
    };
    let parts: Vec<&str> = rest.split_whitespace().collect();
    let mut last = 0;
    for p in &parts {
        let unit = p.chars().last()?;
        let order = "ymwd".find(unit)? + 1;
        if order <= last || !digits(&p[..p.len() - 1]) {
            return None;
        }
        last = order;
    }
    if parts.is_empty() {
        return None;
    }
    let joined = parts.join(" ");
    Some((
        match bound {
            Some(b) => format!("{b} {joined}"),
            None => joined,
        },
        None,
    ))
}

// ---- Fixed values ----

/// Writes a value in capitals. With `other`, a value not in `allowed` becomes OTHER,
/// with the original kept as a phrase.
fn enumeration(node: &mut Node, allowed: &[&str], other: bool, ch: &mut Changes) {
    let Some(original) = node.text().map(str::to_string) else {
        return;
    };
    let upper = original.trim().to_uppercase();
    if allowed.contains(&upper.as_str()) || upper == "OTHER" {
        if upper != original {
            node.value = Some(Value::Text(upper));
            ch.add(ENUM);
        }
    } else if other {
        node.value = Some(Value::Text("OTHER".into()));
        set_phrase(node, &original);
        ch.add(ENUM_OTHER);
    }
}

fn sex(node: &mut Node, ch: &mut Changes) {
    let Some(v) = node.text() else { return };
    let fixed = match v.trim().to_uppercase().as_str() {
        "M" | "MALE" => "M",
        "F" | "FEMALE" => "F",
        "X" => "X",
        _ => "U",
    };
    if fixed != v {
        node.value = Some(Value::Text(fixed.into()));
        ch.add(ENUM);
    }
}

fn restriction(node: &mut Node, ch: &mut Changes) {
    let Some(v) = node.text() else { return };
    let fixed = v
        .split([',', ' '])
        .filter(|w| !w.is_empty())
        .map(str::to_uppercase)
        .collect::<Vec<_>>()
        .join(", ");
    if fixed != v {
        node.value = Some(Value::Text(fixed));
        ch.add(ENUM);
    }
}

/// RELA text becomes a ROLE; ASSO's TYPE (always INDI in practice) is dropped.
fn association(node: &mut Node, ch: &mut Changes) {
    node.children.retain(|c| c.tag != "TYPE");
    let Some(i) = node.children.iter().position(|c| c.tag == "RELA") else {
        return;
    };
    let rela = node.children[i].text().unwrap_or("").trim().to_string();
    let role = match rela.to_lowercase().as_str() {
        "godfather" | "godmother" | "godparent" | "godp" | "sponsor" => "GODP",
        "witness" | "witn" => "WITN",
        "friend" => "FRIEND",
        "neighbor" | "neighbour" | "nghbr" => "NGHBR",
        "father" | "fath" => "FATH",
        "mother" | "moth" => "MOTH",
        "husband" | "husb" => "HUSB",
        "wife" => "WIFE",
        "child" | "chil" | "son" | "daughter" => "CHIL",
        "parent" => "PARENT",
        "spouse" | "spou" => "SPOU",
        "clergy" | "priest" | "minister" | "pastor" | "rabbi" => "CLERGY",
        "officiator" | "registrar" => "OFFICIATOR",
        _ => "OTHER",
    };
    let mut new = Node::with_text("ROLE", role);
    new.children = std::mem::take(&mut node.children[i].children);
    if !rela.is_empty() && (role == "OTHER" || !rela.eq_ignore_ascii_case(role)) {
        set_phrase(&mut new, &rela);
    }
    node.children[i] = new;
    ch.add(ROLE);
}

// ---- Languages ----

pub(super) const LANGUAGES: &[(&str, &str)] = &[
    ("afrikaans", "af"),
    ("albanian", "sq"),
    ("amharic", "am"),
    ("anglo-saxon", "ang"),
    ("arabic", "ar"),
    ("armenian", "hy"),
    ("assamese", "as"),
    ("basque", "eu"),
    ("belorusian", "be"),
    ("belarusian", "be"),
    ("bengali", "bn"),
    ("braj", "bra"),
    ("breton", "br"),
    ("bulgarian", "bg"),
    ("burmese", "my"),
    ("cantonese", "yue"),
    ("catalan", "ca"),
    ("catalan_spn", "ca"),
    ("chinese", "zh"),
    ("church-slavic", "cu"),
    ("cornish", "kw"),
    ("croatian", "hr"),
    ("czech", "cs"),
    ("danish", "da"),
    ("dogri", "doi"),
    ("dutch", "nl"),
    ("english", "en"),
    ("esperanto", "eo"),
    ("estonian", "et"),
    ("faroese", "fo"),
    ("finnish", "fi"),
    ("french", "fr"),
    ("frisian", "fy"),
    ("gaelic", "gd"),
    ("galician", "gl"),
    ("georgian", "ka"),
    ("german", "de"),
    ("greek", "el"),
    ("gujarati", "gu"),
    ("hawaiian", "haw"),
    ("hebrew", "he"),
    ("hindi", "hi"),
    ("hungarian", "hu"),
    ("icelandic", "is"),
    ("indonesian", "id"),
    ("irish", "ga"),
    ("italian", "it"),
    ("japanese", "ja"),
    ("kannada", "kn"),
    ("khmer", "km"),
    ("konkani", "kok"),
    ("korean", "ko"),
    ("lahnda", "lah"),
    ("lao", "lo"),
    ("latin", "la"),
    ("latvian", "lv"),
    ("lithuanian", "lt"),
    ("luxembourgish", "lb"),
    ("macedonian", "mk"),
    ("maithili", "mai"),
    ("malayalam", "ml"),
    ("maltese", "mt"),
    ("mandrin", "cmn"),
    ("mandarin", "cmn"),
    ("manipuri", "mni"),
    ("manx", "gv"),
    ("marathi", "mr"),
    ("mewari", "mtr"),
    ("navaho", "nv"),
    ("navajo", "nv"),
    ("nepali", "ne"),
    ("norwegian", "no"),
    ("oriya", "or"),
    ("pali", "pi"),
    ("panjabi", "pa"),
    ("punjabi", "pa"),
    ("persian", "fa"),
    ("polish", "pl"),
    ("portuguese", "pt"),
    ("prakrit", "pra"),
    ("pusto", "ps"),
    ("pashto", "ps"),
    ("rajasthani", "raj"),
    ("romanian", "ro"),
    ("russian", "ru"),
    ("sanskrit", "sa"),
    ("serb", "sr"),
    ("serbian", "sr"),
    ("serbo_croa", "sh"),
    ("slovak", "sk"),
    ("slovene", "sl"),
    ("slovenian", "sl"),
    ("spanish", "es"),
    ("swahili", "sw"),
    ("swedish", "sv"),
    ("tagalog", "tl"),
    ("tamil", "ta"),
    ("telugu", "te"),
    ("thai", "th"),
    ("tibetan", "bo"),
    ("turkish", "tr"),
    ("ukrainian", "uk"),
    ("urdu", "ur"),
    ("vietnamese", "vi"),
    ("welsh", "cy"),
    ("wendic", "wen"),
    ("yiddish", "yi"),
];

/// True for something already shaped like a language tag, such as "en" or "pt-BR".
fn is_language_tag(v: &str) -> bool {
    let mut parts = v.split('-');
    let first = parts.next().unwrap_or("");
    (2..=3).contains(&first.len())
        && first.bytes().all(|b| b.is_ascii_lowercase())
        && parts.all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_alphanumeric()))
}

fn language(node: &mut Node, ch: &mut Changes) {
    let Some(v) = node.text().map(|v| v.trim().to_string()) else {
        return;
    };
    if is_language_tag(&v) {
        return;
    }
    let key = v.to_lowercase();
    match LANGUAGES.iter().find(|(name, _)| *name == key) {
        Some((_, code)) => {
            node.value = Some(Value::Text((*code).into()));
            ch.add(LANGUAGE);
        }
        None => {
            node.tag = "_LANG".into();
            ch.add(EXTENSION);
        }
    }
}

// ---- Media ----

pub(super) const MEDIA_TYPES: &[(&str, &str)] = &[
    ("aif", "audio/aiff"),
    ("aiff", "audio/aiff"),
    ("avi", "video/x-msvideo"),
    ("bmp", "image/bmp"),
    ("doc", "application/msword"),
    (
        "docx",
        "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
    ),
    ("gif", "image/gif"),
    ("heic", "image/heic"),
    ("htm", "text/html"),
    ("html", "text/html"),
    ("jpe", "image/jpeg"),
    ("jpeg", "image/jpeg"),
    ("jpg", "image/jpeg"),
    ("m4a", "audio/mp4"),
    ("mov", "video/quicktime"),
    ("mp3", "audio/mpeg"),
    ("mp4", "video/mp4"),
    ("mpeg", "video/mpeg"),
    ("mpg", "video/mpeg"),
    ("odt", "application/vnd.oasis.opendocument.text"),
    ("pdf", "application/pdf"),
    ("png", "image/png"),
    ("rtf", "application/rtf"),
    ("svg", "image/svg+xml"),
    ("tif", "image/tiff"),
    ("tiff", "image/tiff"),
    ("txt", "text/plain"),
    ("wav", "audio/wav"),
    ("webp", "image/webp"),
];

fn media_type_for(format: &str) -> Option<&'static str> {
    let key = format.trim().trim_start_matches('.').to_lowercase();
    MEDIA_TYPES
        .iter()
        .find(|(ext, _)| *ext == key)
        .map(|(_, t)| *t)
}

/// FORM "jpg" becomes "image/jpeg". Without a known format, the file name decides.
fn media_type(form: &mut Node, path: Option<&str>, ch: &mut Changes) {
    let current = form.text().unwrap_or("").trim().to_string();
    if current.contains('/') {
        return;
    }
    let from_path = path.and_then(|p| p.rsplit_once('.')).map(|(_, ext)| ext);
    let new = media_type_for(&current)
        .or_else(|| from_path.and_then(media_type_for))
        .unwrap_or("application/octet-stream");
    form.value = Some(Value::Text(new.into()));
    ch.add(MEDIA_TYPE);
}

/// Puts a media record in the GEDCOM 7 shape: FORM and TITL go under each FILE,
/// and every FILE has a FORM.
fn media_record(rec: &mut Node, ch: &mut Changes) {
    let form = rec
        .children
        .iter()
        .position(|c| c.tag == "FORM")
        .map(|i| rec.children.remove(i));
    let title = rec
        .children
        .iter()
        .position(|c| c.tag == "TITL")
        .map(|i| rec.children.remove(i));
    for file in rec.children.iter_mut().filter(|c| c.tag == "FILE") {
        let path = file.text().map(str::to_string);
        match file.child_mut("FORM") {
            // FORM's TYPE (5.5.1) is renamed to MEDI by `fix` afterwards.
            Some(f) => media_type(f, path.as_deref(), ch),
            None => {
                let mut f = form.clone().unwrap_or_else(|| Node::new("FORM"));
                media_type(&mut f, path.as_deref(), ch);
                file.children.insert(0, f);
            }
        }
        if let Some(t) = &title
            && file.child("TITL").is_none()
        {
            file.children.push(t.clone());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn up(text: &str) -> (String, Report) {
        let mut doc = Document::from_text(text).unwrap();
        let report = upgrade(&mut doc);
        (doc.to_text(), report)
    }

    #[test]
    fn header_becomes_gedcom_7() {
        let (out, r) = up(
            "0 HEAD\n1 GEDC\n2 VERS 5.5.1\n2 FORM LINEAGE-LINKED\n1 CHAR ANSEL\n1 FILE old.ged\n1 LANG English\n0 TRLR\n",
        );
        assert_eq!(out, "0 HEAD\n1 GEDC\n2 VERS 7.0\n1 LANG en\n0 TRLR\n");
        assert_eq!(r.from_version, "5.5.1");
        assert!(Document::from_text(&out).unwrap().is_gedcom7());
    }

    #[test]
    fn header_without_gedc_gets_one() {
        let (out, r) = up("0 HEAD\n1 SOUR OLDAPP\n0 TRLR\n");
        assert_eq!(out, "0 HEAD\n1 GEDC\n2 VERS 7.0\n1 SOUR OLDAPP\n0 TRLR\n");
        assert_eq!(r.from_version, "unknown");
    }

    #[test]
    fn dates() {
        let cases = [
            ("12 Mar 1890", "12 MAR 1890", None),
            ("abt 1900", "ABT 1900", None),
            ("@#DJULIAN@ 5 MAR 1700", "JULIAN 5 MAR 1700", None),
            (
                "BET @#DJULIAN@ 1700 AND 1710",
                "BET JULIAN 1700 AND 1710",
                None,
            ),
            ("@#DGREGORIAN@ 1 JAN 1900", "1 JAN 1900", None),
            ("@#DFRENCH R@ 1 VEND 12", "FRENCH_R 1 VEND 12", None),
            ("30 JAN 1649/50", "30 JAN 1650", Some("30 JAN 1649/50")),
            (
                "@#DJULIAN@ 12 Feb 1699/00",
                "JULIAN 12 FEB 1700",
                Some("12 Feb 1699/00"),
            ),
            ("44 B.C.", "44 BCE", None),
            (
                "INT 1900 (about the time of the war)",
                "1900",
                Some("about the time of the war"),
            ),
            ("(after the flood)", "", Some("after the flood")),
            ("Christmas 1890", "", Some("Christmas 1890")),
            ("@#DROMAN@ 1 MAR 753", "", Some("@#DROMAN@ 1 MAR 753")),
            ("FROM 1900 TO 1910", "FROM 1900 TO 1910", None),
            ("from 1900", "FROM 1900", None),
        ];
        for (input, value, phrase) in cases {
            let f = convert_date(input);
            assert_eq!(f.value, value, "{input}");
            assert_eq!(f.phrase.as_deref(), phrase, "{input}");
        }
    }

    #[test]
    fn date_phrase_is_written_under_the_date() {
        let (out, _) = up("0 HEAD\n0 @I1@ INDI\n1 BIRT\n2 DATE Christmas 1890\n0 TRLR\n");
        assert!(
            out.contains("1 BIRT\n2 DATE\n3 PHRASE Christmas 1890\n"),
            "{out}"
        );
    }

    #[test]
    fn calendar_escape_no_longer_gets_doubled_at_sign() {
        // Before the upgrade this saved as "@@#DJULIAN@…" (see the known issue in the notes).
        let (out, _) = up("0 HEAD\n0 @I1@ INDI\n1 BIRT\n2 DATE @#DJULIAN@ 1700\n0 TRLR\n");
        assert!(out.contains("2 DATE JULIAN 1700\n"), "{out}");
        assert!(!out.contains("@@"));
    }

    #[test]
    fn ages() {
        assert_eq!(convert_age("CHILD"), Some(("< 8y".into(), Some("Child"))));
        assert_eq!(convert_age("<8Y 3M"), Some(("< 8y 3m".into(), None)));
        assert_eq!(convert_age("> 70y"), Some(("> 70y".into(), None)));
        assert_eq!(convert_age("34y 2d"), Some(("34y 2d".into(), None)));
        assert_eq!(convert_age("about 30"), None);
        assert_eq!(convert_age("3m 2y"), None, "units in the wrong order");
    }

    #[test]
    fn shared_notes_become_snote() {
        let (out, r) = up(
            "0 HEAD\n0 @I1@ INDI\n1 NOTE @N1@\n1 NOTE inline text\n0 @N1@ NOTE Shared\n0 TRLR\n",
        );
        assert!(out.contains("1 SNOTE @N1@\n1 NOTE inline text\n"), "{out}");
        assert!(out.contains("0 @N1@ SNOTE Shared\n"), "{out}");
        assert_eq!(r.changes, vec![format!("{SHARED_NOTE}: 2")]);
    }

    #[test]
    fn ids_are_made_valid_with_their_pointers() {
        let (out, _) = up(
            "0 HEAD\n0 @i-1@ INDI\n1 FAMS @f1@\n0 @I_1@ INDI\n0 @f1@ FAM\n1 HUSB @i-1@\n0 TRLR\n",
        );
        assert!(out.contains("0 @I_1_2@ INDI\n1 FAMS @F1@\n"), "{out}");
        assert!(out.contains("0 @F1@ FAM\n1 HUSB @I_1_2@\n"), "{out}");
        let doc = Document::from_text(&out).unwrap();
        assert!(doc.check().is_empty(), "{:?}", doc.check());
    }

    #[test]
    fn inline_source_becomes_a_record() {
        let (out, _) = up(
            "0 HEAD\n0 @I1@ INDI\n1 BIRT\n2 SOUR Parish register, St Mary\n3 TEXT Baptised 3 May\n3 NOTE seen 1998\n0 TRLR\n",
        );
        assert!(
            out.contains("2 SOUR @S1@\n3 NOTE seen 1998\n"),
            "citation keeps its note: {out}"
        );
        assert!(
            out.contains(
                "0 @S1@ SOUR\n1 TITL Parish register, St Mary\n1 TEXT Baptised 3 May\n0 TRLR\n"
            ),
            "{out}"
        );
    }

    #[test]
    fn inline_media_becomes_a_record_with_media_type() {
        // 5.5.1 shape: FORM under FILE, TYPE under FORM.
        let (out, _) = up(
            "0 HEAD\n0 @I1@ INDI\n1 OBJE\n2 FILE photos/ann.jpg\n3 FORM jpg\n4 TYPE photo\n2 TITL Ann aged 20\n0 TRLR\n",
        );
        assert!(out.contains("1 OBJE @M1@\n"), "{out}");
        assert!(
            out.contains(
                "0 @M1@ OBJE\n1 FILE photos/ann.jpg\n2 FORM image/jpeg\n3 MEDI PHOTO\n2 TITL Ann aged 20\n"
            ),
            "{out}"
        );
        // 5.5 shape: FORM and TITL beside FILE.
        let (out, _) = up("0 HEAD\n0 @O1@ OBJE\n1 FORM PNG\n1 TITL Map\n1 FILE map.png\n0 TRLR\n");
        assert!(
            out.contains("0 @O1@ OBJE\n1 FILE map.png\n2 FORM image/png\n2 TITL Map\n"),
            "{out}"
        );
    }

    #[test]
    fn file_without_form_gets_one_from_its_name() {
        let (out, _) = up("0 HEAD\n0 @O1@ OBJE\n1 FILE scans/will.PDF\n0 TRLR\n");
        assert!(
            out.contains("1 FILE scans/will.PDF\n2 FORM application/pdf\n"),
            "{out}"
        );
    }

    #[test]
    fn fixed_values() {
        let (out, _) = up(
            "0 HEAD\n0 @I1@ INDI\n1 NAME Ann /Lee/\n2 TYPE married\n1 NAME Nan\n2 TYPE nickname\n1 SEX f\n1 RESN locked\n1 FAMC @F1@\n2 PEDI adopted\n0 TRLR\n",
        );
        assert!(out.contains("2 TYPE MARRIED\n"), "{out}");
        assert!(out.contains("2 TYPE OTHER\n3 PHRASE nickname\n"), "{out}");
        assert!(out.contains("1 SEX F\n"));
        assert!(out.contains("1 RESN LOCKED\n"));
        assert!(out.contains("2 PEDI ADOPTED\n"));
    }

    #[test]
    fn removed_tags_become_extensions() {
        let (out, _) = up(
            "0 HEAD\n1 SUBN @U1@\n0 @I1@ INDI\n1 RIN 12\n1 AFN 9X\n1 EMAI a@b.org\n0 @U1@ SUBN\n0 TRLR\n",
        );
        assert!(out.contains("1 _SUBN @U1@\n"), "{out}");
        assert!(
            out.contains("1 _RIN 12\n1 _AFN 9X\n1 EMAIL a@b.org\n"),
            "{out}"
        );
        assert!(out.contains("0 @U1@ _SUBN\n"), "{out}");
    }

    #[test]
    fn association_rela_becomes_role() {
        let (out, _) = up(
            "0 HEAD\n0 @I1@ INDI\n1 ASSO @I2@\n2 TYPE INDI\n2 RELA Godfather\n1 ASSO @I3@\n2 RELA Best man\n0 TRLR\n",
        );
        assert!(
            out.contains("1 ASSO @I2@\n2 ROLE GODP\n3 PHRASE Godfather\n"),
            "{out}"
        );
        assert!(
            out.contains("1 ASSO @I3@\n2 ROLE OTHER\n3 PHRASE Best man\n"),
            "{out}"
        );
    }

    #[test]
    fn gedcom7_data_is_left_alone() {
        let text = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/family.ged"
        ))
        .unwrap();
        let mut doc = Document::from_text(&text).unwrap();
        let before = doc.to_text();
        let report = upgrade(&mut doc);
        assert_eq!(doc.to_text(), before);
        assert!(report.changes.is_empty(), "{:?}", report.changes);
    }

    #[test]
    fn the_sample_551_file_upgrades_cleanly() {
        let text = include_str!("../../tests/fixtures/family-551.ged");
        let mut doc = Document::from_text(text).unwrap();
        let people_before = doc.people().len();
        let report = upgrade(&mut doc);
        assert!(!report.changes.is_empty());
        let out = doc.to_text();
        let again = Document::from_text(&out).unwrap();
        assert!(again.is_gedcom7());
        assert_eq!(again.people().len(), people_before);
        assert!(again.check().is_empty(), "{:?}", again.check());
        assert!(!out.contains("CONC"), "{out}");
        assert!(!out.contains("@@#D"), "{out}");
        // A second upgrade changes nothing.
        let mut twice = again.clone();
        assert!(upgrade(&mut twice).changes.is_empty());
    }
}

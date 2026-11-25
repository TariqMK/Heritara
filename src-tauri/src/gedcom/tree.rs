//! A family tree held as GEDCOM 7: typed views of people and families, and edits that
//! change only the fields Heritara knows, leaving every other structure as it was.

use std::fmt;

use serde::{Deserialize, Serialize};

use super::date::{self, DateInput};
use super::node::{self, Node, ParseError, Value};

pub const GEDCOM_VERSION: &str = "7.0";
const VOID: &str = "VOID";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Sex {
    /// Male
    M,
    /// Female
    F,
    /// Does not fit the typical definition of only male or only female
    X,
    /// Unknown
    U,
}

impl Sex {
    fn from_code(code: &str) -> Option<Sex> {
        match code.trim() {
            "M" => Some(Sex::M),
            "F" => Some(Sex::F),
            "X" => Some(Sex::X),
            "U" => Some(Sex::U),
            _ => None,
        }
    }

    fn code(self) -> &'static str {
        match self {
            Sex::M => "M",
            Sex::F => "F",
            Sex::X => "X",
            Sex::U => "U",
        }
    }
}

/// A date and place. Dates read from the file keep GEDCOM's form, like "ABT 1890".
/// Dates typed in the editor are converted to that form when saved.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Event {
    pub date: String,
    pub place: String,
    /// True when the date is free text Heritara can't read as a date (a GEDCOM date phrase).
    #[serde(default, skip_deserializing)]
    pub date_is_text: bool,
}

impl Event {
    fn is_empty(&self) -> bool {
        self.date.trim().is_empty() && self.place.trim().is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Person {
    pub id: String,
    pub given: String,
    pub surname: String,
    pub sex: Option<Sex>,
    pub birth: Option<Event>,
    pub death: Option<Event>,
    pub birth_year: Option<u32>,
    pub death_year: Option<u32>,
    /// Families this person is a child in (FAMC).
    pub parent_families: Vec<String>,
    /// Families this person is a partner in (FAMS).
    pub partner_families: Vec<String>,
}

/// The fields the person editor changes. Everything else in the record is kept.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PersonEdit {
    pub given: String,
    pub surname: String,
    pub sex: Option<Sex>,
    pub birth: Event,
    pub death: Event,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Family {
    pub id: String,
    pub partners: Vec<String>,
    pub children: Vec<String>,
    pub marriage: Option<Event>,
}

/// Why an edit was refused, written for the user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditError {
    NotFound(String),
    FamilyFull(String),
    AlreadyInFamily { person: String, family: String },
    NotInFamily { person: String, family: String },
    SamePerson,
}

impl fmt::Display for EditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EditError::NotFound(id) => {
                write!(f, "No person or family with id {id} is in this tree.")
            }
            EditError::FamilyFull(id) => write!(f, "Family {id} already has two partners."),
            EditError::AlreadyInFamily { person, family } => {
                write!(f, "{person} is already in family {family}.")
            }
            EditError::NotInFamily { person, family } => {
                write!(f, "{person} is not in family {family}.")
            }
            EditError::SamePerson => write!(f, "A person can't be their own relative."),
        }
    }
}

impl std::error::Error for EditError {}

/// Splits a GEDCOM name like "Mary Ann /Smith/ Jr." into given name, surname and suffix.
pub fn split_name(value: &str) -> (String, String, String) {
    let mut parts = value.splitn(3, '/');
    let given = parts.next().unwrap_or("").trim().to_string();
    match (parts.next(), parts.next()) {
        (Some(surname), rest) => (
            given,
            surname.trim().to_string(),
            rest.unwrap_or("").trim().to_string(),
        ),
        (None, _) => (given, String::new(), String::new()),
    }
}

pub fn join_name(given: &str, surname: &str, suffix: &str) -> String {
    let mut out = given.trim().to_string();
    if !surname.trim().is_empty() {
        if !out.is_empty() {
            out.push(' ');
        }
        out.push('/');
        out.push_str(surname.trim());
        out.push('/');
    }
    if !suffix.is_empty() {
        out.push(' ');
        out.push_str(suffix);
    }
    out
}

fn read_event(record: &Node, tag: &str) -> Option<Event> {
    let e = record.child(tag)?;
    let date_node = e.child("DATE");
    let value = date_node.and_then(Node::text).unwrap_or("").trim();
    let phrase = date_node.and_then(|d| d.child_text("PHRASE"));
    let (date, date_is_text) = match (value, phrase) {
        ("", Some(p)) => (p.to_string(), true),
        (v, _) => (v.to_string(), false),
    };
    Some(Event {
        date,
        place: e.child_text("PLAC").unwrap_or("").to_string(),
        date_is_text,
    })
}

/// Sets an event's DATE from typed text. Leaves it alone when the text is what is
/// already shown, so dates from other apps are never rewritten by accident.
fn write_date(event: &mut Node, typed: &str) {
    let shown = {
        let d = event.child("DATE");
        let v = d.and_then(Node::text).unwrap_or("").trim();
        match (v, d.and_then(|d| d.child_text("PHRASE"))) {
            ("", Some(p)) => p.to_string(),
            (v, _) => v.to_string(),
        }
    };
    if typed.trim() == shown {
        return;
    }
    match date::normalize(typed) {
        DateInput::Empty => event.children.retain(|c| c.tag != "DATE"),
        DateInput::Date(d) => {
            let was_phrase_only = event.child("DATE").is_some_and(|n| n.value.is_none());
            match event.child_mut("DATE") {
                Some(n) => {
                    n.value = Some(Value::Text(d));
                    if was_phrase_only {
                        n.children.retain(|c| c.tag != "PHRASE");
                    }
                }
                None => event.children.insert(0, Node::with_text("DATE", &d)),
            }
        }
        DateInput::Phrase(p) => {
            if event.child("DATE").is_none() {
                event.children.insert(0, Node::new("DATE"));
            }
            let n = event.child_mut("DATE").expect("DATE exists");
            n.value = None;
            n.set_child_text("PHRASE", &p);
        }
    }
}

/// Sets the first `tag` event's DATE and PLAC. Removes the event when nothing is left in it.
fn write_event(record: &mut Node, tag: &str, event: &Event) {
    if record.child(tag).is_none() {
        if event.is_empty() {
            return;
        }
        record.children.push(Node::new(tag));
    }
    let e = record.child_mut(tag).expect("event exists");
    write_date(e, &event.date);
    e.set_child_text("PLAC", event.place.trim());
    // "1 DEAT Y" means the event happened with no details: keep it.
    if e.children.is_empty() && e.value.is_none() {
        let i = record.children.iter().position(|c| c.tag == tag).unwrap();
        record.children.remove(i);
    }
}

fn pointers(record: &Node, tag: &str) -> Vec<String> {
    record
        .children_with(tag)
        .filter_map(Node::pointer)
        .filter(|p| *p != VOID)
        .map(str::to_string)
        .collect()
}

fn has_pointer(record: &Node, tag: &str, id: &str) -> bool {
    record.children_with(tag).any(|c| c.pointer() == Some(id))
}

fn remove_pointer(record: &mut Node, tag: &str, id: &str) {
    record
        .children
        .retain(|c| !(c.tag == tag && c.pointer() == Some(id)));
}

/// A whole GEDCOM dataset: HEAD, the records, and TRLR.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Document {
    roots: Vec<Node>,
}

impl Document {
    /// A new, empty GEDCOM 7 tree written by Heritara.
    pub fn new(app_version: &str) -> Self {
        let mut head = Node::new("HEAD");
        let mut gedc = Node::new("GEDC");
        gedc.children.push(Node::with_text("VERS", GEDCOM_VERSION));
        head.children.push(gedc);
        let mut sour = Node::with_text("SOUR", "HERITARA");
        sour.children.push(Node::with_text("VERS", app_version));
        sour.children.push(Node::with_text("NAME", "Heritara"));
        head.children.push(sour);
        Document {
            roots: vec![head, Node::new("TRLR")],
        }
    }

    pub fn from_text(text: &str) -> Result<Self, ParseError> {
        let roots = node::parse(text)?;
        if roots.first().map(|n| n.tag.as_str()) != Some("HEAD") {
            return Err(ParseError {
                line: 1,
                message: "the file doesn't start with a GEDCOM header (0 HEAD)".into(),
            });
        }
        let mut doc = Document { roots };
        if doc.roots.last().map(|n| n.tag.as_str()) != Some("TRLR") {
            doc.roots.push(Node::new("TRLR"));
        }
        Ok(doc)
    }

    pub fn to_text(&self) -> String {
        node::write(&self.roots)
    }

    /// HEAD, the records and TRLR, for the GEDCOM 5.5.1 export.
    pub(super) fn roots(&self) -> &[Node] {
        &self.roots
    }

    /// HEAD, the records and TRLR, for the upgrade step that rewrites older files.
    pub(super) fn roots_mut(&mut self) -> &mut Vec<Node> {
        &mut self.roots
    }

    /// The GEDCOM version in the header, for example "7.0" or "5.5.1".
    pub fn version(&self) -> Option<&str> {
        self.roots[0].child("GEDC")?.child_text("VERS")
    }

    pub fn is_gedcom7(&self) -> bool {
        self.version()
            .is_some_and(|v| v.trim() == "7" || v.trim().starts_with("7."))
    }

    fn records(&self) -> impl Iterator<Item = &Node> {
        self.roots
            .iter()
            .filter(|n| n.tag != "HEAD" && n.tag != "TRLR")
    }

    fn record(&self, tag: &str, id: &str) -> Result<&Node, EditError> {
        self.records()
            .find(|n| n.tag == tag && n.xref.as_deref() == Some(id))
            .ok_or_else(|| EditError::NotFound(id.to_string()))
    }

    fn record_mut(&mut self, tag: &str, id: &str) -> Result<&mut Node, EditError> {
        self.roots
            .iter_mut()
            .find(|n| n.tag == tag && n.xref.as_deref() == Some(id))
            .ok_or_else(|| EditError::NotFound(id.to_string()))
    }

    /// The next free id like "I12", one above the highest id with this prefix and a number.
    fn next_id(&self, prefix: &str) -> String {
        let mut highest = 0u64;
        for n in &self.roots {
            n.walk(&mut |node| {
                if let Some(n) = node
                    .xref
                    .as_deref()
                    .and_then(|x| x.strip_prefix(prefix))
                    .and_then(|d| d.parse::<u64>().ok())
                {
                    highest = highest.max(n);
                }
            });
        }
        format!("{prefix}{}", highest + 1)
    }

    fn insert_record(&mut self, record: Node) {
        let at = self
            .roots
            .iter()
            .rposition(|n| n.tag == "TRLR")
            .unwrap_or(self.roots.len());
        self.roots.insert(at, record);
    }

    fn person_view(record: &Node) -> Person {
        let (given, surname, _) = split_name(record.child_text("NAME").unwrap_or(""));
        let birth = read_event(record, "BIRT");
        let death = read_event(record, "DEAT");
        let year = |e: &Option<Event>| {
            e.as_ref()
                .filter(|e| !e.date_is_text)
                .and_then(|e| date::first_year(&e.date))
        };
        Person {
            id: record.xref.clone().unwrap_or_default(),
            given,
            surname,
            sex: record.child_text("SEX").and_then(Sex::from_code),
            birth_year: year(&birth),
            death_year: year(&death),
            birth,
            death,
            parent_families: pointers(record, "FAMC"),
            partner_families: pointers(record, "FAMS"),
        }
    }

    fn family_view(record: &Node) -> Family {
        let mut partners = pointers(record, "HUSB");
        partners.extend(pointers(record, "WIFE"));
        Family {
            id: record.xref.clone().unwrap_or_default(),
            partners,
            children: pointers(record, "CHIL"),
            marriage: read_event(record, "MARR"),
        }
    }

    pub fn people(&self) -> Vec<Person> {
        self.records()
            .filter(|n| n.tag == "INDI" && n.xref.is_some())
            .map(Self::person_view)
            .collect()
    }

    pub fn person(&self, id: &str) -> Result<Person, EditError> {
        self.record("INDI", id).map(Self::person_view)
    }

    pub fn families(&self) -> Vec<Family> {
        self.records()
            .filter(|n| n.tag == "FAM" && n.xref.is_some())
            .map(Self::family_view)
            .collect()
    }

    pub fn family(&self, id: &str) -> Result<Family, EditError> {
        self.record("FAM", id).map(Self::family_view)
    }

    /// Adds a person and returns their new id.
    pub fn add_person(&mut self, edit: &PersonEdit) -> String {
        let id = self.next_id("I");
        let mut record = Node::new("INDI");
        record.xref = Some(id.clone());
        self.insert_record(record);
        self.update_person(&id, edit)
            .expect("record was just added");
        id
    }

    /// Changes a person's name, sex, birth and death. Other data in the record is kept,
    /// including name parts, sources and notes.
    pub fn update_person(&mut self, id: &str, edit: &PersonEdit) -> Result<(), EditError> {
        let record = self.record_mut("INDI", id)?;

        let old_name = record.child_text("NAME").unwrap_or("").to_string();
        let (_, _, suffix) = split_name(&old_name);
        let new_name = join_name(&edit.given, &edit.surname, &suffix);
        record.set_child_text("NAME", &new_name);
        if let Some(name) = record.child_mut("NAME") {
            // Keep the optional name pieces in step, but only where the file already has them.
            if name.child("GIVN").is_some() {
                name.set_child_text("GIVN", edit.given.trim());
            }
            if name.child("SURN").is_some() {
                name.set_child_text("SURN", edit.surname.trim());
            }
        }

        record.set_child_text("SEX", edit.sex.map(Sex::code).unwrap_or(""));
        write_event(record, "BIRT", &edit.birth);
        write_event(record, "DEAT", &edit.death);
        Ok(())
    }

    /// Removes a person and every family link to them. Any other pointer to them
    /// (for example an association) becomes @VOID@, as GEDCOM 7 asks.
    pub fn remove_person(&mut self, id: &str) -> Result<(), EditError> {
        self.record("INDI", id)?;
        self.roots
            .retain(|n| !(n.tag == "INDI" && n.xref.as_deref() == Some(id)));
        for record in &mut self.roots {
            if record.tag == "FAM" {
                for tag in ["HUSB", "WIFE", "CHIL"] {
                    remove_pointer(record, tag, id);
                }
            }
            record.walk_mut(&mut |n| {
                if n.pointer() == Some(id) {
                    n.value = Some(Value::Pointer(VOID.to_string()));
                }
            });
        }
        Ok(())
    }

    /// Adds a family with up to two partners and returns its id.
    pub fn add_family(&mut self, partners: &[&str]) -> Result<String, EditError> {
        for p in partners {
            self.record("INDI", p)?;
        }
        if partners.len() > 2 {
            return Err(EditError::FamilyFull("new family".into()));
        }
        let id = self.next_id("F");
        let mut record = Node::new("FAM");
        record.xref = Some(id.clone());
        self.insert_record(record);
        for p in partners {
            self.add_partner(&id, p)?;
        }
        Ok(id)
    }

    /// Adds a partner to a family. Uses HUSB for sex M and WIFE for sex F where that place
    /// is free, otherwise the free place.
    pub fn add_partner(&mut self, family: &str, person: &str) -> Result<(), EditError> {
        let sex = self.person(person)?.sex;
        let fam = self.record("FAM", family)?;
        if has_pointer(fam, "HUSB", person) || has_pointer(fam, "WIFE", person) {
            return Err(EditError::AlreadyInFamily {
                person: person.into(),
                family: family.into(),
            });
        }
        let taken = |tag| !pointers(fam, tag).is_empty();
        let preferred = if sex == Some(Sex::F) {
            ["WIFE", "HUSB"]
        } else {
            ["HUSB", "WIFE"]
        };
        let tag = preferred
            .into_iter()
            .find(|t| !taken(t))
            .ok_or_else(|| EditError::FamilyFull(family.into()))?;

        let fam = self.record_mut("FAM", family)?;
        // Replace a @VOID@ placeholder in that place, if there is one.
        remove_pointer(fam, tag, VOID);
        let at = fam
            .children
            .iter()
            .position(|c| c.tag == "CHIL")
            .unwrap_or(fam.children.len());
        fam.children.insert(at, Node::with_pointer(tag, person));

        let indi = self.record_mut("INDI", person)?;
        if !has_pointer(indi, "FAMS", family) {
            indi.children.push(Node::with_pointer("FAMS", family));
        }
        Ok(())
    }

    pub fn add_child(&mut self, family: &str, child: &str) -> Result<(), EditError> {
        self.record("INDI", child)?;
        let fam = self.record_mut("FAM", family)?;
        if has_pointer(fam, "CHIL", child) {
            return Err(EditError::AlreadyInFamily {
                person: child.into(),
                family: family.into(),
            });
        }
        fam.children.push(Node::with_pointer("CHIL", child));
        let indi = self.record_mut("INDI", child)?;
        if !has_pointer(indi, "FAMC", family) {
            indi.children.push(Node::with_pointer("FAMC", family));
        }
        Ok(())
    }

    /// Takes a partner or child out of a family, on both sides of the link.
    pub fn remove_from_family(&mut self, family: &str, person: &str) -> Result<(), EditError> {
        self.record("INDI", person)?;
        let fam = self.record_mut("FAM", family)?;
        let present = ["HUSB", "WIFE", "CHIL"]
            .iter()
            .any(|t| has_pointer(fam, t, person));
        if !present {
            return Err(EditError::NotInFamily {
                person: person.into(),
                family: family.into(),
            });
        }
        for tag in ["HUSB", "WIFE", "CHIL"] {
            remove_pointer(fam, tag, person);
        }
        let indi = self.record_mut("INDI", person)?;
        remove_pointer(indi, "FAMS", family);
        remove_pointer(indi, "FAMC", family);
        Ok(())
    }

    /// Adds `parent` as a parent of `child`. Uses the child's parent family when it has a
    /// free place, otherwise starts a new family. Returns the family id.
    pub fn add_parent(&mut self, child: &str, parent: &str) -> Result<String, EditError> {
        if child == parent {
            return Err(EditError::SamePerson);
        }
        self.record("INDI", parent)?;
        let families = self.person(child)?.parent_families;
        for f in &families {
            if self.family(f)?.partners.iter().any(|p| p == parent) {
                return Err(EditError::AlreadyInFamily {
                    person: parent.into(),
                    family: f.clone(),
                });
            }
        }
        for f in &families {
            if self.family(f)?.partners.len() < 2 {
                self.add_partner(f, parent)?;
                return Ok(f.clone());
            }
        }
        let fam = self.add_family(&[parent])?;
        self.add_child(&fam, child)?;
        Ok(fam)
    }

    /// Makes two people partners. Uses a family where `person` has no partner yet,
    /// otherwise starts a new family. Returns the family id.
    pub fn add_partner_of(&mut self, person: &str, partner: &str) -> Result<String, EditError> {
        if person == partner {
            return Err(EditError::SamePerson);
        }
        self.record("INDI", partner)?;
        let families = self.person(person)?.partner_families;
        for f in &families {
            if self.family(f)?.partners.iter().any(|p| p == partner) {
                return Err(EditError::AlreadyInFamily {
                    person: partner.into(),
                    family: f.clone(),
                });
            }
        }
        for f in &families {
            if self.family(f)?.partners.len() < 2 {
                self.add_partner(f, partner)?;
                return Ok(f.clone());
            }
        }
        self.add_family(&[person, partner])
    }

    /// Adds `child` to one of `parent`'s families: `family` when given, otherwise their
    /// first family, or a new one if they have none. Returns the family id.
    pub fn add_child_of(
        &mut self,
        parent: &str,
        child: &str,
        family: Option<&str>,
    ) -> Result<String, EditError> {
        if parent == child {
            return Err(EditError::SamePerson);
        }
        self.record("INDI", child)?;
        let families = self.person(parent)?.partner_families;
        let fam = match family {
            Some(f) if families.iter().any(|x| x == f) => f.to_string(),
            Some(f) => {
                return Err(EditError::NotInFamily {
                    person: parent.into(),
                    family: f.into(),
                });
            }
            None => match families.first() {
                Some(f) => f.clone(),
                None => self.add_family(&[parent])?,
            },
        };
        self.add_child(&fam, child)?;
        Ok(fam)
    }

    /// Removes a person from a family, then removes the family if nothing is left in it.
    pub fn unlink(&mut self, family: &str, person: &str) -> Result<(), EditError> {
        self.remove_from_family(family, person)?;
        let empty = self.record("FAM", family)?.children.iter().all(|c| {
            matches!(c.tag.as_str(), "HUSB" | "WIFE" | "CHIL") && c.pointer() == Some(VOID)
        });
        if empty {
            self.roots
                .retain(|n| !(n.tag == "FAM" && n.xref.as_deref() == Some(family)));
        }
        Ok(())
    }

    /// Sets a family's marriage date and place. Empty values remove them.
    pub fn set_marriage(&mut self, family: &str, event: &Event) -> Result<(), EditError> {
        let record = self.record_mut("FAM", family)?;
        write_event(record, "MARR", event);
        Ok(())
    }

    /// Problems worth logging after opening a file: repeated ids, pointers to records that
    /// don't exist, and family links that are only on one side.
    pub fn check(&self) -> Vec<String> {
        let mut issues = Vec::new();
        let mut ids = std::collections::HashSet::new();
        for r in self.records() {
            if let Some(x) = &r.xref
                && !ids.insert(x.as_str())
            {
                issues.push(format!("The id {x} is used by more than one record."));
            }
        }
        for r in self.records() {
            r.walk(&mut |n| {
                if let Some(p) = n.pointer()
                    && p != VOID
                    && !ids.contains(p)
                {
                    issues.push(format!(
                        "{} {} points to {p}, which isn't in the file.",
                        r.tag,
                        r.xref.as_deref().unwrap_or("?")
                    ));
                }
            });
        }
        for fam in self.records().filter(|r| r.tag == "FAM") {
            let fid = fam.xref.as_deref().unwrap_or("?");
            for (tag, back) in [("HUSB", "FAMS"), ("WIFE", "FAMS"), ("CHIL", "FAMC")] {
                for p in pointers(fam, tag) {
                    if let Ok(indi) = self.record("INDI", &p)
                        && !has_pointer(indi, back, fid)
                    {
                        issues.push(format!("{fid} lists {p}, but {p} has no {back} link back."));
                    }
                }
            }
        }
        issues
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = include_str!("../../tests/fixtures/family.ged");

    fn sample() -> Document {
        Document::from_text(SAMPLE).unwrap()
    }

    fn edit(given: &str, surname: &str, sex: Option<Sex>) -> PersonEdit {
        PersonEdit {
            given: given.into(),
            surname: surname.into(),
            sex,
            ..Default::default()
        }
    }

    #[test]
    fn sample_round_trips_byte_for_byte() {
        assert_eq!(sample().to_text(), SAMPLE);
    }

    #[test]
    fn sample_has_no_problems() {
        let doc = sample();
        assert!(doc.is_gedcom7());
        assert_eq!(doc.check(), Vec::<String>::new());
    }

    #[test]
    fn reads_people_and_families() {
        let doc = sample();
        let people = doc.people();
        assert_eq!(people.len(), 4);
        let arthur = doc.person("I1").unwrap();
        assert_eq!(
            (arthur.given.as_str(), arthur.surname.as_str()),
            ("Arthur", "Penrose")
        );
        assert_eq!(arthur.sex, Some(Sex::M));
        assert_eq!(
            arthur.birth,
            Some(Event {
                date: "12 MAR 1890".into(),
                place: "Bristol, England".into(),
                ..Default::default()
            })
        );
        assert_eq!(arthur.partner_families, vec!["F1"]);
        let fam = doc.family("F1").unwrap();
        assert_eq!(fam.partners, vec!["I1", "I2"]);
        assert_eq!(fam.children, vec!["I3"]);
        assert_eq!(fam.marriage.unwrap().date, "4 JUN 1915");
    }

    #[test]
    fn new_tree_is_valid_gedcom7() {
        let doc = Document::new("1.2.3");
        let text = doc.to_text();
        assert_eq!(
            text,
            "0 HEAD\n1 GEDC\n2 VERS 7.0\n1 SOUR HERITARA\n2 VERS 1.2.3\n2 NAME Heritara\n0 TRLR\n"
        );
        assert!(Document::from_text(&text).unwrap().is_gedcom7());
    }

    #[test]
    fn editing_a_person_keeps_unknown_data() {
        let mut doc = sample();
        let mut e = edit("Arthur James", "Penrose-Hale", Some(Sex::M));
        e.birth = Event {
            date: "ABT 1890".into(),
            ..Default::default()
        };
        doc.update_person("I1", &e).unwrap();
        let text = doc.to_text();
        assert!(
            text.contains("1 NAME Arthur James /Penrose-Hale/ Jr.\n"),
            "{text}"
        );
        assert!(text.contains("2 GIVN Arthur James\n2 SURN Penrose-Hale\n"));
        assert!(
            text.contains("1 BIRT\n2 DATE ABT 1890\n2 SOUR @S1@\n"),
            "place removed, source kept"
        );
        assert!(text.contains("1 _FAVOURITE Y\n"), "extension tag kept");
        assert!(text.contains("1 DEAT Y\n"), "death with no details kept");
    }

    #[test]
    fn clearing_an_event_removes_it() {
        let mut doc = sample();
        let mut e = edit("Rose", "Penrose", Some(Sex::F));
        e.birth = Event::default();
        doc.update_person("I3", &e).unwrap();
        assert_eq!(doc.person("I3").unwrap().birth, None);
    }

    #[test]
    fn add_person_gets_next_id_before_trailer() {
        let mut doc = sample();
        let id = doc.add_person(&edit("Tom", "Hale", Some(Sex::M)));
        assert_eq!(id, "I5");
        let text = doc.to_text();
        assert!(
            text.ends_with("0 @I5@ INDI\n1 NAME Tom /Hale/\n1 SEX M\n0 TRLR\n"),
            "{text}"
        );
    }

    #[test]
    fn partners_and_children_link_both_ways() {
        let mut doc = sample();
        let tom = doc.add_person(&edit("Tom", "Hale", Some(Sex::M)));
        let fam = doc.add_family(&["I3", &tom]).unwrap();
        assert_eq!(fam, "F2");
        let f = doc.family(&fam).unwrap();
        assert_eq!(
            f.partners,
            vec![tom.clone(), "I3".to_string()],
            "HUSB listed before WIFE"
        );
        let baby = doc.add_person(&edit("Lily", "Hale", Some(Sex::F)));
        doc.add_child(&fam, &baby).unwrap();
        assert_eq!(
            doc.person(&baby).unwrap().parent_families,
            vec![fam.clone()]
        );
        assert_eq!(
            doc.person("I3").unwrap().partner_families,
            vec![fam.clone()]
        );
        assert_eq!(doc.check(), Vec::<String>::new());
    }

    #[test]
    fn family_refuses_a_third_partner_and_duplicates() {
        let mut doc = sample();
        assert_eq!(
            doc.add_partner("F1", "I4"),
            Err(EditError::FamilyFull("F1".into()))
        );
        assert!(matches!(
            doc.add_child("F1", "I3"),
            Err(EditError::AlreadyInFamily { .. })
        ));
        assert_eq!(
            doc.add_child("F1", "I99"),
            Err(EditError::NotFound("I99".into()))
        );
    }

    #[test]
    fn same_sex_partners_both_fit() {
        let mut doc = Document::new("0.0.0-dev");
        let a = doc.add_person(&edit("Ann", "Lee", Some(Sex::F)));
        let b = doc.add_person(&edit("Beth", "Ray", Some(Sex::F)));
        let fam = doc.add_family(&[&a, &b]).unwrap();
        assert_eq!(doc.family(&fam).unwrap().partners.len(), 2);
    }

    #[test]
    fn removing_from_a_family_unlinks_both_sides() {
        let mut doc = sample();
        doc.remove_from_family("F1", "I3").unwrap();
        assert!(doc.family("F1").unwrap().children.is_empty());
        assert!(doc.person("I3").unwrap().parent_families.is_empty());
        assert!(matches!(
            doc.remove_from_family("F1", "I3"),
            Err(EditError::NotInFamily { .. })
        ));
    }

    #[test]
    fn removing_a_person_cleans_up_links() {
        let mut doc = sample();
        doc.remove_person("I2").unwrap();
        assert!(doc.person("I2").is_err());
        assert_eq!(doc.family("F1").unwrap().partners, vec!["I1"]);
        let text = doc.to_text();
        assert!(
            text.contains("1 ASSO @VOID@\n"),
            "other pointers become VOID"
        );
        assert_eq!(doc.check(), Vec::<String>::new());
    }

    #[test]
    fn check_finds_broken_links() {
        let doc = Document::from_text(
            "0 HEAD\n0 @I1@ INDI\n1 FAMC @F9@\n0 @F1@ FAM\n1 CHIL @I1@\n0 @F1@ FAM\n0 TRLR\n",
        )
        .unwrap();
        let issues = doc.check();
        assert!(
            issues
                .iter()
                .any(|i| i.contains("F1 is used by more than one"))
        );
        assert!(issues.iter().any(|i| i.contains("points to F9")));
        assert!(issues.iter().any(|i| i.contains("no FAMC link back")));
    }

    #[test]
    fn typed_dates_are_stored_as_gedcom_dates() {
        let mut doc = sample();
        let mut e = edit("Rose", "Penrose", Some(Sex::F));
        e.birth.date = "2 February 1917".into();
        e.birth.place = "Bristol, England".into();
        doc.update_person("I3", &e).unwrap();
        assert!(
            doc.to_text()
                .contains("1 BIRT\n2 DATE 2 FEB 1917\n2 PLAC Bristol")
        );
        let rose = doc.person("I3").unwrap();
        assert_eq!(rose.birth_year, Some(1917));
    }

    #[test]
    fn unreadable_dates_become_phrases_and_back() {
        let mut doc = sample();
        let mut e = edit("Rose", "Penrose", Some(Sex::F));
        e.birth.date = "the winter of the big snow".into();
        doc.update_person("I3", &e).unwrap();
        assert!(
            doc.to_text()
                .contains("1 BIRT\n2 DATE\n3 PHRASE the winter of the big snow\n")
        );
        let birth = doc.person("I3").unwrap().birth.unwrap();
        assert_eq!(birth.date, "the winter of the big snow");
        assert!(birth.date_is_text);
        assert_eq!(doc.person("I3").unwrap().birth_year, None);

        e.birth.date = "1917".into();
        doc.update_person("I3", &e).unwrap();
        assert!(
            doc.to_text().contains("1 BIRT\n2 DATE 1917\n1 FAMC"),
            "{}",
            doc.to_text()
        );
    }

    #[test]
    fn unchanged_dates_from_other_apps_are_not_rewritten() {
        let text =
            "0 HEAD\n0 @I1@ INDI\n1 BIRT\n2 DATE JULIAN 5 MAR 1700\n3 PHRASE Lady Day\n0 TRLR\n";
        let mut doc = Document::from_text(text).unwrap();
        let mut e = edit("Ann", "", None);
        e.birth.date = "JULIAN 5 MAR 1700".into();
        doc.update_person("I1", &e).unwrap();
        assert!(
            doc.to_text()
                .contains("2 DATE JULIAN 5 MAR 1700\n3 PHRASE Lady Day\n")
        );
    }

    #[test]
    fn add_parent_fills_the_free_place_then_starts_a_new_family() {
        let mut doc = Document::new("0.0.0-dev");
        let kid = doc.add_person(&edit("Kit", "Moss", None));
        let mum = doc.add_person(&edit("May", "Moss", Some(Sex::F)));
        let dad = doc.add_person(&edit("Dan", "Moss", Some(Sex::M)));
        let step = doc.add_person(&edit("Sam", "Lowe", Some(Sex::M)));
        let f1 = doc.add_parent(&kid, &mum).unwrap();
        assert_eq!(
            doc.add_parent(&kid, &dad).unwrap(),
            f1,
            "second parent joins the same family"
        );
        assert_eq!(
            doc.family(&f1).unwrap().partners,
            vec![dad.clone(), mum.clone()]
        );
        let f2 = doc.add_parent(&kid, &step).unwrap();
        assert_ne!(f2, f1, "a third parent starts a new family");
        assert_eq!(doc.person(&kid).unwrap().parent_families, vec![f1, f2]);
        assert!(matches!(
            doc.add_parent(&kid, &mum),
            Err(EditError::AlreadyInFamily { .. })
        ));
        assert_eq!(doc.add_parent(&kid, &kid), Err(EditError::SamePerson));
        assert_eq!(doc.check(), Vec::<String>::new());
    }

    #[test]
    fn partners_and_children_through_the_helpers() {
        let mut doc = Document::new("0.0.0-dev");
        let a = doc.add_person(&edit("Ann", "Lee", Some(Sex::F)));
        let b = doc.add_person(&edit("Bob", "Lee", Some(Sex::M)));
        let c = doc.add_person(&edit("Cal", "Lee", None));
        let solo = doc.add_child_of(&a, &c, None).unwrap();
        assert_eq!(
            doc.add_partner_of(&a, &b).unwrap(),
            solo,
            "partner joins Ann's family"
        );
        assert_eq!(doc.family(&solo).unwrap().children, vec![c.clone()]);
        let d = doc.add_person(&edit("Dee", "Lee", None));
        assert_eq!(
            doc.add_child_of(&b, &d, Some("F99")),
            Err(EditError::NotInFamily {
                person: b.clone(),
                family: "F99".into()
            })
        );
        doc.add_child_of(&b, &d, Some(&solo)).unwrap();
        assert_eq!(doc.family(&solo).unwrap().children.len(), 2);
    }

    #[test]
    fn unlink_removes_a_family_once_empty() {
        let mut doc = Document::new("0.0.0-dev");
        let a = doc.add_person(&edit("Ann", "Lee", Some(Sex::F)));
        let b = doc.add_person(&edit("Bob", "Lee", Some(Sex::M)));
        let fam = doc.add_partner_of(&a, &b).unwrap();
        doc.unlink(&fam, &a).unwrap();
        assert!(doc.family(&fam).is_ok(), "Bob is still in it");
        doc.unlink(&fam, &b).unwrap();
        assert!(doc.family(&fam).is_err());
        assert!(doc.person(&b).unwrap().partner_families.is_empty());
    }

    #[test]
    fn unlink_keeps_a_family_that_still_has_data() {
        let mut doc = sample();
        doc.unlink("F1", "I1").unwrap();
        doc.unlink("F1", "I2").unwrap();
        doc.unlink("F1", "I3").unwrap();
        assert!(doc.family("F1").is_ok(), "the marriage record is kept");
    }

    #[test]
    fn marriage_can_be_set_and_cleared() {
        let mut doc = sample();
        let e = Event {
            date: "June 1915".into(),
            place: "Bath".into(),
            ..Default::default()
        };
        doc.set_marriage("F1", &e).unwrap();
        assert_eq!(doc.family("F1").unwrap().marriage.unwrap().date, "JUN 1915");
        doc.set_marriage("F1", &Event::default()).unwrap();
        assert_eq!(doc.family("F1").unwrap().marriage, None);
    }

    #[test]
    fn names_split_and_join() {
        assert_eq!(
            split_name("Mary Ann /Smith/ Jr."),
            ("Mary Ann".into(), "Smith".into(), "Jr.".into())
        );
        assert_eq!(split_name("Cher"), ("Cher".into(), "".into(), "".into()));
        assert_eq!(join_name("", "Smith", ""), "/Smith/");
        assert_eq!(join_name("Cher", "", ""), "Cher");
    }

    #[test]
    fn rejects_files_without_a_header() {
        assert!(Document::from_text("0 @I1@ INDI\n").is_err());
    }
}

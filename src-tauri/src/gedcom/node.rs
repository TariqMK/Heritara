//! Reads and writes GEDCOM lines as a generic tree of nodes, without losing anything:
//! every tag, value and substructure, including ones Heritara doesn't use, is written back.

use std::fmt;

/// A line's value: text (CONT lines already joined with "\n") or a pointer to a record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    Text(String),
    /// The xref without its @ signs, for example "I1". "VOID" is the null pointer.
    Pointer(String),
}

impl Value {
    pub fn as_text(&self) -> Option<&str> {
        match self {
            Value::Text(t) => Some(t),
            Value::Pointer(_) => None,
        }
    }

    pub fn as_pointer(&self) -> Option<&str> {
        match self {
            Value::Pointer(p) => Some(p),
            Value::Text(_) => None,
        }
    }
}

/// One GEDCOM structure: a tag, its optional xref and value, and its substructures.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    pub xref: Option<String>,
    pub tag: String,
    pub value: Option<Value>,
    pub children: Vec<Node>,
}

impl Node {
    pub fn new(tag: &str) -> Self {
        Node {
            xref: None,
            tag: tag.to_string(),
            value: None,
            children: Vec::new(),
        }
    }

    pub fn with_text(tag: &str, text: &str) -> Self {
        Node {
            value: Some(Value::Text(text.to_string())),
            ..Node::new(tag)
        }
    }

    pub fn with_pointer(tag: &str, xref: &str) -> Self {
        Node {
            value: Some(Value::Pointer(xref.to_string())),
            ..Node::new(tag)
        }
    }

    pub fn text(&self) -> Option<&str> {
        self.value.as_ref().and_then(Value::as_text)
    }

    pub fn pointer(&self) -> Option<&str> {
        self.value.as_ref().and_then(Value::as_pointer)
    }

    pub fn child(&self, tag: &str) -> Option<&Node> {
        self.children.iter().find(|c| c.tag == tag)
    }

    pub fn child_mut(&mut self, tag: &str) -> Option<&mut Node> {
        self.children.iter_mut().find(|c| c.tag == tag)
    }

    pub fn children_with<'a>(&'a self, tag: &'a str) -> impl Iterator<Item = &'a Node> + 'a {
        self.children.iter().filter(move |c| c.tag == tag)
    }

    /// The text of the first child with this tag, if it has any.
    pub fn child_text(&self, tag: &str) -> Option<&str> {
        self.child(tag).and_then(Node::text)
    }

    /// Sets the first child with this tag to `text`, adding it if missing.
    /// An empty `text` removes that child, unless it has substructures of its own.
    pub fn set_child_text(&mut self, tag: &str, text: &str) {
        if text.is_empty() {
            if let Some(i) = self.children.iter().position(|c| c.tag == tag) {
                if self.children[i].children.is_empty() {
                    self.children.remove(i);
                } else {
                    self.children[i].value = None;
                }
            }
            return;
        }
        match self.child_mut(tag) {
            Some(c) => c.value = Some(Value::Text(text.to_string())),
            None => self.children.push(Node::with_text(tag, text)),
        }
    }

    /// Calls `f` on this node and every node below it.
    pub fn walk_mut(&mut self, f: &mut impl FnMut(&mut Node)) {
        f(self);
        for c in &mut self.children {
            c.walk_mut(f);
        }
    }

    pub fn walk(&self, f: &mut impl FnMut(&Node)) {
        f(self);
        for c in &self.children {
            c.walk(f);
        }
    }
}

/// Why a file could not be read, with the line number (counting from 1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    pub line: usize,
    pub message: String,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

impl std::error::Error for ParseError {}

/// GEDCOM 7 ids use capital letters, digits and "_". Older files also use small letters
/// and other signs (like "@I-12@"), so those are read too; the upgrade step renames them.
fn is_xref(s: &str) -> bool {
    s.len() >= 3
        && s.starts_with('@')
        && s.ends_with('@')
        && s[1..s.len() - 1].chars().enumerate().all(|(i, c)| {
            c.is_alphanumeric() || c == '_' || (i > 0 && c != '@' && !c.is_whitespace())
        })
}

/// True for an id that is valid in GEDCOM 7.
pub fn is_gedcom7_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
}

fn is_tag(s: &str) -> bool {
    let mut bytes = s.bytes();
    matches!(bytes.next(), Some(b) if b.is_ascii_alphabetic() || b == b'_')
        && bytes.all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

struct Line<'a> {
    level: usize,
    xref: Option<&'a str>,
    tag: &'a str,
    value: Option<Value>,
}

fn parse_line(raw: &str, number: usize) -> Result<Line<'_>, ParseError> {
    let err = |message: &str| ParseError {
        line: number,
        message: message.to_string(),
    };
    // GEDCOM 7 forbids leading spaces, but older files have them; accept them.
    let raw = raw.trim_start();
    let (level, rest) = raw.split_once(' ').unwrap_or((raw, ""));
    let level: usize = level
        .parse()
        .map_err(|_| err(&format!("expected a level number, found \"{level}\"")))?;

    let (mut first, mut rest) = rest.split_once(' ').unwrap_or((rest, ""));
    let mut xref = None;
    if first.starts_with('@') {
        if !is_xref(first) {
            return Err(err(&format!("\"{first}\" is not a valid record id")));
        }
        xref = Some(&first[1..first.len() - 1]);
        (first, rest) = rest.split_once(' ').unwrap_or((rest, ""));
    }
    if !is_tag(first) {
        return Err(err(&format!("\"{first}\" is not a valid tag")));
    }

    let value = if rest.is_empty() {
        None
    } else if is_xref(rest) {
        Some(Value::Pointer(rest[1..rest.len() - 1].to_string()))
    } else if let Some(stripped) = rest.strip_prefix("@@") {
        Some(Value::Text(format!("@{stripped}")))
    } else {
        Some(Value::Text(rest.to_string()))
    };
    Ok(Line {
        level,
        xref,
        tag: first,
        value,
    })
}

/// Reads GEDCOM text into its top-level structures (HEAD, records and TRLR).
/// Accepts LF, CRLF or CR line endings and a byte order mark. Joins CONT lines with
/// "\n", and CONC lines (from GEDCOM 5.5.x files) with nothing.
pub fn parse(text: &str) -> Result<Vec<Node>, ParseError> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut roots: Vec<Node> = Vec::new();
    // The path from the current root down to the most recent node, as (level, node).
    let mut stack: Vec<(usize, Node)> = Vec::new();

    fn close_to(stack: &mut Vec<(usize, Node)>, roots: &mut Vec<Node>, level: usize) {
        while let Some((l, _)) = stack.last() {
            if *l < level {
                break;
            }
            let (_, node) = stack.pop().unwrap();
            match stack.last_mut() {
                Some((_, parent)) => parent.children.push(node),
                None => roots.push(node),
            }
        }
    }

    // Treat CRLF, CR and LF alike, so line numbers match what an editor shows.
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    for (i, raw) in text.split('\n').enumerate() {
        if raw.trim().is_empty() {
            continue;
        }
        let number = i + 1;
        let line = parse_line(raw, number)?;

        if line.tag == "CONT" || line.tag == "CONC" {
            let Some((parent_level, parent)) = stack.last_mut() else {
                return Err(ParseError {
                    line: number,
                    message: format!("{} has nothing to continue", line.tag),
                });
            };
            if line.level != *parent_level + 1 {
                return Err(ParseError {
                    line: number,
                    message: format!("{} is at the wrong level", line.tag),
                });
            }
            let extra = match line.value {
                Some(Value::Text(t)) => t,
                Some(Value::Pointer(p)) => format!("@{p}@"),
                None => String::new(),
            };
            let joiner = if line.tag == "CONT" { "\n" } else { "" };
            let current = match parent.value.take() {
                Some(Value::Text(t)) => t,
                Some(Value::Pointer(p)) => format!("@{p}@"),
                None => String::new(),
            };
            parent.value = Some(Value::Text(format!("{current}{joiner}{extra}")));
            continue;
        }

        let expected_max = stack.last().map(|(l, _)| l + 1).unwrap_or(0);
        if line.level > expected_max {
            return Err(ParseError {
                line: number,
                message: format!(
                    "level {} skips a level (expected {expected_max} or less)",
                    line.level
                ),
            });
        }
        close_to(&mut stack, &mut roots, line.level);
        stack.push((
            line.level,
            Node {
                xref: line.xref.map(str::to_string),
                tag: line.tag.to_string(),
                value: line.value,
                children: Vec::new(),
            },
        ));
    }
    close_to(&mut stack, &mut roots, 0);
    Ok(roots)
}

fn write_node(out: &mut String, node: &Node, level: usize) {
    out.push_str(&level.to_string());
    if let Some(x) = &node.xref {
        out.push_str(" @");
        out.push_str(x);
        out.push('@');
    }
    out.push(' ');
    out.push_str(&node.tag);
    match &node.value {
        None => {}
        Some(Value::Pointer(p)) => {
            out.push_str(" @");
            out.push_str(p);
            out.push('@');
        }
        Some(Value::Text(t)) => {
            for (i, part) in t.split('\n').enumerate() {
                if i > 0 {
                    out.push('\n');
                    out.push_str(&(level + 1).to_string());
                    out.push_str(" CONT");
                }
                if !part.is_empty() {
                    out.push(' ');
                    if part.starts_with('@') {
                        out.push('@');
                    }
                    out.push_str(part);
                }
            }
        }
    }
    out.push('\n');
    for c in &node.children {
        write_node(out, c, level + 1);
    }
}

/// GEDCOM 5.5.1 allows 255 characters a line; long text is split with CONC well below that.
const CONC_AT: usize = 200;

/// Splits one line of text into pieces of at most CONC_AT bytes. Pieces never start or
/// end with a space where that can be avoided, because some apps drop those spaces, and
/// never start with "@", which could be read as a pointer.
fn conc_pieces(text: &str) -> Vec<&str> {
    let mut pieces = Vec::new();
    let mut rest = text;
    while rest.len() > CONC_AT {
        let mut cut = CONC_AT;
        while !rest.is_char_boundary(cut) {
            cut -= 1;
        }
        let ok = |i: usize| {
            rest.is_char_boundary(i)
                && !rest[..i].ends_with(' ')
                && !rest[i..].starts_with(' ')
                && !rest[i..].starts_with('@')
        };
        if let Some(better) = (cut / 2..=cut).rev().find(|&i| ok(i)) {
            cut = better;
        }
        pieces.push(&rest[..cut]);
        rest = &rest[cut..];
    }
    pieces.push(rest);
    pieces
}

fn write_node_551(out: &mut String, node: &Node, level: usize) {
    let line_start = |out: &mut String, level: usize, tag: &str| {
        out.push_str(&level.to_string());
        out.push(' ');
        out.push_str(tag);
    };
    out.push_str(&level.to_string());
    if let Some(x) = &node.xref {
        out.push_str(" @");
        out.push_str(x);
        out.push('@');
    }
    out.push(' ');
    out.push_str(&node.tag);
    match &node.value {
        None => {}
        Some(Value::Pointer(p)) => {
            out.push_str(" @");
            out.push_str(p);
            out.push('@');
        }
        Some(Value::Text(t)) => {
            for (i, part) in t.split('\n').enumerate() {
                if i > 0 {
                    out.push_str("\r\n");
                    line_start(out, level + 1, "CONT");
                }
                for (j, piece) in conc_pieces(part).into_iter().enumerate() {
                    if j > 0 {
                        out.push_str("\r\n");
                        line_start(out, level + 1, "CONC");
                    }
                    if piece.is_empty() {
                        continue;
                    }
                    out.push(' ');
                    // "@#D…@" is a 5.5.1 calendar marker and is written as it is.
                    if j == 0 && piece.starts_with('@') && !piece.starts_with("@#") {
                        out.push('@');
                    }
                    out.push_str(piece);
                }
            }
        }
    }
    out.push_str("\r\n");
    for c in &node.children {
        write_node_551(out, c, level + 1);
    }
}

/// Writes top-level structures as GEDCOM 5.5.1 text: UTF-8 with a byte order mark,
/// CRLF line endings, and CONC for long lines, as older apps expect.
pub fn write_551(roots: &[Node]) -> String {
    let mut out = String::from("\u{feff}");
    for node in roots {
        write_node_551(&mut out, node, 0);
    }
    out
}

/// Writes top-level structures as GEDCOM 7 text, with LF line endings and CONT for line breaks.
pub fn write(roots: &[Node]) -> String {
    let mut out = String::new();
    for node in roots {
        write_node(&mut out, node, 0);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_levels_xrefs_pointers_and_text() {
        let roots = parse(
            "0 HEAD\n1 GEDC\n2 VERS 7.0\n0 @I1@ INDI\n1 NAME Ann /Lee/\n1 FAMS @F1@\n0 TRLR\n",
        )
        .unwrap();
        assert_eq!(roots.len(), 3);
        let indi = &roots[1];
        assert_eq!(indi.xref.as_deref(), Some("I1"));
        assert_eq!(indi.child_text("NAME"), Some("Ann /Lee/"));
        assert_eq!(indi.child("FAMS").unwrap().pointer(), Some("F1"));
        assert_eq!(
            roots[0].child("GEDC").unwrap().child_text("VERS"),
            Some("7.0")
        );
    }

    #[test]
    fn cont_lines_become_line_breaks_and_back() {
        let text = "0 @N1@ SNOTE First line\n1 CONT\n1 CONT Third line\n";
        let roots = parse(text).unwrap();
        assert_eq!(roots[0].text(), Some("First line\n\nThird line"));
        assert_eq!(write(&roots), text);
    }

    #[test]
    fn conc_lines_join_without_a_break() {
        let roots = parse("0 NOTE Long te\n1 CONC xt here\n").unwrap();
        assert_eq!(roots[0].text(), Some("Long text here"));
    }

    #[test]
    fn leading_at_sign_is_escaped() {
        let text = "0 NOTE @@home\n";
        let roots = parse(text).unwrap();
        assert_eq!(roots[0].text(), Some("@home"));
        assert_eq!(write(&roots), text);
    }

    #[test]
    fn accepts_bom_crlf_and_cr() {
        let roots = parse("\u{feff}0 HEAD\r\n1 GEDC\r2 VERS 7.0\r\n0 TRLR\r\n").unwrap();
        assert_eq!(roots.len(), 2);
        assert_eq!(
            roots[0].child("GEDC").unwrap().child_text("VERS"),
            Some("7.0")
        );
    }

    #[test]
    fn keeps_unknown_and_extension_tags() {
        let text = "0 @I1@ INDI\n1 _UID 1234\n2 _SOMETHING deep value\n1 XYZ\n";
        assert_eq!(write(&parse(text).unwrap()), text);
    }

    #[test]
    fn gedcom_551_splits_long_lines_with_conc() {
        let long = "word ".repeat(100);
        let roots = vec![Node::with_text("NOTE", long.trim())];
        let text = write_551(&roots);
        assert!(text.starts_with("\u{feff}0 NOTE "));
        assert!(text.contains("\r\n1 CONC "));
        assert!(text.lines().all(|l| l.len() <= 255));
        // Reading it back gives the same text.
        assert_eq!(parse(&text).unwrap()[0].text(), Some(long.trim()));
    }

    #[test]
    fn gedcom_551_keeps_calendar_markers() {
        let roots = vec![
            Node::with_text("DATE", "@#DJULIAN@ 1700"),
            Node::with_text("NOTE", "@home"),
        ];
        assert_eq!(
            write_551(&roots),
            "\u{feff}0 DATE @#DJULIAN@ 1700\r\n0 NOTE @@home\r\n"
        );
    }

    #[test]
    fn void_pointer_is_a_pointer() {
        let roots = parse("0 @F1@ FAM\n1 HUSB @VOID@\n").unwrap();
        assert_eq!(roots[0].child("HUSB").unwrap().pointer(), Some("VOID"));
    }

    #[test]
    fn reports_bad_lines_with_their_number() {
        let e = parse("0 HEAD\nX TAG\n").unwrap_err();
        assert_eq!(e.line, 2);
        let e = parse("0 HEAD\n2 VERS 7.0\n").unwrap_err();
        assert!(e.message.contains("skips a level"), "{e}");
        let e = parse("0 HEAD\n1 bad-tag\n").unwrap_err();
        assert!(e.message.contains("not a valid tag"), "{e}");
    }
}

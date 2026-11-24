//! Turns dates people type ("12 March 1890", "about 1900", "1890-03-12") into GEDCOM 7
//! dates ("12 MAR 1890", "ABT 1900"). Text that isn't a date is kept as a date phrase.

/// What a typed date becomes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DateInput {
    Empty,
    /// A valid GEDCOM 7 date value.
    Date(String),
    /// Text Heritara can't read as a date. Saved as a DATE with a PHRASE.
    Phrase(String),
}

const MONTHS: [(&str, &[&str]); 12] = [
    ("JAN", &["january", "jan"]),
    ("FEB", &["february", "feb"]),
    ("MAR", &["march", "mar"]),
    ("APR", &["april", "apr"]),
    ("MAY", &["may"]),
    ("JUN", &["june", "jun"]),
    ("JUL", &["july", "jul"]),
    ("AUG", &["august", "aug"]),
    ("SEP", &["september", "sept", "sep"]),
    ("OCT", &["october", "oct"]),
    ("NOV", &["november", "nov"]),
    ("DEC", &["december", "dec"]),
];

fn month(word: &str) -> Option<&'static str> {
    let w = word.trim_end_matches('.').to_lowercase();
    MONTHS
        .iter()
        .find(|(_, names)| names.contains(&w.as_str()))
        .map(|(code, _)| *code)
}

fn day(word: &str) -> Option<u32> {
    let w = word.to_lowercase();
    let digits = ["st", "nd", "rd", "th"]
        .iter()
        .find_map(|s| w.strip_suffix(s))
        .unwrap_or(&w);
    let d: u32 = digits.parse().ok()?;
    (1..=31).contains(&d).then_some(d)
}

fn year(word: &str) -> Option<u32> {
    if word.is_empty() || word.len() > 4 || !word.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    word.parse().ok()
}

/// One plain date: [day] [month] year [BCE].
fn simple_date(words: &[&str]) -> Option<String> {
    let (words, bce) = match words.last().map(|w| w.to_lowercase().replace('.', "")) {
        Some(w) if w == "bc" || w == "bce" => (&words[..words.len() - 1], true),
        _ => (words, false),
    };
    let suffix = if bce { " BCE" } else { "" };
    let out = match words {
        // ISO form: 1890-03-12 or 1890-03
        [w] if w.contains('-') => {
            let parts: Vec<&str> = w.split('-').collect();
            match parts.as_slice() {
                [y, m] => {
                    let m: usize = m.parse().ok().filter(|m| (1..=12).contains(m))?;
                    format!("{} {}", MONTHS[m - 1].0, year(y)?)
                }
                [y, m, d] => {
                    let m: usize = m.parse().ok().filter(|m| (1..=12).contains(m))?;
                    format!("{} {} {}", day(d)?, MONTHS[m - 1].0, year(y)?)
                }
                _ => return None,
            }
        }
        [y] => year(y)?.to_string(),
        [a, b] => match (month(a), month(b)) {
            (Some(m), None) => format!("{m} {}", year(b)?),
            _ => return None,
        },
        [a, b, c] => match (day(a), month(b), month(a), day(b)) {
            (Some(d), Some(m), _, _) => format!("{d} {m} {}", year(c)?),
            (_, _, Some(m), Some(d)) => format!("{d} {m} {}", year(c)?),
            _ => return None,
        },
        _ => return None,
    };
    Some(format!("{out}{suffix}"))
}

/// Reads a typed date. Commas are ignored and words can be in any case.
pub fn normalize(input: &str) -> DateInput {
    let text = input.trim();
    if text.is_empty() {
        return DateInput::Empty;
    }
    let cleaned = text.replace(',', " ");
    let words: Vec<&str> = cleaned.split_whitespace().collect();
    let lower: Vec<String> = words.iter().map(|w| w.to_lowercase()).collect();
    let find = |key: &str| lower.iter().position(|w| w == key);

    let result = (|| {
        let first = lower.first()?.trim_end_matches('.').to_string();
        // Ranges and periods: "between X and Y", "from X to Y", "from X", "to X".
        if first == "between" || first == "bet" {
            let and = find("and")?;
            let a = simple_date(&words[1..and])?;
            let b = simple_date(&words[and + 1..])?;
            return Some(format!("BET {a} AND {b}"));
        }
        if first == "from" {
            return match find("to") {
                Some(to) => Some(format!(
                    "FROM {} TO {}",
                    simple_date(&words[1..to])?,
                    simple_date(&words[to + 1..])?
                )),
                None => Some(format!("FROM {}", simple_date(&words[1..])?)),
            };
        }
        let prefix = match first.as_str() {
            "about" | "abt" | "approx" | "approximately" | "circa" | "ca" | "c" | "~" => {
                Some("ABT")
            }
            "calculated" | "cal" => Some("CAL"),
            "estimated" | "est" => Some("EST"),
            "before" | "bef" => Some("BEF"),
            "after" | "aft" => Some("AFT"),
            "to" => Some("TO"),
            _ => None,
        };
        match prefix {
            Some(p) => Some(format!("{p} {}", simple_date(&words[1..])?)),
            None => simple_date(&words),
        }
    })();
    match result {
        Some(d) => DateInput::Date(d),
        None => DateInput::Phrase(text.to_string()),
    }
}

/// The first year in a GEDCOM date, for showing life spans. "ABT 1890" gives 1890.
pub fn first_year(date: &str) -> Option<u32> {
    let mut words = date.split_whitespace().peekable();
    while let Some(w) = words.next() {
        if let Some(y) = year(w) {
            // A day number is followed by a month; a year is not.
            if words.peek().is_some_and(|n| month(n).is_some()) {
                continue;
            }
            return Some(y);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(input: &str) -> String {
        match normalize(input) {
            DateInput::Date(d) => d,
            other => panic!("{input:?} gave {other:?}"),
        }
    }

    #[test]
    fn reads_common_forms() {
        assert_eq!(date("1890"), "1890");
        assert_eq!(date("12 March 1890"), "12 MAR 1890");
        assert_eq!(date("March 12, 1890"), "12 MAR 1890");
        assert_eq!(date("12th Sept 1890"), "12 SEP 1890");
        assert_eq!(date("mar 1890"), "MAR 1890");
        assert_eq!(date("1890-03-12"), "12 MAR 1890");
        assert_eq!(date("1890-03"), "MAR 1890");
        assert_eq!(date("12 MAR 1890"), "12 MAR 1890");
    }

    #[test]
    fn reads_approximate_dates_ranges_and_periods() {
        assert_eq!(date("about 1900"), "ABT 1900");
        assert_eq!(date("c. 1900"), "ABT 1900");
        assert_eq!(date("ABT 1900"), "ABT 1900");
        assert_eq!(date("before 3 May 1920"), "BEF 3 MAY 1920");
        assert_eq!(date("after 1850"), "AFT 1850");
        assert_eq!(date("est 1700"), "EST 1700");
        assert_eq!(date("between 1890 and 1895"), "BET 1890 AND 1895");
        assert_eq!(date("from 1914 to 1918"), "FROM 1914 TO 1918");
        assert_eq!(date("from June 1940"), "FROM JUN 1940");
        assert_eq!(date("44 BC"), "44 BCE");
    }

    #[test]
    fn keeps_other_text_as_a_phrase() {
        assert_eq!(normalize("  "), DateInput::Empty);
        assert_eq!(
            normalize("the winter of the big snow"),
            DateInput::Phrase("the winter of the big snow".into())
        );
        assert_eq!(
            normalize("12/03/1890"),
            DateInput::Phrase("12/03/1890".into())
        );
        assert_eq!(
            normalize("32 March 1890"),
            DateInput::Phrase("32 March 1890".into())
        );
        assert_eq!(
            normalize("1890-13-01"),
            DateInput::Phrase("1890-13-01".into())
        );
    }

    #[test]
    fn finds_the_year() {
        assert_eq!(first_year("12 MAR 1890"), Some(1890));
        assert_eq!(first_year("ABT 1900"), Some(1900));
        assert_eq!(first_year("BET 1890 AND 1895"), Some(1890));
        assert_eq!(first_year(""), None);
    }
}

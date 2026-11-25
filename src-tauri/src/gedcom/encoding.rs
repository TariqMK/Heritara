//! Reads the character sets older GEDCOM files use (ANSEL, ANSI, IBM PC, Macintosh,
//! UTF-16) as well as UTF-8, so any GEDCOM file can be opened. Heritara always saves UTF-8.

use unicode_normalization::UnicodeNormalization;

/// How a file's bytes were read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Encoding {
    Utf8,
    Utf16Le,
    Utf16Be,
    Ansel,
    /// Windows-1252, a superset of ISO 8859-1. Used for "ANSI" and for unknown sets.
    Windows1252,
    /// Code page 437, the "IBMPC" set.
    IbmPc,
    MacRoman,
}

impl Encoding {
    /// The name shown to the user.
    pub fn name(self) -> &'static str {
        match self {
            Encoding::Utf8 => "UTF-8",
            Encoding::Utf16Le | Encoding::Utf16Be => "UTF-16 (UNICODE)",
            Encoding::Ansel => "ANSEL",
            Encoding::Windows1252 => "ANSI (Windows-1252)",
            Encoding::IbmPc => "IBM PC",
            Encoding::MacRoman => "Macintosh",
        }
    }
}

/// Decoded text, how it was read, and whether the character set had to be guessed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decoded {
    pub text: String,
    pub encoding: Encoding,
    /// The CHAR value in the header, if the file has one.
    pub declared: Option<String>,
}

/// The value of "1 CHAR" in the header, read without knowing the character set yet.
fn declared_charset(bytes: &[u8]) -> Option<String> {
    let head = &bytes[..bytes.len().min(16 * 1024)];
    let text: String = head.iter().map(|&b| b as char).collect();
    for line in text.split(['\n', '\r']) {
        let line = line.trim();
        if line.starts_with("0 ") && !line.starts_with("0 HEAD") {
            break;
        }
        if let Some(rest) = line.strip_prefix("1 CHAR") {
            let v = rest.trim();
            if !v.is_empty() {
                return Some(v.to_ascii_uppercase());
            }
        }
    }
    None
}

fn utf16(bytes: &[u8], little: bool) -> String {
    let units: Vec<u16> = bytes
        .chunks(2)
        .map(|c| {
            let pair = [c[0], *c.get(1).unwrap_or(&0)];
            if little {
                u16::from_le_bytes(pair)
            } else {
                u16::from_be_bytes(pair)
            }
        })
        .collect();
    String::from_utf16_lossy(&units)
}

/// Reads a GEDCOM file's bytes as text. Never fails: bytes that can't be read become U+FFFD.
pub fn decode(bytes: &[u8]) -> Decoded {
    if let Some(rest) = bytes.strip_prefix(b"\xEF\xBB\xBF") {
        return Decoded {
            text: String::from_utf8_lossy(rest).into_owned(),
            encoding: Encoding::Utf8,
            declared: declared_charset(rest),
        };
    }
    // UTF-16, with a byte order mark or recognised by "0 " with zero bytes between.
    let le = bytes.starts_with(b"\xFF\xFE") || bytes.starts_with(b"0\0 \0");
    let be = bytes.starts_with(b"\xFE\xFF") || bytes.starts_with(b"\x000\x00 ");
    if le || be {
        let body = if bytes.starts_with(b"\xFF\xFE") || bytes.starts_with(b"\xFE\xFF") {
            &bytes[2..]
        } else {
            bytes
        };
        let text = utf16(body, le);
        let declared = declared_charset(text.as_bytes());
        return Decoded {
            text,
            encoding: if le {
                Encoding::Utf16Le
            } else {
                Encoding::Utf16Be
            },
            declared,
        };
    }

    let declared = declared_charset(bytes);
    // Valid UTF-8 is read as UTF-8 whatever the header says: plain ASCII is the same in
    // every set, and real ANSEL or ANSI text with accents is almost never valid UTF-8.
    if let Ok(text) = std::str::from_utf8(bytes) {
        return Decoded {
            text: text.to_string(),
            encoding: Encoding::Utf8,
            declared,
        };
    }
    let encoding = match declared.as_deref() {
        Some("ANSEL") => Encoding::Ansel,
        Some("IBMPC" | "IBM PC" | "IBM-PC" | "DOS" | "CP437" | "CP850") => Encoding::IbmPc,
        Some("MACINTOSH" | "MACROMAN" | "MAC" | "APPLE") => Encoding::MacRoman,
        // ANSI, ASCII (which has no bytes above 127, so the file is mislabelled),
        // ISO-8859-1, UTF-8 that isn't valid, or no CHAR at all.
        _ => Encoding::Windows1252,
    };
    let text = match encoding {
        Encoding::Ansel => ansel(bytes),
        Encoding::IbmPc => single_byte(bytes, &CP437),
        Encoding::MacRoman => single_byte(bytes, &MAC_ROMAN),
        _ => windows_1252(bytes),
    };
    Decoded {
        text,
        encoding,
        declared,
    }
}

/// Windows-1252 differs from ISO 8859-1 (and so from Unicode) only in 0x80 to 0x9F.
const CP1252_80_9F: [char; 32] = [
    '\u{20AC}', '\u{0081}', '\u{201A}', '\u{0192}', '\u{201E}', '\u{2026}', '\u{2020}', '\u{2021}',
    '\u{02C6}', '\u{2030}', '\u{0160}', '\u{2039}', '\u{0152}', '\u{008D}', '\u{017D}', '\u{008F}',
    '\u{0090}', '\u{2018}', '\u{2019}', '\u{201C}', '\u{201D}', '\u{2022}', '\u{2013}', '\u{2014}',
    '\u{02DC}', '\u{2122}', '\u{0161}', '\u{203A}', '\u{0153}', '\u{009D}', '\u{017E}', '\u{0178}',
];

fn windows_1252(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|&b| match b {
            0x80..=0x9F => CP1252_80_9F[(b - 0x80) as usize],
            _ => b as char,
        })
        .collect()
}

fn single_byte(bytes: &[u8], table: &[&str; 8]) -> String {
    let high: Vec<char> = table.iter().flat_map(|s| s.chars()).collect();
    bytes
        .iter()
        .map(|&b| {
            if b < 0x80 {
                b as char
            } else {
                high[(b - 0x80) as usize]
            }
        })
        .collect()
}

/// Bytes 0x80 to 0xFF in code page 437 (IBM PC), 16 per line.
const CP437: [&str; 8] = [
    "\u{00C7}\u{00FC}\u{00E9}\u{00E2}\u{00E4}\u{00E0}\u{00E5}\u{00E7}\u{00EA}\u{00EB}\u{00E8}\u{00EF}\u{00EE}\u{00EC}\u{00C4}\u{00C5}",
    "\u{00C9}\u{00E6}\u{00C6}\u{00F4}\u{00F6}\u{00F2}\u{00FB}\u{00F9}\u{00FF}\u{00D6}\u{00DC}\u{00A2}\u{00A3}\u{00A5}\u{20A7}\u{0192}",
    "\u{00E1}\u{00ED}\u{00F3}\u{00FA}\u{00F1}\u{00D1}\u{00AA}\u{00BA}\u{00BF}\u{2310}\u{00AC}\u{00BD}\u{00BC}\u{00A1}\u{00AB}\u{00BB}",
    "\u{2591}\u{2592}\u{2593}\u{2502}\u{2524}\u{2561}\u{2562}\u{2556}\u{2555}\u{2563}\u{2551}\u{2557}\u{255D}\u{255C}\u{255B}\u{2510}",
    "\u{2514}\u{2534}\u{252C}\u{251C}\u{2500}\u{253C}\u{255E}\u{255F}\u{255A}\u{2554}\u{2569}\u{2566}\u{2560}\u{2550}\u{256C}\u{2567}",
    "\u{2568}\u{2564}\u{2565}\u{2559}\u{2558}\u{2552}\u{2553}\u{256B}\u{256A}\u{2518}\u{250C}\u{2588}\u{2584}\u{258C}\u{2590}\u{2580}",
    "\u{03B1}\u{00DF}\u{0393}\u{03C0}\u{03A3}\u{03C3}\u{00B5}\u{03C4}\u{03A6}\u{0398}\u{03A9}\u{03B4}\u{221E}\u{03C6}\u{03B5}\u{2229}",
    "\u{2261}\u{00B1}\u{2265}\u{2264}\u{2320}\u{2321}\u{00F7}\u{2248}\u{00B0}\u{2219}\u{00B7}\u{221A}\u{207F}\u{00B2}\u{25A0}\u{00A0}",
];

/// Bytes 0x80 to 0xFF in Mac OS Roman, 16 per line.
const MAC_ROMAN: [&str; 8] = [
    "\u{00C4}\u{00C5}\u{00C7}\u{00C9}\u{00D1}\u{00D6}\u{00DC}\u{00E1}\u{00E0}\u{00E2}\u{00E4}\u{00E3}\u{00E5}\u{00E7}\u{00E9}\u{00E8}",
    "\u{00EA}\u{00EB}\u{00ED}\u{00EC}\u{00EE}\u{00EF}\u{00F1}\u{00F3}\u{00F2}\u{00F4}\u{00F6}\u{00F5}\u{00FA}\u{00F9}\u{00FB}\u{00FC}",
    "\u{2020}\u{00B0}\u{00A2}\u{00A3}\u{00A7}\u{2022}\u{00B6}\u{00DF}\u{00AE}\u{00A9}\u{2122}\u{00B4}\u{00A8}\u{2260}\u{00C6}\u{00D8}",
    "\u{221E}\u{00B1}\u{2264}\u{2265}\u{00A5}\u{00B5}\u{2202}\u{2211}\u{220F}\u{03C0}\u{222B}\u{00AA}\u{00BA}\u{03A9}\u{00E6}\u{00F8}",
    "\u{00BF}\u{00A1}\u{00AC}\u{221A}\u{0192}\u{2248}\u{2206}\u{00AB}\u{00BB}\u{2026}\u{00A0}\u{00C0}\u{00C3}\u{00D5}\u{0152}\u{0153}",
    "\u{2013}\u{2014}\u{201C}\u{201D}\u{2018}\u{2019}\u{00F7}\u{25CA}\u{00FF}\u{0178}\u{2044}\u{20AC}\u{2039}\u{203A}\u{FB01}\u{FB02}",
    "\u{2021}\u{00B7}\u{201A}\u{201E}\u{2030}\u{00C2}\u{00CA}\u{00C1}\u{00CB}\u{00C8}\u{00CD}\u{00CE}\u{00CF}\u{00CC}\u{00D3}\u{00D4}",
    "\u{F8FF}\u{00D2}\u{00DA}\u{00DB}\u{00D9}\u{0131}\u{02C6}\u{02DC}\u{00AF}\u{02D8}\u{02D9}\u{02DA}\u{00B8}\u{02DD}\u{02DB}\u{02C7}",
];

/// ANSEL (ANSI Z39.47) spacing characters, with the GEDCOM additions.
fn ansel_spacing(b: u8) -> Option<char> {
    Some(match b {
        0xA1 => 'Ł',
        0xA2 => 'Ø',
        0xA3 => 'Đ',
        0xA4 => 'Þ',
        0xA5 => 'Æ',
        0xA6 => 'Œ',
        0xA7 => 'ʹ',
        0xA8 => '·',
        0xA9 => '♭',
        0xAA => '®',
        0xAB => '±',
        0xAC => 'Ơ',
        0xAD => 'Ư',
        0xAE => 'ʼ',
        0xB0 => 'ʻ',
        0xB1 => 'ł',
        0xB2 => 'ø',
        0xB3 => 'đ',
        0xB4 => 'þ',
        0xB5 => 'æ',
        0xB6 => 'œ',
        0xB7 => 'ʺ',
        0xB8 => 'ı',
        0xB9 => '£',
        0xBA => 'ð',
        0xBC => 'ơ',
        0xBD => 'ư',
        0xBE => '□',
        0xBF => '■',
        0xC0 => '°',
        0xC1 => 'ℓ',
        0xC2 => '℗',
        0xC3 => '©',
        0xC4 => '♯',
        0xC5 => '¿',
        0xC6 => '¡',
        0xC7 | 0xCF => 'ß',
        0xC8 => '€',
        0xCD => 'e',
        0xCE => 'o',
        _ => return None,
    })
}

/// ANSEL combining marks. In ANSEL they come before the letter they belong to.
fn ansel_combining(b: u8) -> Option<char> {
    Some(match b {
        0xE0 => '\u{0309}',
        0xE1 => '\u{0300}',
        0xE2 => '\u{0301}',
        0xE3 => '\u{0302}',
        0xE4 => '\u{0303}',
        0xE5 => '\u{0304}',
        0xE6 => '\u{0306}',
        0xE7 => '\u{0307}',
        0xE8 => '\u{0308}',
        0xE9 => '\u{030C}',
        0xEA => '\u{030A}',
        0xEB => '\u{FE20}',
        0xEC => '\u{FE21}',
        0xED => '\u{0315}',
        0xEE => '\u{030B}',
        0xEF => '\u{0310}',
        0xF0 => '\u{0327}',
        0xF1 => '\u{0328}',
        0xF2 => '\u{0323}',
        0xF3 => '\u{0324}',
        0xF4 => '\u{0325}',
        0xF5 => '\u{0333}',
        0xF6 => '\u{0332}',
        0xF7 => '\u{0326}',
        0xF8 => '\u{031C}',
        0xF9 => '\u{032E}',
        0xFA => '\u{FE22}',
        0xFB => '\u{FE23}',
        0xFE => '\u{0313}',
        _ => return None,
    })
}

/// Reads ANSEL. Marks are moved after their letter, as Unicode needs, and joined
/// with it where Unicode has one character for both ("e" + acute becomes "é").
fn ansel(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len());
    let mut marks: Vec<char> = Vec::new();
    for &b in bytes {
        if let Some(m) = ansel_combining(b) {
            marks.push(m);
            continue;
        }
        let c = if b < 0x80 {
            b as char
        } else {
            ansel_spacing(b).unwrap_or('\u{FFFD}')
        };
        // A mark before a line break or space has no letter; keep it on its own.
        if matches!(c, '\n' | '\r') && !marks.is_empty() {
            out.extend(marks.drain(..));
        }
        out.push(c);
        out.extend(marks.drain(..));
    }
    out.extend(marks);
    out.nfc().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tables_have_128_characters() {
        for t in [&CP437, &MAC_ROMAN] {
            assert_eq!(t.iter().map(|s| s.chars().count()).sum::<usize>(), 128);
        }
    }

    #[test]
    fn utf8_is_read_as_is() {
        let d = decode("0 HEAD\n1 CHAR UTF-8\n1 NOTE Zoë\n".as_bytes());
        assert_eq!(d.encoding, Encoding::Utf8);
        assert!(d.text.contains("Zoë"));
        assert_eq!(d.declared.as_deref(), Some("UTF-8"));
    }

    #[test]
    fn utf8_bom_is_removed() {
        let d = decode(b"\xEF\xBB\xBF0 HEAD\n");
        assert_eq!(d.text, "0 HEAD\n");
    }

    #[test]
    fn ansel_marks_join_their_letter() {
        // "Jos" + acute + "e", "M" + diaeresis + "uller", "Ł" + "odz"
        let d = decode(b"0 HEAD\n1 CHAR ANSEL\n1 NOTE Jos\xE2e M\xE8uller \xA1od\xE2z\n");
        assert_eq!(d.encoding, Encoding::Ansel);
        assert!(d.text.contains("José Müller Łodź"), "{}", d.text);
    }

    #[test]
    fn ansi_is_windows_1252() {
        let d = decode(b"0 HEAD\n1 CHAR ANSI\n1 NOTE caf\xe9 \x80 \x96\n");
        assert_eq!(d.encoding, Encoding::Windows1252);
        assert!(d.text.contains("café € –"), "{}", d.text);
    }

    #[test]
    fn unknown_set_falls_back_to_windows_1252() {
        let d = decode(b"0 HEAD\n1 NOTE G\xf6ran\n");
        assert_eq!(d.encoding, Encoding::Windows1252);
        assert!(d.text.contains("Göran"));
    }

    #[test]
    fn ibm_pc_and_macintosh() {
        let d = decode(b"0 HEAD\n1 CHAR IBMPC\n1 NOTE M\x81ller\n");
        assert!(d.text.contains("Müller"), "{}", d.text);
        let d = decode(b"0 HEAD\n1 CHAR MACINTOSH\n1 NOTE M\x9Fller\n");
        assert!(d.text.contains("Müller"), "{}", d.text);
    }

    #[test]
    fn utf16_with_and_without_bom() {
        let text = "0 HEAD\n1 CHAR UNICODE\n1 NOTE Zoë\n";
        let le: Vec<u8> = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
        let be: Vec<u8> = text.encode_utf16().flat_map(u16::to_be_bytes).collect();
        let mut le_bom = vec![0xFF, 0xFE];
        le_bom.extend(&le);
        for bytes in [le, be, le_bom] {
            let d = decode(&bytes);
            assert_eq!(d.text, text);
            assert_eq!(d.declared.as_deref(), Some("UNICODE"));
        }
    }
}

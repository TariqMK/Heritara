//! Heritara's one log file, Heritara.log, in the data folder.
//! It is always on, trims its oldest lines past 1 MB, hides the home folder as "~",
//! and never stops the app if it can't be written.

use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use log::{Level, LevelFilter, Log, Metadata, Record};

pub const FILE_NAME: &str = "Heritara.log";
pub const MAX_BYTES: u64 = 1_000_000;
pub const KEEP_BYTES: usize = 500_000;
pub const TRIM_MARKER: &str = "--- older entries removed ---";
pub const SESSION_SEPARATOR: &str =
    "======================================================================";
pub const SESSION_ENDED: &str = "Session ended";

pub struct AppLog {
    path: PathBuf,
    file: Mutex<Option<File>>,
    home: Option<String>,
    max_bytes: u64,
    keep_bytes: usize,
}

impl AppLog {
    /// Opens (or creates) the log file and trims it if it is already too big.
    pub fn open(path: PathBuf, home: Option<String>, max_bytes: u64, keep_bytes: usize) -> Self {
        let log = AppLog {
            path,
            file: Mutex::new(None),
            home,
            max_bytes,
            keep_bytes,
        };
        log.trim_and_reopen();
        log
    }

    /// Writes one already-formatted entry (it may span several lines).
    pub fn write_raw(&self, text: &str) {
        let text = redact_home(text, self.home.as_deref());
        let Ok(mut guard) = self.file.lock() else {
            return;
        };
        let Some(file) = guard.as_mut() else {
            return;
        };
        if writeln!(file, "{text}").is_err() {
            return;
        }
        let too_big = file
            .metadata()
            .map(|m| m.len() > self.max_bytes)
            .unwrap_or(false);
        drop(guard);
        if too_big {
            self.trim_and_reopen();
        }
    }

    /// Writes one entry in the standard line format.
    pub fn write_entry(&self, level: Level, area: &str, message: &str) {
        self.write_raw(&format_line(&timestamp(), level, area, message));
    }

    pub fn flush(&self) {
        if let Ok(mut guard) = self.file.lock()
            && let Some(file) = guard.as_mut()
        {
            let _ = file.flush();
        }
    }

    fn trim_and_reopen(&self) {
        let Ok(mut guard) = self.file.lock() else {
            return;
        };
        *guard = None;
        let _ = trim_file(&self.path, self.max_bytes, self.keep_bytes);
        *guard = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)
            .ok();
    }
}

/// Keeps the newest `keep_bytes` of the file once it passes `max_bytes`,
/// starting at a whole line, with the trim marker as the first line.
pub fn trim_file(path: &Path, max_bytes: u64, keep_bytes: usize) -> std::io::Result<bool> {
    if fs::metadata(path).map(|m| m.len()).unwrap_or(0) <= max_bytes {
        return Ok(false);
    }
    let bytes = fs::read(path)?;
    let start = bytes.len().saturating_sub(keep_bytes);
    let tail = &bytes[start..];
    let tail = match tail.iter().position(|&b| b == b'\n') {
        Some(i) => &tail[i + 1..],
        None => &[][..],
    };
    let mut out = Vec::with_capacity(tail.len() + TRIM_MARKER.len() + 1);
    out.extend_from_slice(TRIM_MARKER.as_bytes());
    out.push(b'\n');
    out.extend_from_slice(tail);
    fs::write(path, out)?;
    Ok(true)
}

/// Replaces the home folder with "~". Ignores case and treats `\` and `/` alike,
/// so Windows paths in either form are covered.
pub fn redact_home(text: &str, home: Option<&str>) -> String {
    let Some(home) = home.map(|h| h.trim_end_matches(['/', '\\'])) else {
        return text.to_string();
    };
    if home.len() < 2 {
        return text.to_string();
    }
    let norm = |c: u8| match c {
        b'\\' => b'/',
        c => c.to_ascii_lowercase(),
    };
    let needle: Vec<u8> = home.bytes().map(norm).collect();
    let hay = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    let mut copied = 0;
    while i + needle.len() <= hay.len() {
        let matches = hay[i..i + needle.len()]
            .iter()
            .zip(&needle)
            .all(|(&a, &b)| norm(a) == b);
        if matches && text.is_char_boundary(i) && text.is_char_boundary(i + needle.len()) {
            out.push_str(&text[copied..i]);
            out.push('~');
            i += needle.len();
            copied = i;
        } else {
            i += 1;
        }
    }
    out.push_str(&text[copied..]);
    out
}

pub fn timestamp() -> String {
    chrono::Local::now()
        .format("%Y-%m-%d %H:%M:%S%.3f %:z")
        .to_string()
}

pub fn format_line(time: &str, level: Level, area: &str, message: &str) -> String {
    let level = match level {
        Level::Error => "ERROR",
        Level::Warn => "WARNING",
        _ => "INFO",
    };
    format!("{time} {level:<7} [{area}] {message}")
}

/// True when the newest session in the existing log text never wrote "Session ended".
pub fn previous_session_unfinished(text: &str) -> bool {
    match text.rfind(SESSION_SEPARATOR) {
        Some(pos) => !text[pos..].contains(SESSION_ENDED),
        None => false,
    }
}

/// The area name for a log target: our own modules lose the crate prefix,
/// messages from the window keep their "ui:" area, libraries keep their crate name.
fn area_for(target: &str) -> &str {
    if let Some(rest) = target.strip_prefix("heritara_lib::") {
        return rest;
    }
    if target == "heritara_lib" {
        return "app";
    }
    target.split("::").next().unwrap_or(target)
}

fn is_ours(target: &str) -> bool {
    target.starts_with("heritara") || target.starts_with("ui")
}

impl Log for AppLog {
    fn enabled(&self, metadata: &Metadata) -> bool {
        // Our own INFO lines; only warnings and errors from libraries, so the file isn't flooded.
        metadata.level() <= Level::Warn
            || (metadata.level() <= Level::Info && is_ours(metadata.target()))
    }

    fn log(&self, record: &Record) {
        if self.enabled(record.metadata()) {
            self.write_entry(
                record.level(),
                area_for(record.target()),
                &record.args().to_string(),
            );
        }
    }

    fn flush(&self) {
        AppLog::flush(self);
    }
}

static LOGGER: std::sync::OnceLock<AppLog> = std::sync::OnceLock::new();

/// Starts logging to `data_dir/Heritara.log`. Returns the logger, or None if the
/// file can't be opened (the app carries on without a log).
pub fn init(data_dir: &Path) -> Option<&'static AppLog> {
    let path = data_dir.join(FILE_NAME);
    let previous = fs::read_to_string(&path).unwrap_or_default();
    let home = std::env::home_dir().map(|p| p.to_string_lossy().into_owned());
    let logger = LOGGER.get_or_init(|| AppLog::open(path, home, MAX_BYTES, KEEP_BYTES));
    if log::set_logger(logger).is_ok() {
        log::set_max_level(LevelFilter::Info);
    }
    logger.write_raw(SESSION_SEPARATOR);
    if previous_session_unfinished(&previous) {
        log::warn!(target: "heritara_lib::applog", "The previous session did not close normally (crash or force quit).");
    }
    install_panic_hook();
    Some(logger)
}

pub fn logger() -> Option<&'static AppLog> {
    LOGGER.get()
}

/// Logs every panic, on any thread, with its location and stack trace.
fn install_panic_hook() {
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let thread = std::thread::current();
        let name = thread.name().unwrap_or("unnamed");
        let backtrace = std::backtrace::Backtrace::force_capture();
        if let Some(logger) = logger() {
            logger.write_entry(
                Level::Error,
                "panic",
                &format!("Unhandled error on thread '{name}': {info}\n{backtrace}"),
            );
            logger.flush();
        }
        default_hook(info);
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_file(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("heritara-{}-{name}", std::process::id()))
    }

    #[test]
    fn trim_keeps_newest_whole_lines_with_marker() {
        let path = temp_file("trim.log");
        let text: String = (0..200).map(|i| format!("line {i:04}\n")).collect();
        fs::write(&path, &text).unwrap();
        assert!(trim_file(&path, 1000, 500).unwrap());
        let out = fs::read_to_string(&path).unwrap();
        let mut lines = out.lines();
        assert_eq!(lines.next(), Some(TRIM_MARKER));
        assert!(lines.next().unwrap().starts_with("line "));
        assert!(out.ends_with("line 0199\n"));
        assert!(out.len() <= 500 + TRIM_MARKER.len() + 1);
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn logger_keeps_working_after_trim() {
        let path = temp_file("rolling.log");
        let _ = fs::remove_file(&path);
        let log = AppLog::open(path.clone(), None, 2_000, 1_000);
        for i in 0..100 {
            log.write_entry(Level::Info, "test", &format!("entry {i}"));
        }
        log.flush();
        let out = fs::read_to_string(&path).unwrap();
        assert!(out.starts_with(TRIM_MARKER));
        assert!(out.contains("entry 99"));
        assert!(out.len() < 2_100);
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn home_folder_becomes_tilde() {
        let home = Some("/Users/sam");
        assert_eq!(
            redact_home("Opened /Users/sam/Trees/a.ged", home),
            "Opened ~/Trees/a.ged"
        );
        let trace = "at /Users/sam/x.rs:1\nat /Users/sam/y.rs:2";
        assert_eq!(redact_home(trace, home), "at ~/x.rs:1\nat ~/y.rs:2");
    }

    #[test]
    fn windows_home_matches_any_case_and_slash() {
        let home = Some(r"C:\Users\Sam");
        assert_eq!(
            redact_home(r"c:\users\sam\Documents\a.ged and C:/Users/Sam/b.ged", home),
            r"~\Documents\a.ged and ~/b.ged"
        );
    }

    #[test]
    fn line_format_matches_standard() {
        let line = format_line("2026-11-24 15:00:00.000 +00:00", Level::Warn, "data", "Hi");
        assert_eq!(line, "2026-11-24 15:00:00.000 +00:00 WARNING [data] Hi");
    }

    #[test]
    fn unfinished_previous_session_is_detected() {
        let ended = format!("{SESSION_SEPARATOR}\nstart\n{SESSION_ENDED}\n");
        assert!(!previous_session_unfinished(&ended));
        let crashed = format!("{ended}{SESSION_SEPARATOR}\nstart\n");
        assert!(previous_session_unfinished(&crashed));
        assert!(!previous_session_unfinished(""));
    }

    #[test]
    fn area_names_are_short() {
        assert_eq!(area_for("heritara_lib::applog"), "applog");
        assert_eq!(area_for("ui:update"), "ui:update");
        assert_eq!(area_for("tao::platform"), "tao");
    }
}

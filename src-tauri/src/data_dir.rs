//! Finds Heritara's portable data folder ("Heritara-data") next to the app,
//! so moving the app moves its settings, logs and caches with it.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

/// Name of the data folder that sits beside the app.
pub const FOLDER_NAME: &str = "Heritara-data";

/// The data folder for a built app at `exe`.
/// On macOS the folder goes beside the `.app` bundle, never inside it.
pub fn data_dir_for_exe(exe: &Path) -> PathBuf {
    let bundle = exe.ancestors().find(|p| {
        p.extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("app"))
    });
    let base = match bundle {
        Some(app) => app.parent().unwrap_or(app),
        None => exe.parent().unwrap_or(exe),
    };
    base.join(FOLDER_NAME)
}

/// The data folder for this run. Run from source, it is in the project root (git-ignored).
pub fn data_dir() -> PathBuf {
    if cfg!(debug_assertions) {
        let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
        return manifest.parent().unwrap_or(manifest).join(FOLDER_NAME);
    }
    let exe = std::env::current_exe()
        .and_then(|p| p.canonicalize())
        .unwrap_or_else(|_| PathBuf::from("."));
    data_dir_for_exe(&exe)
}

/// Creates the folder if needed and checks Heritara can write to it.
pub fn ensure_writable(dir: &Path) -> std::io::Result<()> {
    fs::create_dir_all(dir)?;
    let probe = dir.join(".write-test");
    fs::File::create(&probe)?.write_all(b"ok")?;
    fs::remove_file(probe)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn macos_bundle_puts_folder_beside_the_app() {
        let exe = Path::new("/Users/sam/Apps/Heritara.app/Contents/MacOS/Heritara");
        assert_eq!(
            data_dir_for_exe(exe),
            Path::new("/Users/sam/Apps/Heritara-data")
        );
    }

    #[test]
    fn plain_executable_puts_folder_beside_it() {
        let exe = Path::new("/opt/heritara/Heritara");
        assert_eq!(
            data_dir_for_exe(exe),
            Path::new("/opt/heritara/Heritara-data")
        );
    }

    #[test]
    fn writable_folder_is_created() {
        let dir = std::env::temp_dir().join(format!("heritara-test-{}", std::process::id()));
        ensure_writable(&dir.join("nested")).unwrap();
        assert!(dir.join("nested").is_dir());
        fs::remove_dir_all(dir).unwrap();
    }
}

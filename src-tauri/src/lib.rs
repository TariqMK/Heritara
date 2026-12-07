//! Heritara's desktop shell: sets up the portable data folder and log file,
//! opens the main window, and offers the commands the interface calls.

mod applog;
mod checks;
mod data_dir;
pub mod gedcom;
mod session;

use std::time::Instant;

use serde::Serialize;
use std::sync::Mutex;
use std::sync::atomic::Ordering;

use tauri::{Emitter, Manager, RunEvent, WebviewUrl, WebviewWindowBuilder};

use session::{QuitConfirmed, Session, SessionState};

pub const APP_NAME: &str = "Heritara";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// What the interface needs to know about this copy of the app.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    name: &'static str,
    version: String,
    build_kind: &'static str,
    os: String,
    platform: &'static str,
    data_dir: String,
    log_file: String,
    /// Set when the data folder can't be written to, with the reason.
    data_dir_error: Option<String>,
}

/// "release", "branch" or "development", from the version text.
pub fn build_kind(version: &str) -> &'static str {
    let (core, pre) = match version.split_once('-') {
        Some((c, p)) => (c, Some(p)),
        None => (version, None),
    };
    let core_ok = core.split('.').count() == 3
        && core
            .split('.')
            .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()));
    if !core_ok {
        return "development";
    }
    match pre {
        None => "release",
        Some(pre) => match pre.rsplit_once('.') {
            Some((label, n))
                if !label.is_empty()
                    && label
                        .bytes()
                        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
                    && !n.is_empty()
                    && n.bytes().all(|b| b.is_ascii_digit())
                    && pre != "dev" =>
            {
                "branch"
            }
            _ => "development",
        },
    }
}

/// The OS name and version, written like "macOS 26.1", "Windows 10.0.26100" or "Ubuntu 24.04".
pub fn os_label() -> String {
    let info = os_info::get();
    let name = match info.os_type() {
        os_info::Type::Macos => "macOS".to_string(),
        other => other.to_string(),
    };
    match info.version() {
        os_info::Version::Unknown => name,
        v => format!("{name} {v}"),
    }
}

fn platform() -> &'static str {
    if cfg!(target_os = "macos") {
        "macos"
    } else if cfg!(target_os = "windows") {
        "windows"
    } else {
        "linux"
    }
}

fn shown_path(path: &std::path::Path) -> String {
    let home = std::env::home_dir().map(|p| p.to_string_lossy().into_owned());
    applog::redact_home(&path.to_string_lossy(), home.as_deref())
}

#[tauri::command]
fn app_info(info: tauri::State<'_, AppInfo>) -> AppInfo {
    info.inner().clone()
}

/// Lets the interface write to the log file. Areas from the window start with "ui:".
#[tauri::command]
fn log_from_ui(level: String, area: String, message: String) {
    let target = format!("ui:{area}");
    let level = match level.as_str() {
        "error" => log::Level::Error,
        "warning" => log::Level::Warn,
        _ => log::Level::Info,
    };
    if let Some(logger) = applog::logger() {
        logger.write_entry(level, &target, &message);
    }
}

/// Writes buffered log lines to disk (used before View Logs).
#[tauri::command]
fn flush_log() {
    if let Some(logger) = applog::logger() {
        logger.flush();
    }
}

#[cfg(target_os = "macos")]
fn build_menu(app: &tauri::AppHandle) -> tauri::Result<tauri::menu::Menu<tauri::Wry>> {
    use tauri::menu::Submenu;
    use tauri::menu::{HELP_SUBMENU_ID, Menu, MenuItem, PredefinedMenuItem};
    let menu = Menu::default(app)?;
    let item =
        |id: &str, text: &str, keys: &str| MenuItem::with_id(app, id, text, true, Some(keys));
    let submenu = |title: &str| -> Option<Submenu<tauri::Wry>> {
        menu.items().ok()?.into_iter().find_map(|i| {
            let sub = i.as_submenu()?.clone();
            (sub.text().ok()? == title).then_some(sub)
        })
    };
    // The standard Quit item ends the app without asking. Replace it with one that goes
    // through AppHandle::exit, so unsaved changes can be saved first.
    if let Some(app_menu) = submenu(APP_NAME) {
        let items = app_menu.items()?;
        let quit_at = items.iter().position(|i| {
            i.as_predefined_menuitem()
                .and_then(|p| p.text().ok())
                .is_some_and(|t| t.starts_with("Quit"))
        });
        match quit_at {
            Some(at) => {
                app_menu.remove_at(at)?;
                app_menu.insert(
                    &item("quit", &format!("Quit {APP_NAME}"), "CmdOrCtrl+Q")?,
                    at,
                )?;
            }
            None => {
                log::warn!("Quit menu item not found; quitting won't ask about unsaved changes")
            }
        }
    }
    if let Some(file) = submenu("File") {
        file.insert(&item("new", "New Tree", "CmdOrCtrl+N")?, 0)?;
        file.insert(&item("open", "Open…", "CmdOrCtrl+O")?, 1)?;
        file.insert(&PredefinedMenuItem::separator(app)?, 2)?;
        file.insert(&item("save", "Save", "CmdOrCtrl+S")?, 3)?;
        file.insert(&item("save-as", "Save As…", "CmdOrCtrl+Shift+S")?, 4)?;
        file.insert(&PredefinedMenuItem::separator(app)?, 5)?;
        file.insert(
            &MenuItem::with_id(
                app,
                "export-551",
                "Export as GEDCOM 5.5.1…",
                true,
                None::<&str>,
            )?,
            6,
        )?;
        file.insert(
            &MenuItem::with_id(app, "export-image", "Export Image…", true, None::<&str>)?,
            7,
        )?;
        file.insert(&PredefinedMenuItem::separator(app)?, 8)?;
    }
    // View menu: switch views and move through the people you have looked at.
    if let Some(view) = submenu("View") {
        view.insert(&item("view-person", "Person", "CmdOrCtrl+1")?, 0)?;
        view.insert(&item("view-pedigree", "Pedigree", "CmdOrCtrl+2")?, 1)?;
        view.insert(&item("view-tree", "Family Tree", "CmdOrCtrl+3")?, 2)?;
        view.insert(&PredefinedMenuItem::separator(app)?, 3)?;
        view.insert(&item("back", "Back", "CmdOrCtrl+[")?, 4)?;
        view.insert(&item("forward", "Forward", "CmdOrCtrl+]")?, 5)?;
        view.insert(&PredefinedMenuItem::separator(app)?, 6)?;
    }
    // Undo and Redo go to the window, which undoes typing in a field or the last tree edit.
    if let Some(edit) = submenu("Edit") {
        let first_two: Vec<String> = edit
            .items()?
            .iter()
            .take(2)
            .filter_map(|i| i.as_predefined_menuitem().and_then(|p| p.text().ok()))
            .collect();
        if first_two == ["Undo", "Redo"] {
            edit.remove_at(0)?;
            edit.remove_at(0)?;
            edit.insert(&item("undo", "Undo", "CmdOrCtrl+Z")?, 0)?;
            edit.insert(&item("redo", "Redo", "CmdOrCtrl+Shift+Z")?, 1)?;
        } else {
            log::warn!(
                "Edit menu layout not recognised ({first_two:?}); tree undo uses the keyboard only"
            );
        }
    }
    if let Some(help) = menu
        .get(HELP_SUBMENU_ID)
        .and_then(|m| m.as_submenu().cloned())
    {
        help.append(&MenuItem::with_id(
            app,
            "report-problem",
            "Report a Problem…",
            true,
            None::<&str>,
        )?)?;
        help.append(&PredefinedMenuItem::separator(app)?)?;
        help.append(&MenuItem::with_id(
            app,
            "view-logs",
            "View Logs",
            true,
            None::<&str>,
        )?)?;
    }
    Ok(menu)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let started = Instant::now();
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--check") {
        std::process::exit(checks::check_mode());
    }
    // --self-test builds the window hidden, checks the build and exits. It uses a temporary
    // folder, so nothing is written beside the app.
    let self_test = args.iter().any(|a| a == "--self-test");
    let data = if self_test {
        std::env::temp_dir().join(format!("heritara-self-test-{}", std::process::id()))
    } else {
        data_dir::data_dir()
    };
    let data_dir_error = data_dir::ensure_writable(&data)
        .err()
        .map(|e| e.to_string());
    if data_dir_error.is_none() && !self_test {
        applog::init(&data);
    }
    let test_dir = data.clone();

    let version = VERSION.to_string();
    let kind = build_kind(&version);
    let os = os_label();
    let info = AppInfo {
        name: APP_NAME,
        version: version.clone(),
        build_kind: kind,
        os: os.clone(),
        platform: platform(),
        data_dir: data.to_string_lossy().into_owned(),
        log_file: data.join(applog::FILE_NAME).to_string_lossy().into_owned(),
        data_dir_error,
    };

    let source = if cfg!(debug_assertions) {
        "run from source"
    } else {
        "built app"
    };
    let locale = sys_locale::get_locale().unwrap_or_else(|| "unknown".into());
    log::info!("{APP_NAME} v{version} ({kind} build, {source})");
    log::info!("OS: {os} ({})", std::env::consts::ARCH);
    log::info!(
        "Runtime: Tauri {}, WebView {}",
        tauri::VERSION,
        tauri::webview_version().unwrap_or_else(|e| format!("unknown ({e})"))
    );
    log::info!("Locale: {locale}");
    log::info!("Data folder: {}", shown_path(&data));
    log::info!("Settings changed from default: none");

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .manage(info)
        .manage::<SessionState>(Mutex::new(Session::default()))
        .manage(QuitConfirmed::default())
        .invoke_handler(tauri::generate_handler![
            app_info,
            log_from_ui,
            self_test_report,
            flush_log,
            session::tree_state,
            session::tree_new,
            session::tree_open,
            session::tree_save,
            session::tree_save_as,
            session::tree_export_551,
            session::export_image,
            session::tree_close,
            session::tree_undo,
            session::tree_redo,
            session::person_add,
            session::person_update,
            session::person_remove,
            session::link_parent,
            session::link_partner,
            session::link_child,
            session::unlink,
            session::family_set_marriage,
            session::quit_confirmed,
        ])
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event
                && must_confirm_quit(window.app_handle())
            {
                api.prevent_close();
            }
        })
        .setup(move |app| {
            #[cfg(target_os = "macos")]
            {
                app.set_menu(build_menu(app.handle())?)?;
                app.on_menu_event(|app, event| {
                    const OURS: [&str; 15] = [
                        "view-person",
                        "view-pedigree",
                        "view-tree",
                        "back",
                        "forward",
                        "report-problem",
                        "view-logs",
                        "new",
                        "open",
                        "save",
                        "save-as",
                        "export-551",
                        "export-image",
                        "undo",
                        "redo",
                    ];
                    let id = event.id().as_ref();
                    if id == "quit" {
                        log::info!("Menu: quit");
                        app.exit(0);
                        return;
                    }
                    if OURS.contains(&id) {
                        log::info!("Menu: {id}");
                        let _ = app.emit("menu", id);
                    }
                });
            }

            let mut builder = WebviewWindowBuilder::new(app, "main", WebviewUrl::default())
                .title(APP_NAME)
                .inner_size(1200.0, 780.0)
                .min_inner_size(720.0, 480.0)
                .visible(!self_test)
                // Keep web storage out of the system's app-data folders: settings live in Heritara-data.
                .incognito(true);
            if self_test {
                builder = self_test_hooks(builder, test_dir.clone());
            }
            #[cfg(not(target_os = "macos"))]
            let builder = builder.data_directory(data.join("WebView"));
            let window = builder.build()?;

            let monitors = window.available_monitors().map(|m| m.len()).unwrap_or(0);
            let scale = window.scale_factor().unwrap_or(1.0);
            log::info!("Screens: {monitors}, display scale {scale}");
            log::info!("Startup finished in {} ms", started.elapsed().as_millis());
            Ok(())
        })
        .build(tauri::generate_context!());

    let app = match app {
        Ok(app) => app,
        Err(e) => {
            log::error!("The app could not start: {e}");
            panic!("error while starting Heritara: {e}");
        }
    };

    app.run(|handle, event| match event {
        RunEvent::ExitRequested { api, .. } if must_confirm_quit(handle) => api.prevent_exit(),
        RunEvent::Exit => {
            if let Some(logger) = applog::logger() {
                logger.write_entry(log::Level::Info, "app", applog::SESSION_ENDED);
                logger.flush();
            }
        }
        _ => {}
    });
}

/// The self-test's temporary folder, set only during `--self-test`.
static SELF_TEST_DIR: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();
static SELF_TEST_DONE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Ends the self-test: prints any problems and the version, removes the temporary folder, exits.
fn finish_self_test(problems: Vec<String>) -> ! {
    if let Some(dir) = SELF_TEST_DIR.get() {
        let _ = std::fs::remove_dir_all(dir);
    }
    for p in &problems {
        checks::say(&format!("Self-test failed: {p}"));
    }
    checks::say(&format!("{APP_NAME} v{VERSION}"));
    std::process::exit(if problems.is_empty() { 0 } else { 1 });
}

/// Sent by the window during `--self-test`, once its interface has mounted (or not).
/// Runs the build and file checks and ends the self-test. Does nothing in a normal run.
#[tauri::command]
fn self_test_report(app: tauri::AppHandle, mounted: bool) {
    let Some(dir) = SELF_TEST_DIR.get() else {
        return;
    };
    if SELF_TEST_DONE.swap(true, Ordering::SeqCst) {
        return;
    }
    let mut problems = Vec::new();
    if !mounted {
        problems.push("the window's interface didn't start".into());
    }
    problems.extend(checks::app_checks(&app));
    problems.extend(checks::file_checks(dir));
    finish_self_test(problems);
}

/// Hooks for `--self-test`: when the hidden window has loaded its page, asks it whether the
/// interface mounted (it reports through `self_test_report`). Fails if that takes over 60 s.
fn self_test_hooks<'a, R: tauri::Runtime, M: Manager<R>>(
    builder: WebviewWindowBuilder<'a, R, M>,
    dir: std::path::PathBuf,
) -> WebviewWindowBuilder<'a, R, M> {
    let _ = SELF_TEST_DIR.set(dir);
    std::thread::spawn(|| {
        std::thread::sleep(std::time::Duration::from_secs(60));
        if !SELF_TEST_DONE.swap(true, Ordering::SeqCst) {
            finish_self_test(vec!["the window didn't report back within 60 s".into()]);
        }
    });
    builder.on_page_load(|window, payload| {
        if payload.event() != tauri::webview::PageLoadEvent::Finished {
            return;
        }
        // Wait up to 20 s for the main layout, then report.
        let _ = window.eval(
            "(function(){var n=0;var t=setInterval(function(){var ok=!!document.querySelector('.shell');\
             if(ok||++n>=200){clearInterval(t);window.__TAURI_INTERNALS__.invoke('self_test_report',{mounted:ok});}},100);})();",
        );
    })
}

/// True when the tree has unsaved changes and the user hasn't answered the dialog yet.
/// Asks the window to show the Save / Don't Save / Cancel dialog.
fn must_confirm_quit(app: &tauri::AppHandle) -> bool {
    if app.state::<QuitConfirmed>().0.load(Ordering::SeqCst) {
        return false;
    }
    let dirty = app
        .state::<SessionState>()
        .lock()
        .map(|s| s.is_dirty())
        .unwrap_or(false);
    if dirty {
        log::info!("Close requested with unsaved changes; asking the user");
        let _ = app.emit("confirm-quit", ());
    }
    dirty
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_kinds() {
        assert_eq!(build_kind("0.0.0-dev"), "development");
        assert_eq!(build_kind("2.4.0"), "release");
        assert_eq!(build_kind("1.5.0-new-sync.1"), "branch");
        assert_eq!(build_kind("banana"), "development");
    }
}

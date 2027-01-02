//! Commands the web view can call, one file per part of the app. Keep this list in step with
//! `build.rs` and `capabilities/`.

mod connections;
mod rules;
mod saved;
mod sharing;
mod system;
mod updates;
mod voice;
mod window;

pub use connections::*;
pub use rules::*;
pub use saved::*;
pub use sharing::*;
pub use system::*;
pub use updates::*;
pub use voice::*;
pub use window::*;

use crate::chats::{self, ChatView};
use crate::connections::{unix_now, ConnectionsView};
use crate::desktop::{openable, TauriBrowser};
use crate::items::{self, ItemKind, ItemList};
use crate::registry::AppRegistry;
use crate::session::{self, check_png};
use crate::share::{self, ShareResult};
use crate::state::AppState;
use crate::tools::{
    self, FilesPreview, RuleTest, SampleFiles, SampleText, ValuesPreview, VariableInfo,
};
use crate::transfer;
use crate::video;
use crate::windowing;
use cargoframe_config::{General, Safe, Video};
use cargoframe_connectors::{Describe, OptionItem};
use cargoframe_i18n::{t, tf};
use cargoframe_layout::{templates, validate, ConnectionKind, FilesBlock, Layout};
use cargoframe_rules::Rule;
use cargoframe_safe::ladder::PickedFolder;
use cargoframe_window::view::{issue_views, IssueView, SessionView};
use serde::Serialize;
use tauri::ipc::{InvokeBody, Request, Response};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_dialog::{DialogExt as _, MessageDialogButtons, MessageDialogKind};
use tauri_plugin_opener::OpenerExt as _;

#[derive(Serialize)]
pub struct AppInfo {
    version: &'static str,
    os: &'static str,
    config_dir: String,
    data_dir: String,
    tray_available: bool,
    /// The services this build has (a company build can leave some out), less those the
    /// organisation's policy leaves out.
    connectors: Vec<cargoframe_connectors::Kind>,
    /// What the organisation decided for everyone (empty when it decided nothing).
    policy: cargoframe_config::Policy,
}

fn os_name() -> &'static str {
    if cfg!(windows) {
        "windows"
    } else if cfg!(target_os = "linux") {
        "linux"
    } else if cfg!(target_os = "macos") {
        "macos"
    } else {
        "other"
    }
}

#[tauri::command]
pub fn app_info(state: State<'_, AppState>) -> AppInfo {
    let policy = state.store.policy();
    AppInfo {
        version: env!("CARGO_PKG_VERSION"),
        os: os_name(),
        config_dir: state.store.dirs().config().display().to_string(),
        data_dir: state.store.dirs().data().display().to_string(),
        tray_available: state.tray_available,
        connectors: cargoframe_connectors::available_kinds()
            .into_iter()
            .filter(|k| policy.allows_service(k.key()))
            .collect(),
        policy,
    }
}

#[tauri::command]
pub fn get_general(state: State<'_, AppState>) -> Result<General, String> {
    state
        .store
        .load_or_default::<General>()
        .map_err(|e| e.to_string())
}

/// The language the windows speak (Settings, Preferences, or the computer's).
#[tauri::command]
pub fn get_language() -> crate::language::LanguageInfo {
    crate::language::info()
}

#[tauri::command]
pub fn set_general(
    app: AppHandle,
    state: State<'_, AppState>,
    general: General,
) -> Result<(), String> {
    let accent = cargoframe_config::normalize_accent(&general.accent)
        .ok_or(t("The accent colour must look like #4f8ee0"))?;
    let general = General { accent, ..general };
    let was_debug = crate::debug::is_on(&state.store);
    state.store.save(&general).map_err(|e| e.to_string())?;
    // debug mode turned on or off: the windows open start or stop saying what they show
    if general.debug != was_debug {
        let _ = app.emit("debug-changed", general.debug);
    }
    // typing by voice turned off: the microphone closes and the model is let go now (#189)
    if !general.voice.enabled {
        state.voice.turn_off();
        crate::voice::set_on(&app, false);
    }
    // the arrow of the tray icon follows the accent
    crate::tray::refresh_icon(&app);
    // the tray menu speaks the language chosen
    let before = cargoframe_i18n::language();
    if crate::language::apply(&general.language) != before {
        crate::tray::refresh_menu(&app);
        // a window kept ready was drawn in the old language: let the next capture build a new one
        crate::windowing::release_hidden_captures(&app);
    }
    Ok(())
}

// ----- what is kept (Settings, Files & backup) -----

/// What CargoFrame keeps on this computer, by kind, and where.
#[derive(Serialize)]
pub struct DataReport {
    pub areas: Vec<crate::cleanup::Area>,
    pub config_dir: String,
    pub data_dir: String,
}

#[tauri::command]
pub async fn get_data_report(app: AppHandle) -> Result<DataReport, String> {
    // off the main thread: the folders are walked to add up what they hold
    blocking(move || {
        let dirs = app.state::<AppState>().store.dirs().clone();
        DataReport {
            areas: crate::cleanup::report(dirs.data()),
            config_dir: dirs.config().display().to_string(),
            data_dir: dirs.data().display().to_string(),
        }
    })
    .await
}

/// Clearing data in use would break a window that is open or a recording that is running.
fn busy(state: &AppState) -> Result<(), String> {
    if state.sessions.count() > 0 {
        return Err(t("Close the capture windows first: they are using some of it.").into());
    }
    if !matches!(
        state.recording.view(),
        crate::video::RecordingView::Idle | crate::video::RecordingView::Failed { .. }
    ) {
        return Err(t("A recording is running: stop it first.").into());
    }
    Ok(())
}

/// Remove the kinds of data named (`work`, `kept`, `logs`, `updates`).
#[tauri::command]
pub async fn clean_data(
    app: AppHandle,
    areas: Vec<String>,
) -> Result<crate::cleanup::Cleaned, String> {
    blocking(move || {
        let state = app.state::<AppState>();
        busy(&state)?;
        Ok(crate::cleanup::clean(state.store.dirs().data(), &areas))
    })
    .await?
}

/// Put CargoFrame back as a new install is: sign-ins forgotten, settings, layouts, triggers and
/// everything it kept removed. The program itself stays.
#[tauri::command]
pub async fn reset_everything(app: AppHandle) -> Result<crate::cleanup::Cleaned, String> {
    // off the main thread: the credential store may wait, and the folders take a moment
    let worker = app.clone();
    let done = blocking(move || -> Result<crate::cleanup::Cleaned, String> {
        let state = worker.state::<AppState>();
        busy(&state)?;
        // Passwords and tokens live in the credential store, not in a settings file.
        for id in state
            .store
            .list_ids(cargoframe_config::Kind::Connections)
            .unwrap_or_default()
        {
            // one the organisation's policy leaves out, or broken: its secrets go with it
            state.connections.forget_all_secrets(&state.store, &id);
        }
        // the token used to check for updates, if one was set
        let _ = state.updates.set_token("");
        let dirs = state.store.dirs();
        let mut done = crate::cleanup::clean_all(dirs.data());
        let settings = crate::cleanup::reset_settings(dirs.config());
        done.files += settings.files;
        done.bytes += settings.bytes;
        done.left += settings.left;
        Ok(done)
    })
    .await??;
    // the shortcuts and the tray belong to the main thread
    let main = app.clone();
    app.run_on_main_thread(move || {
        crate::triggers::reload(&main);
        crate::tray::refresh_menu(&main);
        crate::tray::refresh_icon(&main);
    })
    .map_err(|e| e.to_string())?;
    Ok(done)
}

/// Debug mode: the GitHub connections, and whether the bug report layout and shortcut are made.
#[tauri::command]
pub fn debug_setup_status(state: State<'_, AppState>) -> crate::debug::Setup {
    crate::debug::setup_status(&state.store)
}

/// Debug mode: make the bug report layout and its shortcut (what is there is kept).
#[tauri::command]
pub fn setup_debug_report(
    app: AppHandle,
    state: State<'_, AppState>,
    connection_id: Option<String>,
) -> Result<crate::debug::Setup, String> {
    let done = crate::debug::setup(&state.store, connection_id.as_deref())?;
    crate::triggers::reload(&app);
    crate::tray::refresh_menu(&app);
    Ok(done)
}

/// Debug mode: *Check this PC*: the real tests on this computer, kept as a report.
#[tauri::command]
pub async fn check_this_pc(app: AppHandle) -> Result<crate::pc_check::Check, String> {
    blocking(move || crate::pc_check::run(&app)).await
}

/// Debug mode: what a window shows now (it only sends while the mode is on).
#[tauri::command]
pub fn report_view(view: crate::debug::View) {
    crate::debug::report(view);
}

#[tauri::command]
pub fn get_autostart() -> Result<bool, String> {
    crate::autostart::is_enabled()
}

#[tauri::command]
pub fn set_autostart(enabled: bool) -> Result<(), String> {
    crate::autostart::set(enabled)
}

/// Other programs Windows starts as CargoFrame at sign-in (an older copy), for Preferences.
#[tauri::command]
pub fn autostart_others() -> Vec<String> {
    crate::autostart::others()
}

/// Stop them (Windows asks for the administrator's right); what is left.
#[tauri::command]
pub async fn remove_autostart_others() -> Result<Vec<String>, String> {
    tauri::async_runtime::spawn_blocking(crate::autostart::remove_others)
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn open_config_folder(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    let dir = state.store.dirs().config();
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    app.opener()
        .open_path(dir.display().to_string(), None::<&str>)
        .map_err(|e| e.to_string())
}

/// Run something that may wait on the credential store or the network off the UI thread.
async fn blocking<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| tf("The task stopped unexpectedly: {e}", &[("e", &e)]))
}

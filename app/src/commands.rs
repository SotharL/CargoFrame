//! Commands the web view can call. Keep this list in step with `build.rs` and
//! `capabilities/`.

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
pub fn get_data_report(state: State<'_, AppState>) -> DataReport {
    let dirs = state.store.dirs();
    DataReport {
        areas: crate::cleanup::report(dirs.data()),
        config_dir: dirs.config().display().to_string(),
        data_dir: dirs.data().display().to_string(),
    }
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
pub fn clean_data(
    state: State<'_, AppState>,
    areas: Vec<String>,
) -> Result<crate::cleanup::Cleaned, String> {
    busy(&state)?;
    Ok(crate::cleanup::clean(state.store.dirs().data(), &areas))
}

/// Put CargoFrame back as a new install is: sign-ins forgotten, settings, layouts, triggers and
/// everything it kept removed. The program itself stays.
#[tauri::command]
pub fn reset_everything(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<crate::cleanup::Cleaned, String> {
    busy(&state)?;
    // Passwords and tokens live in the credential store, not in a settings file.
    for id in state
        .store
        .list_ids(cargoframe_config::Kind::Connections)
        .unwrap_or_default()
    {
        // one the organisation's policy leaves out too: its secrets go with it
        if let Ok(c) = state.connections.load_saved(&state.store, &id) {
            state.connections.forget_secrets(&id, c.settings.kind());
        }
    }
    let dirs = state.store.dirs();
    let mut done = crate::cleanup::clean_all(dirs.data());
    let settings = crate::cleanup::reset_settings(dirs.config());
    done.files += settings.files;
    done.bytes += settings.bytes;
    done.left += settings.left;
    crate::triggers::reload(&app);
    crate::tray::refresh_menu(&app);
    crate::tray::refresh_icon(&app);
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

// ----- the CargoFrame window -----

/// What the window shows for the current capture.
#[tauri::command]
pub fn get_session(
    window: tauri::WebviewWindow,
    state: State<'_, AppState>,
) -> Result<SessionView, String> {
    state
        .sessions
        .for_label(window.label())
        .map(|s| s.view.clone())
        .ok_or_else(|| t("There is no capture to show").to_string())
}

/// The screenshot as PNG bytes (sent raw, not as JSON numbers).
#[tauri::command]
pub fn get_session_image(
    window: tauri::WebviewWindow,
    state: State<'_, AppState>,
) -> Result<Response, String> {
    state
        .sessions
        .for_label(window.label())
        .map(|s| Response::new(s.png.clone()))
        .ok_or_else(|| t("There is no capture to show").to_string())
}

/// The recording of a video capture, as MP4 bytes (sent raw), for the window to play.
#[tauri::command]
pub fn get_session_clip(
    window: tauri::WebviewWindow,
    state: State<'_, AppState>,
) -> Result<Response, String> {
    let session = state
        .sessions
        .for_label(window.label())
        .ok_or_else(|| t("There is no capture to show").to_string())?;
    let clip = session
        .clip
        .as_ref()
        .ok_or_else(|| t("This capture has no recording").to_string())?;
    video::read_clip(&clip.path, video::PREVIEW_LIMIT).map(Response::new)
}

#[tauri::command]
pub fn close_capture(window: tauri::WebviewWindow) {
    // only the window that asked: the other CargoFrame windows stay open
    if windowing::is_capture_label(window.label()) {
        let _ = window.close();
    }
}

/// "Edit layout": open Settings on the layouts page.
#[tauri::command]
pub fn edit_layout(app: AppHandle, layout_id: Option<String>) {
    let page = match layout_id {
        Some(id) if cargoframe_config::valid_id(&id) => format!("layouts/{id}"),
        _ => "layouts".to_string(),
    };
    windowing::open_settings_at(&app, &page);
}

/// Open Settings on one of its pages (for example `connections`, to reconnect).
#[tauri::command]
pub fn open_settings(app: AppHandle, page: String) {
    // the pages, then the names they had before 0.7 (Settings follows them)
    const PAGES: [&str; 15] = [
        "connections",
        "layouts",
        "triggers",
        "rules",
        "video",
        "preferences",
        "files",
        "system",
        "setup",
        "infotypes",
        "general",
        "data",
        "about",
        "safe",
        "updates",
    ];
    if PAGES.contains(&page.as_str()) {
        windowing::open_settings_at(&app, &page);
    } else {
        windowing::open_settings(&app);
    }
}

// ----- triggers -----

/// How shortcuts work on this desktop, and the ones that could not be set, by trigger id.
#[tauri::command]
pub fn get_shortcut_status(state: State<'_, AppState>) -> cargoframe_shortcuts::Status {
    state.shortcut_status()
}

// ----- items: triggers, layouts, data rules, info types -----

#[tauri::command]
pub fn list_items(state: State<'_, AppState>, kind: ItemKind) -> Result<ItemList, String> {
    items::list(&state.store, kind)
}

#[tauri::command]
pub fn save_item(
    app: AppHandle,
    state: State<'_, AppState>,
    kind: ItemKind,
    id: String,
    item: serde_json::Value,
) -> Result<(), String> {
    items::save(&state.store, kind, &id, item)?;
    match kind {
        ItemKind::Trigger => crate::triggers::reload(&app),
        // Settings (an address, a project) may have changed: forget what was cached.
        ItemKind::Connection => state.connections.invalidate(&id),
        _ => {}
    }
    Ok(())
}

#[tauri::command]
pub fn delete_item(
    app: AppHandle,
    state: State<'_, AppState>,
    kind: ItemKind,
    id: String,
) -> Result<(), String> {
    if kind == ItemKind::Connection {
        // Take its passwords and tokens out of the credential store along with it.
        if let Ok(c) = state.connections.load(&state.store, &id) {
            state.connections.forget_secrets(&id, c.settings.kind());
        }
    }
    items::delete(&state.store, kind, &id)?;
    if kind == ItemKind::Trigger {
        crate::triggers::reload(&app);
    }
    Ok(())
}

#[tauri::command]
pub fn new_item_id(
    state: State<'_, AppState>,
    kind: ItemKind,
    name: String,
) -> Result<String, String> {
    items::new_id(&state.store, kind, &name)
}

/// The builder's status chips for a layout that may not be saved yet.
#[tauri::command]
pub fn validate_layout(state: State<'_, AppState>, layout: Layout) -> Vec<IssueView> {
    let registry = AppRegistry::from_store(&state.store, &state.connections);
    issue_views(&validate(&layout, &registry))
}

/// What each sharing button of a layout does with the other blocks, for the builder: which it
/// sends, which its destination cannot take (and why), and what the destination can take at all.
/// Asked of the same code the share uses, so the builder never keeps a table of its own.
#[tauri::command]
pub fn button_reach(
    state: State<'_, AppState>,
    layout: Layout,
) -> std::collections::BTreeMap<String, cargoframe_layout::Reach> {
    let registry = AppRegistry::from_store(&state.store, &state.connections);
    tools::button_reach(&layout, &registry)
}

// ----- layout templates -----

/// A starting point for a layout, as the list shows it.
#[derive(Serialize)]
pub struct TemplateView {
    key: &'static str,
    name: &'static str,
    description: &'static str,
    /// The service's kind (`jira`, `x`, `custom`...); `None` for the one that saves locally.
    service: Option<&'static str>,
}

/// The ready-made layouts, one or two for each kind of destination.
#[tauri::command]
pub fn list_layout_templates(state: State<'_, AppState>) -> Vec<TemplateView> {
    let debug = crate::debug::is_on(&state.store);
    templates::TEMPLATES
        .iter()
        // the CargoFrame bug report is for debug mode
        .filter(|t| debug || t.key != "cargoframe-report")
        // a service this build leaves out has no templates either
        .filter(|t| {
            t.service.is_none_or(|k| {
                crate::connections::kind_of_layout(k).is_some_and(cargoframe_connectors::available)
            })
        })
        .map(|t| TemplateView {
            key: t.key,
            name: cargoframe_i18n::t(t.name),
            description: cargoframe_i18n::t(t.description),
            service: t.service.map(ConnectionKind::key),
        })
        .collect()
}

/// A template as an unsaved layout for one of the person's connections. Nothing is written:
/// saving it from the builder makes a copy and the template stays as it is.
#[tauri::command]
pub fn layout_from_template(
    state: State<'_, AppState>,
    key: String,
    connection_id: Option<String>,
) -> Result<Layout, String> {
    let info = templates::info(&key).ok_or(t("That template does not exist"))?;
    let connection_id = connection_id.filter(|c| !c.trim().is_empty());
    if let Some(c) = &connection_id {
        let known = cargoframe_config::valid_id(c)
            && state
                .store
                .list_ids(cargoframe_config::Kind::Connections)
                .map_err(|e| e.to_string())?
                .contains(c);
        if !known {
            return Err(t("That connection does not exist").into());
        }
    }
    if info.service.is_some() && connection_id.is_none() {
        return Err(tf(
            "\u{201c}{name}\u{201d} needs a connection to be built for",
            &[("name", &info.name)],
        ));
    }
    templates::build(&key, connection_id.as_deref())
        .ok_or_else(|| t("That template could not be built").into())
}

// ----- export and import of settings -----

/// Ask where to save, then write the chosen layouts, data rules and info types there. `None`
/// when the person cancels the dialog. The file holds no connection, secret or shortcut.
#[tauri::command]
pub async fn export_settings(
    app: AppHandle,
    selection: Vec<transfer::Selection>,
) -> Result<Option<String>, String> {
    blocking(move || {
        let state = app.state::<AppState>();
        let m = session::now();
        let stamp = format!(
            "{:04}-{:02}-{:02} {:02}:{:02}",
            m.year, m.month, m.day, m.hour, m.minute
        );
        let text = transfer::export(&state.store, &selection, &stamp)?;
        let Some(path) = app
            .dialog()
            .file()
            .set_title(t("Export settings"))
            .set_file_name(format!(
                "cargoframe-settings-{:04}-{:02}-{:02}.json",
                m.year, m.month, m.day
            ))
            .add_filter(t("CargoFrame settings"), &["json"])
            .blocking_save_file()
            .and_then(|p| p.into_path().ok())
        else {
            return Ok(None);
        };
        std::fs::write(&path, text)
            .map_err(|e| tf("The file could not be written: {e}", &[("e", &e)]))?;
        Ok(Some(path.display().to_string()))
    })
    .await?
}

/// What the import window shows after a file is opened.
#[derive(Serialize)]
pub struct ImportPreview {
    file_name: String,
    items: Vec<transfer::PreviewItem>,
}

/// Ask for a settings file, read and check it, and say what is in it. Nothing is changed yet.
/// `None` when the person cancels the dialog.
#[tauri::command]
pub async fn open_import(app: AppHandle) -> Result<Option<ImportPreview>, String> {
    blocking(move || {
        let state = app.state::<AppState>();
        let Some(path) = app
            .dialog()
            .file()
            .set_title(t("Import settings"))
            .add_filter(t("CargoFrame settings"), &["json"])
            .blocking_pick_file()
            .and_then(|p| p.into_path().ok())
        else {
            return Ok(None);
        };
        let size = std::fs::metadata(&path)
            .map_err(|e| tf("The file could not be read: {e}", &[("e", &e)]))?
            .len();
        if size > transfer::MAX_FILE_BYTES {
            return Err(t("This file is too large to be a CargoFrame settings file").to_string());
        }
        let text = std::fs::read_to_string(&path)
            .map_err(|_| t("The file could not be read as text").to_string())?;
        let entries = transfer::parse(&text)?;
        let items = transfer::preview(&state.store, &entries);
        state.set_pending_import(Some(entries));
        let file_name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        Ok(Some(ImportPreview { file_name, items }))
    })
    .await?
}

/// Bring in what the person picked from the file opened last, each item skipped, replaced or
/// kept as a copy.
#[tauri::command]
pub async fn apply_import(
    app: AppHandle,
    picks: Vec<transfer::Pick>,
) -> Result<transfer::Report, String> {
    blocking(move || {
        let state = app.state::<AppState>();
        let entries = state
            .take_pending_import()
            .ok_or(t("Open a settings file first"))?;
        Ok(transfer::apply(&state.store, &entries, &picks))
    })
    .await?
}

/// Forget the opened file without importing anything.
#[tauri::command]
pub fn discard_import(state: State<'_, AppState>) {
    state.set_pending_import(None);
}

/// Built-in variables and one per data rule, for the variable picker.
#[tauri::command]
pub fn list_variables(state: State<'_, AppState>) -> Vec<VariableInfo> {
    tools::variables(&state.store)
}

// ----- data rules -----

/// Try a rule. Without a folder, the project folder of the last capture is used.
#[tauri::command]
pub async fn test_rule(
    state: State<'_, AppState>,
    rule: Rule,
    folder: Option<String>,
) -> Result<RuleTest, String> {
    // The folder typed in, else the last capture's.
    let folder = folder
        .filter(|f| !f.trim().is_empty())
        .or_else(|| last_folder(&state));
    // values made from other values are previewed with the saved rules and the last capture's
    let others = saved_rules(&state);
    let known = state
        .sessions
        .latest()
        .map(|s| s.view.variables.clone())
        .unwrap_or_default();
    // Reading a big file can take a moment: not on the thread that draws the window.
    blocking(move || tools::test_rule(&rule, folder.as_deref(), &others, &known)).await
}

/// The project folder of the open capture taken last, else the one of the last capture's program.
fn last_folder(state: &AppState) -> Option<String> {
    state
        .sessions
        .latest()
        .and_then(|s| s.view.project.as_ref().map(|p| p.folder.clone()))
        .or_else(|| {
            state
                .last_program()
                .and_then(|p| cargoframe_context::climb::resolve_project_folder(&p))
                .map(|r| r.folder)
        })
}

fn saved_rules(state: &AppState) -> Vec<(String, Rule)> {
    state
        .store
        .load_all::<Rule>(cargoframe_config::Kind::Rules)
        .map(|l| l.items)
        .unwrap_or_default()
}

/// What every saved value gives in the last capture's folder, and the capture's other values.
#[tauri::command]
pub async fn preview_values(state: State<'_, AppState>) -> Result<ValuesPreview, String> {
    let folder = last_folder(&state);
    let rules = saved_rules(&state);
    let known = state
        .sessions
        .latest()
        .map(|s| s.view.variables.clone())
        .unwrap_or_default();
    blocking(move || tools::preview_values(&rules, folder.as_deref(), &known)).await
}

/// The files of the last capture to pick a value in.
#[tauri::command]
pub async fn list_sample_files(state: State<'_, AppState>) -> Result<SampleFiles, String> {
    let folder = last_folder(&state);
    let rules = saved_rules(&state);
    // the files the open capture's Files blocks offer (found in its folder)
    let offered: Vec<String> = state
        .sessions
        .latest()
        .map(|s| {
            s.view
                .files
                .values()
                .flat_map(|f| f.entries.iter().map(|e| e.path.clone()))
                .collect()
        })
        .unwrap_or_default();
    blocking(move || tools::sample_files(folder.as_deref(), &offered, &rules)).await
}

/// The text of one of those files: only a file inside the last capture's folder.
#[tauri::command]
pub async fn read_sample_file(
    state: State<'_, AppState>,
    path: String,
) -> Result<SampleText, String> {
    let folder = last_folder(&state).ok_or(t("There is no capture to read files from yet"))?;
    blocking(move || tools::read_sample(&folder, &path)).await?
}

/// What a Files block would find. Without a program, the one of the last capture is used.
#[tauri::command]
pub async fn preview_files(
    state: State<'_, AppState>,
    block: FilesBlock,
    program: Option<String>,
) -> Result<FilesPreview, String> {
    let program = program
        .filter(|p| !p.trim().is_empty())
        .or_else(|| state.last_program());
    // Folder listings can take a moment on a big tree.
    blocking(move || tools::preview_files(&block, program.as_deref())).await
}

// ----- safe settings -----

#[tauri::command]
pub fn get_safe(state: State<'_, AppState>) -> Result<Safe, String> {
    state
        .store
        .load_or_default::<Safe>()
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn set_safe(state: State<'_, AppState>, mut safe: Safe) -> Result<(), String> {
    if !(5..=300).contains(&safe.timeout_secs) {
        return Err(t("The timeout must be between 5 and 300 seconds").into());
    }
    if safe.max_retries > 10 {
        return Err(t("At most 10 retries").into());
    }
    safe.folder = safe
        .folder
        .map(|f| f.trim().to_string())
        .filter(|f| !f.is_empty());
    state.store.save(&safe).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn test_safe_folder(path: String) -> Result<(), String> {
    tools::test_folder(&path)
}

// ----- video settings -----

#[tauri::command]
pub fn get_video(state: State<'_, AppState>) -> Result<Video, String> {
    state
        .store
        .load_or_default::<Video>()
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn set_video(state: State<'_, AppState>, video: Video) -> Result<(), String> {
    let video = video::normalized(video);
    video::validate(&video)?;
    state.store.save(&video).map_err(|e| e.to_string())
}

/// "Test ffmpeg": where it is, what it can do and what Auto would pick. Uses the settings as
/// they are in the form, saved or not.
#[tauri::command]
pub async fn detect_video_tools(video: Video) -> Result<video::ToolsView, String> {
    let video = video::normalized(video);
    blocking(move || video::tools_view(&video, video::Os::current(), &video::Session::current()))
        .await
}

/// Does a Claude connection open the Claude desktop app? Then Setup checks that it is installed.
fn wants_claude_app(state: &AppState, os: video::Os) -> bool {
    state
        .store
        .load_all::<cargoframe_connectors::Connection>(cargoframe_config::Kind::Connections)
        .map(|loaded| {
            loaded.items.iter().any(|(_, c)| {
                c.enabled
                    && matches!(&c.settings,
                        cargoframe_connectors::Settings::Claude(cl)
                            if cl.opens_desktop_app(os == video::Os::Windows))
            })
        })
        .unwrap_or(false)
}

/// What the System page shows: the apps CargoFrame leans on, and what the one button does.
/// What the System page shows of the apps CargoFrame leans on (also *Check this PC*).
pub fn setup_report(app: &AppHandle) -> crate::setup::Report {
    current_setup(app)
}

fn current_setup(app: &AppHandle) -> crate::setup::Report {
    let state = app.state::<AppState>();
    let installer = app.state::<crate::setup::Installer>();
    let video = state
        .store
        .load_or_default::<Video>()
        .map(video::normalized)
        .unwrap_or_default();
    let os = video::Os::current();
    let probes = crate::setup::probe(os, &video, wants_claude_app(&state, os));
    let found_all = probes.ffmpeg.is_ok() && probes.claude_app != Some(false);
    if found_all {
        installer.clear_failure();
    }
    crate::setup::report(
        os,
        &probes,
        installer.running(),
        installer.failure().as_deref(),
    )
}

/// Look at this computer for the apps CargoFrame leans on.
#[tauri::command]
pub async fn get_setup(app: AppHandle) -> Result<crate::setup::Report, String> {
    blocking(move || current_setup(&app)).await
}

/// The one button: install what is missing (ffmpeg, with winget, on Windows). It runs in the
/// background; the page asks `get_setup` how it is going.
#[tauri::command]
pub async fn install_missing(app: AppHandle) -> Result<crate::setup::Report, String> {
    blocking(move || {
        if video::Os::current() != video::Os::Windows {
            return Err(t("CargoFrame installs apps itself on Windows only. Run the command shown instead.").to_string());
        }
        let report = current_setup(&app);
        if !matches!(report.install, crate::setup::Install::Run { .. }) {
            return Ok(report);
        }
        let state = app.state::<AppState>();
        let video = state
            .store
            .load_or_default::<Video>()
            .map(video::normalized)
            .unwrap_or_default();
        let ffmpeg_missing = report
            .items
            .iter()
            .any(|i| i.id == "ffmpeg" && i.status == crate::setup::Status::Missing);
        let claude_missing = report
            .items
            .iter()
            .any(|i| i.id == "claude_app" && i.status == crate::setup::Status::Missing);
        let installer = app.state::<crate::setup::Installer>();
        installer.start(move || {
            // Each app is installed on its own, so one that fails does not stop the other. Whether
            // it worked is decided by looking for it afterwards, not by winget's exit code.
            let mut problems: Vec<String> = Vec::new();
            if ffmpeg_missing {
                let ran = crate::setup::install_with_winget(crate::setup::FFMPEG_PACKAGE);
                if let Err(why) = video::find(&video, video::program_beside_app().as_deref()) {
                    problems.push(match ran {
                        Err(said) => said,
                        Ok(()) => tf(
                            "winget finished, but ffmpeg was not found afterwards. {why} Sign out and in again, or choose its folder under Recording.",
                            &[("why", &why)],
                        ),
                    });
                }
            }
            if claude_missing {
                let ran = crate::setup::install_with_winget(crate::setup::CLAUDE_PACKAGE);
                if crate::setup::claude_app_installed() != Some(true) {
                    problems.push(match ran {
                        Err(said) => said,
                        Ok(()) => t("winget finished, but the Claude app was not found afterwards. Open it once from the Start menu, then check again.").to_string(),
                    });
                }
            }
            if problems.is_empty() { Ok(()) } else { Err(problems.join(" ")) }
        })?;
        Ok(current_setup(&app))
    })
    .await?
}

/// Open the Windows sound settings (the Playback tab).
#[tauri::command]
pub fn open_sound_settings() -> Result<(), String> {
    crate::setup::open_sound_settings()
}

/// The sound devices of this computer, for the sound choices of a layout's video block. It asks
/// the ffmpeg of the saved video settings.
#[tauri::command]
pub async fn list_audio_devices(app: AppHandle) -> Result<crate::audio::Devices, String> {
    blocking(move || {
        let state = app.state::<AppState>();
        let video = state
            .store
            .load_or_default::<Video>()
            .map(video::normalized)
            .unwrap_or_default();
        let os = video::Os::current();
        match video::find(&video, video::program_beside_app().as_deref()) {
            Ok(found) => crate::audio::list(&found.ffmpeg, os),
            Err(problem) => crate::audio::Devices {
                os: os.name().into(),
                note: Some(problem),
                ..Default::default()
            },
        }
    })
    .await
}

/// Record the screen for a few seconds with the settings as they are in the form.
#[tauri::command]
pub async fn try_video_recording(app: AppHandle, video: Video) -> Result<video::Trial, String> {
    let video = video::normalized(video);
    blocking(move || {
        let state = app.state::<AppState>();
        let work = state.store.dirs().data().join("video-test");
        state.recording.trial(
            &video,
            video::Os::current(),
            &video::Session::current(),
            &work,
            video::TRIAL_SECONDS,
        )
    })
    .await
}

/// The last test clip's bytes, to play in the Recording page (sent raw, not as JSON numbers).
#[tauri::command]
pub fn get_video_test_clip(state: State<'_, AppState>) -> Result<Response, String> {
    video::read_clip(&video_test_file(&state), video::PREVIEW_LIMIT).map(Response::new)
}

fn video_test_file(state: &AppState) -> std::path::PathBuf {
    state
        .store
        .dirs()
        .data()
        .join("video-test")
        .join(video::TRIAL_CLIP)
}

#[tauri::command]
pub fn open_video_test(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    let clip = video_test_file(&state);
    if !clip.is_file() {
        return Err(t("There is no test clip yet: run a test recording first").into());
    }
    app.opener()
        .open_path(clip.display().to_string(), None::<&str>)
        .map_err(|e| e.to_string())
}

/// The system folder picker. `None` when the person cancels.
#[tauri::command]
pub async fn pick_folder(app: AppHandle, title: Option<String>) -> Option<String> {
    let mut dialog = app.dialog().file();
    if let Some(t) = title {
        dialog = dialog.set_title(t);
    }
    dialog
        .blocking_pick_folder()
        .and_then(|p| p.into_path().ok())
        .map(|p| p.display().to_string())
}

// ----- connections (Settings) -----

/// Run something that may wait on the credential store or the network off the UI thread.
async fn blocking<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| tf("The task stopped unexpectedly: {e}", &[("e", &e)]))
}

/// Every connection with its state, what it can fill, and whether its secrets are stored.
#[tauri::command]
pub async fn list_connections(app: AppHandle) -> Result<ConnectionsView, String> {
    blocking(move || {
        let state = app.state::<AppState>();
        state.connections.view(&state.store)
    })
    .await
}

/// Store (or, with an empty value, remove) a password or key the person typed. The value is
/// never read back to the window.
#[tauri::command]
pub async fn set_connection_secret(
    app: AppHandle,
    id: String,
    name: String,
    value: String,
) -> Result<(), String> {
    blocking(move || {
        let state = app.state::<AppState>();
        state
            .connections
            .set_secret(&state.store, &id, &name, &value)
    })
    .await?
}

/// Sign in. Opens the browser for services that use it and waits until the person is done.
#[tauri::command]
pub async fn connect_connection(app: AppHandle, id: String) -> Result<String, String> {
    blocking(move || {
        let state = app.state::<AppState>();
        state.connections.connect(
            &state.store,
            &id,
            &TauriBrowser(app.clone()),
            &cargoframe_deliver::System,
        )
    })
    .await?
}

#[tauri::command]
pub fn cancel_sign_in(state: State<'_, AppState>) {
    state.connections.cancel_sign_in();
}

#[tauri::command]
pub async fn disconnect_connection(app: AppHandle, id: String) -> Result<(), String> {
    blocking(move || {
        let state = app.state::<AppState>();
        state.connections.disconnect(&state.store, &id)
    })
    .await?
}

/// Ask the service who we are.
#[tauri::command]
pub async fn test_connection(app: AppHandle, id: String) -> Result<String, String> {
    blocking(move || {
        let state = app.state::<AppState>();
        state.connections.test(&state.store, &id)
    })
    .await?
}

#[tauri::command]
pub fn describe_connection(state: State<'_, AppState>, id: String) -> Result<Describe, String> {
    state.connections.describe(&state.store, &id)
}

#[derive(Serialize)]
pub struct OptionsError {
    message: String,
    /// The sign-in is no longer accepted.
    reconnect: bool,
}

/// A list from a service, for the Settings pages (the info type editor).
#[tauri::command]
pub async fn preview_options(
    app: AppHandle,
    id: String,
    list: String,
) -> Result<Vec<OptionItem>, OptionsError> {
    fetch(app, id, list).await
}

async fn fetch(app: AppHandle, id: String, list: String) -> Result<Vec<OptionItem>, OptionsError> {
    let result = blocking(move || {
        let state = app.state::<AppState>();
        state.connections.options(&state.store, &id, &list)
    })
    .await
    .map_err(|message| OptionsError {
        message,
        reconnect: false,
    })?;
    result.map_err(|e| OptionsError {
        reconnect: e.kind.needs_reconnect(),
        message: e.message,
    })
}

// ----- Claude chats (Settings) -----

#[tauri::command]
pub fn list_chats(state: State<'_, AppState>) -> Result<Vec<ChatView>, String> {
    chats::list(&state.store)
}

#[tauri::command]
pub fn pin_chat(state: State<'_, AppState>, link: String, title: String) -> Result<(), String> {
    chats::pin_link(&state.store, &link, &title, unix_now())
}

#[tauri::command]
pub fn set_chat_pinned(state: State<'_, AppState>, id: String, pinned: bool) -> Result<(), String> {
    chats::set_pinned(&state.store, &id, pinned)
}

#[tauri::command]
pub fn remove_chat(state: State<'_, AppState>, id: String) -> Result<(), String> {
    chats::remove(&state.store, &id)
}

// ----- sharing (the CargoFrame window) -----

/// A dropdown list for a block of the open capture. Only the lists the layout itself asks for
/// can be fetched from here. `parent` asks for the second step of a dropdown that goes deeper:
/// what is inside the first choice (the threads of a channel).
#[tauri::command]
pub async fn fetch_options(
    app: AppHandle,
    session_id: u64,
    block_id: String,
    parent: Option<String>,
    query: Option<String>,
    given: Option<String>,
) -> Result<Vec<OptionItem>, OptionsError> {
    let asked = {
        let state = app.state::<AppState>();
        state.sessions.by_id(session_id).and_then(|s| {
            crate::share::options_asked(
                s.view.layout.as_ref()?,
                &block_id,
                parent.as_deref(),
                query.as_deref(),
                given.as_deref(),
            )
        })
    };
    let Some((connection_id, options_id)) = asked else {
        return Err(OptionsError {
            message: t("That dropdown has no list to load").into(),
            reconnect: false,
        });
    };
    let needs = options_id.starts_with("required:");
    let found = fetch(app.clone(), connection_id.clone(), options_id).await?;
    if !needs {
        return Ok(found);
    }
    // what the service needs, less the fields a field fill sets on every share of this layout
    let state = app.state::<AppState>();
    let layout_id = state
        .sessions
        .by_id(session_id)
        .and_then(|s| s.view.layout.as_ref().map(|l| l.id.clone()))
        .unwrap_or_default();
    let filled: Vec<String> = state
        .store
        .load_all::<cargoframe_config::InfoType>(cargoframe_config::Kind::InfoTypes)
        .map(|l| {
            l.items
                .into_iter()
                .map(|(_, t)| t)
                .filter(|t| {
                    t.connection_id == connection_id && t.fills() && t.applies_in(&layout_id)
                })
                .map(|t| t.field)
                .collect()
        })
        .unwrap_or_default();
    Ok(found
        .into_iter()
        .filter(|o| !filled.contains(&o.value))
        .collect())
}

/// Add files to a Files block by hand: the person picks them, each is copied into the capture's
/// folder at once and listed ticked. Nothing is read from where they were picked again.
#[tauri::command]
pub async fn add_files(
    app: AppHandle,
    session_id: u64,
    block_id: String,
) -> Result<Vec<cargoframe_window::files::FileEntry>, String> {
    let picked = {
        let app = app.clone();
        blocking(move || {
            app.dialog()
                .file()
                .set_title(t("Add files to send"))
                .blocking_pick_files()
                .unwrap_or_default()
                .into_iter()
                .filter_map(|p| p.into_path().ok())
                .collect::<Vec<_>>()
        })
        .await?
    };
    if picked.is_empty() {
        return Ok(Vec::new());
    }
    blocking(move || {
        let state = app.state::<AppState>();
        let session = state
            .sessions
            .by_id(session_id)
            .ok_or(t("This capture is no longer open"))?;
        let mut added = Vec::new();
        let mut problems = Vec::new();
        for path in picked {
            match session.add_file(&state.workspace, &block_id, &path) {
                Ok(e) => added.push(e),
                Err(e) => problems.push(e),
            }
        }
        if added.is_empty() && !problems.is_empty() {
            return Err(problems.join("; "));
        }
        Ok(added)
    })
    .await?
}

/// The text of a file this capture offers, for a log viewer: its end when it is large.
#[tauri::command]
pub async fn read_offered_file(
    app: AppHandle,
    session_id: u64,
    path: String,
) -> Result<crate::session::LogText, String> {
    blocking(move || {
        let state = app.state::<AppState>();
        let session = state
            .sessions
            .by_id(session_id)
            .ok_or(t("This capture is no longer open"))?;
        session.read_offered(&path)
    })
    .await?
}

/// The mark the window drew over a recording (a PNG the size of the recording, see-through
/// except for the drawing), sent just before a share. An empty body clears it. Named by
/// `x-session-id` like the edited picture.
#[tauri::command]
pub fn set_clip_mark(state: State<'_, AppState>, request: Request<'_>) -> Result<(), String> {
    let InvokeBody::Raw(bytes) = request.body() else {
        return Err(t("Expected a picture").into());
    };
    let id: u64 = request
        .headers()
        .get("x-session-id")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse().ok())
        .ok_or(t("The capture is not named"))?;
    let session = state
        .sessions
        .by_id(id)
        .ok_or(t("This capture is no longer open"))?;
    if session.clip.is_none() {
        return Err(t("This capture has no recording").into());
    }
    if bytes.is_empty() {
        session.set_clip_mark(None);
        return Ok(());
    }
    check_png(bytes)?;
    session.set_clip_mark(Some(bytes.clone()));
    Ok(())
}

/// The most bytes of pictures one text over a recording may send (a few hundred small ones).
const MAX_LAYER_BYTES: usize = 64 * 1024 * 1024;
/// The texts the window may lay over a recording.
pub const CLIP_LAYERS: [&str; 2] = ["keys", "clock"];

/// A text the window drew over a recording (`x-layer`: `keys` or `clock`), sent just before a
/// share. The body is pieces, each after its length (four bytes, big-endian): first the times of
/// the lines as JSON (`[[from_ms, to_ms], …]` on the clip's timeline, in order), then a
/// see-through blank picture, then one picture for each line. An empty body forgets it. Named by
/// `x-session-id` like the mark.
#[tauri::command]
pub fn set_clip_layer(state: State<'_, AppState>, request: Request<'_>) -> Result<(), String> {
    let InvokeBody::Raw(bytes) = request.body() else {
        return Err(t("Expected pictures").into());
    };
    let header = |name: &str| {
        request
            .headers()
            .get(name)
            .and_then(|v| v.to_str().ok())
            .map(str::to_string)
    };
    let id: u64 = header("x-session-id")
        .and_then(|v| v.parse().ok())
        .ok_or(t("The capture is not named"))?;
    let name = header("x-layer")
        .filter(|n| CLIP_LAYERS.contains(&n.as_str()))
        .ok_or(t("Not a text that goes over a recording"))?;
    let session = state
        .sessions
        .by_id(id)
        .ok_or(t("This capture is no longer open"))?;
    let duration = session
        .view
        .video
        .as_ref()
        .map(|v| v.duration_ms)
        .ok_or(t("This capture has no recording"))?;
    if bytes.is_empty() {
        session.set_clip_layer(&name, None);
        return Ok(());
    }
    if bytes.len() > MAX_LAYER_BYTES {
        return Err(t("The pictures of the text are too large").into());
    }
    let layer = read_layer(bytes, duration)?;
    session.set_clip_layer(&name, Some(layer));
    Ok(())
}

/// The pieces of a text over a recording (see `set_clip_layer`), checked: times in order inside
/// the clip, one PNG for each, and no more lines than a clip carries.
pub fn read_layer(bytes: &[u8], duration_ms: u64) -> Result<crate::session::ClipLayer, String> {
    let mut pieces = split_frames(bytes)?.into_iter();
    let times: Vec<(u64, u64)> = pieces
        .next()
        .and_then(|j| serde_json::from_slice(&j).ok())
        .ok_or(t("The times of the text are missing"))?;
    let blank = pieces
        .next()
        .ok_or(t("The pictures of the text are missing"))?;
    let pictures: Vec<Vec<u8>> = pieces.collect();
    if pictures.len() != times.len() {
        return Err(t("The pictures of the text do not match its times").into());
    }
    if times.len() > cargoframe_keys::MAX_CAPTIONS {
        return Err(t("The text has too many lines").into());
    }
    let ordered = times
        .iter()
        .all(|(a, b)| a < b && *b <= duration_ms + 1_000)
        && times.windows(2).all(|w| w[0].1 <= w[1].0);
    if !ordered {
        return Err(t("The times of the text are out of order").into());
    }
    check_png(&blank)?;
    for p in &pictures {
        check_png(p)?;
    }
    Ok(crate::session::ClipLayer {
        blank,
        lines: times.into_iter().zip(pictures).collect(),
    })
}

/// Pieces each written after their length (four bytes, big-endian).
pub fn split_frames(mut bytes: &[u8]) -> Result<Vec<Vec<u8>>, String> {
    let mut out = Vec::new();
    while !bytes.is_empty() {
        let (len, rest) = bytes
            .split_first_chunk::<4>()
            .ok_or(t("The pictures of the keys are cut short"))?;
        let len = u32::from_be_bytes(*len) as usize;
        if rest.len() < len {
            return Err(t("The pictures of the keys are cut short").into());
        }
        out.push(rest[..len].to_vec());
        bytes = &rest[len..];
    }
    Ok(out)
}

/// The picture as edited (crop, drawings), sent just before a share. An empty body clears it.
/// The capture is named in the `x-session-id` header so a late call cannot reach a newer one.
#[tauri::command]
pub fn set_edited_image(state: State<'_, AppState>, request: Request<'_>) -> Result<(), String> {
    let InvokeBody::Raw(bytes) = request.body() else {
        return Err(t("Expected a picture").into());
    };
    let id: u64 = request
        .headers()
        .get("x-session-id")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse().ok())
        .ok_or(t("The capture is not named"))?;
    let session = state
        .sessions
        .by_id(id)
        .ok_or(t("This capture is no longer open"))?;
    if bytes.is_empty() {
        session.set_edited(None);
        return Ok(());
    }
    check_png(bytes)?;
    session.set_edited(Some(bytes.clone()));
    Ok(())
}

/// The most a selection sent to be read can be (a PNG of part of the screenshot).
const MAX_READ_PNG: usize = 40 * 1024 * 1024;

/// Read the text in part of the screenshot (a PNG in the body), on this computer. `x-attempt`
/// says which try it is: each reads the picture a little differently.
#[tauri::command]
pub async fn read_text(request: Request<'_>) -> Result<cargoframe_ocr::Reading, String> {
    let InvokeBody::Raw(bytes) = request.body() else {
        return Err(t("Expected a picture").into());
    };
    if bytes.len() > MAX_READ_PNG {
        return Err(t("The part to read is too large").into());
    }
    let attempt: u32 = request
        .headers()
        .get("x-attempt")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    let bytes = bytes.clone();
    tauri::async_runtime::spawn_blocking(move || cargoframe_ocr::read(&bytes, attempt))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
}

/// Ask where to keep a copy when a share could not be delivered.
fn pick_fallback_folder(app: &AppHandle, attempt: u32) -> Option<PickedFolder> {
    let title = if attempt <= 1 {
        t("CargoFrame could not send. Choose a folder to keep a copy in")
    } else {
        t("That folder did not work. Choose another folder for the copy")
    };
    let dir = app
        .dialog()
        .file()
        .set_title(title)
        .blocking_pick_folder()?
        .into_path()
        .ok()?
        .display()
        .to_string();
    let remember = app
        .dialog()
        .message(t("Use this folder for future copies too?"))
        .title("CargoFrame")
        .kind(MessageDialogKind::Info)
        .buttons(MessageDialogButtons::YesNo)
        .blocking_show();
    Some(PickedFolder { dir, remember })
}

/// A window says it has painted its first usable content.
#[tauri::command]
pub fn report_painted(state: State<'_, AppState>, flow: String) {
    let metric = match flow.as_str() {
        "capture" => "paint",
        "settings" => "settings_paint",
        _ => return,
    };
    if let Some(ms) = state.timings.finish(&flow, metric) {
        tracing::info!(ms, metric = %metric, "timing: usable");
    }
}

/// The last timings, for Settings, System.
#[tauri::command]
pub fn get_timings(state: State<'_, AppState>) -> Vec<crate::timing::TimingView> {
    state.timings.snapshot()
}

/// The memory setting in force and what it is doing to each window, for Settings, System,
/// Performance (the Refresh button).
#[tauri::command]
pub fn get_memory_status(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<crate::warm::MemoryStatus, String> {
    let mode = state
        .store
        .load_or_default::<General>()
        .map_err(|e| e.to_string())?
        .memory_mode;
    // Settings, the first CargoFrame window, and any further CargoFrame window that exists
    let mut labels = vec![
        (windowing::SETTINGS.to_string(), "Settings".to_string()),
        (
            windowing::CAPTURE.to_string(),
            t("Capture window").to_string(),
        ),
    ];
    for n in 2..=session::MAX_WINDOWS {
        let label = session::window_label(n);
        if app.get_webview_window(&label).is_some() {
            labels.push((label, tf("Capture window {n}", &[("n", &n)])));
        }
    }
    let windows = labels
        .into_iter()
        .map(|(label, name)| {
            let win = app.get_webview_window(&label);
            let visible = win
                .as_ref()
                .and_then(|w| w.is_visible().ok())
                .unwrap_or(false);
            crate::warm::WindowStatus {
                state: crate::warm::window_state(win.is_some(), visible),
                label,
                name,
            }
        })
        .collect();
    Ok(crate::warm::MemoryStatus { mode, windows })
}

/// Press a sharing button.
#[tauri::command]
pub async fn share(app: AppHandle, request: share::Request) -> Result<ShareResult, String> {
    {
        let state = app.state::<AppState>();
        if !state.try_begin_share(request.session_id) {
            return Ok(ShareResult::Blocked {
                reasons: vec![t("A share is already being sent").into()],
            });
        }
    }
    let worker = app.clone();
    let started = std::time::Instant::now();
    let session_id = request.session_id;
    let result = blocking(move || {
        let app = worker;
        let state = app.state::<AppState>();
        let Some(session) = state.sessions.by_id(session_id) else {
            return ShareResult::Blocked {
                reasons: vec![cargoframe_i18n::t("This capture is no longer open").into()],
            };
        };
        let cancelled = || state.share_cancelled(session_id);
        let browser = TauriBrowser(app.clone());
        let svc = share::Services {
            store: &state.store,
            connections: &state.connections,
            browser: &browser,
            deliver: &cargoframe_deliver::System,
            workspace: &state.workspace,
            cancelled: &cancelled,
            now: session::now(),
        };
        let mut picker = |attempt: u32| pick_fallback_folder(&app, attempt);
        let mut sleep = share::interruptible_sleep(&cancelled);
        share::run(&svc, &mut picker, &mut sleep, &session, &request)
    })
    .await;
    let state = app.state::<AppState>();
    let cancelled_while_sending = state.share_cancelled(session_id);
    state.end_share(session_id);
    let result = result?;
    if matches!(
        result,
        ShareResult::Sent { .. } | ShareResult::SavedLocally { .. } | ShareResult::Failed { .. }
    ) {
        state
            .timings
            .record("share", started.elapsed().as_millis() as u64);
    }
    // The window was closed while sending: nobody is watching, so say how it ended.
    if cancelled_while_sending {
        match &result {
            ShareResult::Sent { summary, .. } => {
                crate::notify::info(&app, cargoframe_i18n::t("Shared"), summary)
            }
            ShareResult::SavedLocally { path, .. } => {
                crate::notify::info(
                    &app,
                    t("Saved locally"),
                    &tf("A zip is in {path}", &[("path", &path)]),
                );
            }
            ShareResult::Failed { label, saved, .. } => {
                let kept = saved
                    .as_ref()
                    .map(|s| tf(" A copy is in {path}", &[("path", &s.path)]))
                    .unwrap_or_default();
                crate::notify::problem(
                    &app,
                    t("CargoFrame could not share"),
                    &format!("{label}.{kept}"),
                );
            }
            ShareResult::Blocked { .. } => {}
        }
    }
    Ok(result)
}

/// Open a link from a result (the created issue, the post) in the browser.
#[tauri::command]
pub fn open_link(app: AppHandle, url: String) -> Result<(), String> {
    if !openable(&url) {
        return Err(t("Only web links can be opened").into());
    }
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod template_tests {
    use super::*;
    use cargoframe_connectors::{build, Connection};
    use cargoframe_layout::{BlockKind, DropdownSource};
    use serde_json::json;

    /// A connection of each kind with nothing filled in, as the connectors describe themselves.
    fn describe_kind(kind: ConnectionKind) -> Describe {
        let connection: Connection = serde_json::from_value(match kind {
            ConnectionKind::Jira => json!({"name": "j", "kind": "jira"}),
            ConnectionKind::Google => json!({"name": "g", "kind": "google"}),
            ConnectionKind::Reddit => json!({"name": "r", "kind": "reddit"}),
            ConnectionKind::Claude => json!({"name": "c", "kind": "claude"}),
            ConnectionKind::Slack => json!({"name": "s", "kind": "slack"}),
            ConnectionKind::Discord => json!({"name": "d", "kind": "discord"}),
            ConnectionKind::Teams => json!({"name": "t", "kind": "teams"}),
            ConnectionKind::CustomApi => json!({"name": "x", "kind": "custom"}),
            ConnectionKind::X => json!({"name": "x", "kind": "x"}),
            ConnectionKind::Bluesky => json!({"name": "b", "kind": "bluesky"}),
            ConnectionKind::Instagram => json!({"name": "i", "kind": "instagram"}),
            ConnectionKind::Github => json!({"name": "h", "kind": "github"}),
        })
        .unwrap();
        build(&connection).expect("enabled").describe()
    }

    /// The templates only fill fields and ask for lists that the connector really has.
    #[test]
    fn every_template_uses_fields_and_lists_its_connector_has() {
        for t in templates::TEMPLATES.iter().filter(|t| t.service.is_some()) {
            let described = describe_kind(t.service.unwrap());
            let layout = templates::build(t.key, Some("c")).unwrap();
            for block in &layout.blocks {
                match &block.kind {
                    BlockKind::SharingButton(b) => {
                        for m in &b.mappings {
                            assert!(
                                described.fields.iter().any(|f| f.key == m.field),
                                "{}: the connector has no field \"{}\"",
                                t.key,
                                m.field
                            );
                        }
                    }
                    BlockKind::Dropdown(d) => {
                        if let DropdownSource::WebApi { options_id, .. } = &d.source {
                            let list = options_id.split(':').next().unwrap_or_default();
                            assert!(
                                described.lists.iter().any(|l| l.id == list),
                                "{}: the connector has no list \"{list}\"",
                                t.key
                            );
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    #[test]
    fn the_local_template_fills_no_service_field() {
        let layout = templates::build("local-capture", None).unwrap();
        let BlockKind::SharingButton(b) = &layout.block("send").unwrap().kind else {
            panic!("no button");
        };
        assert!(b.connection_id.is_none());
    }
}

// ----- updates (Settings, System) -----

fn updates_dir(state: &AppState) -> std::path::PathBuf {
    state.store.dirs().data().join("updates")
}

/// What the Updates section shows: the version, the last check, and any download in progress.
#[tauri::command]
pub async fn get_update_view(app: AppHandle) -> Result<crate::updates::UpdateView, String> {
    blocking(move || app.state::<AppState>().updates.view()).await
}

/// Ask GitHub for the newest release.
#[tauri::command]
pub async fn check_update(app: AppHandle) -> Result<crate::updates::UpdateView, String> {
    blocking(move || {
        let view = app.state::<AppState>().updates.check();
        let _ = app.emit("update-changed", ());
        view
    })
    .await
}

/// Download the release the last check found, check its fingerprint, and hand it to the
/// installer, which restarts CargoFrame. Returns at once; progress arrives as `update-changed`.
#[tauri::command]
pub async fn install_update(app: AppHandle) -> Result<(), String> {
    let state = app.state::<AppState>();
    let dir = updates_dir(&state);
    let handle = app.clone();
    state.updates.begin_install(dir, move || {
        let _ = handle.emit("update-changed", ());
    })
}

// ----- ffmpeg, downloaded by CargoFrame (Settings, System) -----

/// Where getting ffmpeg is: nothing asked yet, a build offered, a download going, done.
#[tauri::command]
pub async fn ffmpeg_status(app: AppHandle) -> Result<crate::ffmpeg_get::Phase, String> {
    Ok(app.state::<AppState>().ffmpeg.phase())
}

/// Ask for the newest ffmpeg build and compare it with the one in use.
#[tauri::command]
pub async fn ffmpeg_check(app: AppHandle) -> Result<crate::ffmpeg_get::Phase, String> {
    blocking(move || {
        let state = app.state::<AppState>();
        let video = state
            .store
            .load_or_default::<cargoframe_config::Video>()
            .unwrap_or_default();
        let have = crate::video::find(&video, crate::video::program_beside_app().as_deref())
            .ok()
            .map(|f| f.version);
        let phase = state.ffmpeg.check(have.as_deref());
        let _ = app.emit("ffmpeg-changed", ());
        phase
    })
    .await
}

/// Download what the check offered; progress arrives as `ffmpeg-changed`, and Setup is read
/// again when it is done.
#[tauri::command]
pub async fn ffmpeg_download(app: AppHandle) -> Result<(), String> {
    let state = app.state::<AppState>();
    let handle = app.clone();
    state.ffmpeg.begin(move || {
        let _ = handle.emit("ffmpeg-changed", ());
    })
}

/// Keep (or, empty, remove) the read-only GitHub token. It is never read back to the window.
#[tauri::command]
pub async fn set_update_token(app: AppHandle, value: String) -> Result<(), String> {
    blocking(move || app.state::<AppState>().updates.set_token(&value)).await?
}

#[cfg(test)]
mod split_tests {
    use super::{read_layer, split_frames};

    fn body(pieces: &[Vec<u8>]) -> Vec<u8> {
        let mut b = Vec::new();
        for p in pieces {
            b.extend((p.len() as u32).to_be_bytes());
            b.extend(p);
        }
        b
    }

    fn png() -> Vec<u8> {
        cargoframe_capture::Frame::new(4, 2, vec![0; 4 * 2 * 4])
            .unwrap()
            .to_png()
            .unwrap()
    }

    #[test]
    fn a_text_over_a_recording_is_read_with_its_times_and_checked() {
        let times = |t: &str| t.as_bytes().to_vec();
        let ok = body(&[times("[[0,1000],[1000,1800]]"), png(), png(), png()]);
        let layer = read_layer(&ok, 2_000).unwrap();
        assert_eq!(
            layer.lines.iter().map(|l| l.0).collect::<Vec<_>>(),
            [(0, 1000), (1000, 1800)]
        );
        // one picture short, times out of order or past the clip, no times, not a picture
        for (bad, why) in [
            (
                body(&[times("[[0,1000],[1000,1800]]"), png(), png()]),
                "do not match",
            ),
            (
                body(&[times("[[1000,1800],[0,1000]]"), png(), png(), png()]),
                "out of order",
            ),
            (body(&[times("[[0,9000]]"), png(), png()]), "out of order"),
            (body(&[b"nope".to_vec(), png()]), "missing"),
            (body(&[times("[[0,10]]"), png(), b"not a png".to_vec()]), ""),
        ] {
            let e = read_layer(&bad, 2_000).unwrap_err();
            assert!(e.contains(why), "{e}");
        }
    }

    #[test]
    fn pictures_are_read_one_after_the_other_and_a_short_body_is_refused() {
        let mut body = Vec::new();
        for p in [&b"one"[..], b"", b"three"] {
            body.extend((p.len() as u32).to_be_bytes());
            body.extend(p);
        }
        assert_eq!(
            split_frames(&body).unwrap(),
            vec![b"one".to_vec(), Vec::new(), b"three".to_vec()]
        );
        assert!(split_frames(&body[..body.len() - 1]).is_err());
        assert!(split_frames(&[0, 0]).is_err());
        assert!(split_frames(&[]).unwrap().is_empty());
    }
}

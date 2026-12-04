//! The CargoFrame window: its session, picture and clip, closing it, Settings from it; the shortcuts' state.

use super::*;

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

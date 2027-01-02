//! Typing by voice (0.9.5, #182): the models in Preferences, and the microphone for the
//! CargoFrame window.

use super::*;

/// The voice models, whether each is downloaded, and any download going.
#[tauri::command]
pub async fn voice_models(app: AppHandle) -> Result<Vec<crate::voice::VoiceModel>, String> {
    Ok(app.state::<AppState>().voice.models())
}

/// The microphones of this computer, the default one first (#188).
#[tauri::command]
pub async fn voice_microphones() -> Result<Vec<String>, String> {
    blocking(cargoframe_voice::microphones).await
}

/// Download a voice model (the person pressed Download); progress arrives as `voice-changed`.
#[tauri::command]
pub async fn voice_download(app: AppHandle, id: String) -> Result<(), String> {
    let handle = app.clone();
    app.state::<AppState>().voice.download(&id, move || {
        let _ = handle.emit("voice-changed", ());
    })
}

/// Remove a downloaded voice model.
#[tauri::command]
pub async fn voice_remove(app: AppHandle, id: String) -> Result<(), String> {
    blocking(move || {
        let state = app.state::<AppState>();
        let data = state.store.dirs().data().to_path_buf();
        let done = state.voice.remove(&id, &data);
        let _ = app.emit("voice-changed", ());
        done
    })
    .await?
}

/// The microphone button of every CargoFrame window, on or off (#201).
#[tauri::command]
pub async fn voice_toggle(app: AppHandle, on: bool) -> Result<crate::voice::VoiceOn, String> {
    crate::voice::set_on(&app, on);
    Ok(crate::voice::VoiceOn {
        on: app.state::<AppState>().voice.is_on(),
        problem: None,
    })
}

/// Whether the microphone button is on, for a window that opens.
#[tauri::command]
pub async fn voice_state(app: AppHandle) -> Result<crate::voice::VoiceOn, String> {
    Ok(crate::voice::VoiceOn {
        on: app.state::<AppState>().voice.is_on(),
        problem: None,
    })
}

/// This window is in use, on a field with these choices (empty: a text): what is said goes here.
#[tauri::command]
pub async fn voice_focus(
    app: AppHandle,
    window: tauri::WebviewWindow,
    hints: Vec<String>,
) -> Result<(), String> {
    app.state::<AppState>().voice.focus(window.label(), hints);
    Ok(())
}

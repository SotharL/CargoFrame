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

/// Hear the microphone until one thing has been said, and return its text. `hints` are words
/// that may be said (the choices of the field), to help spell them.
#[tauri::command]
pub async fn voice_listen(app: AppHandle, hints: Vec<String>) -> Result<String, String> {
    blocking(move || {
        let state = app.state::<AppState>();
        let general = state.store.load_or_default::<General>().unwrap_or_default();
        state.voice.listen(&general.voice, hints)
    })
    .await?
}

/// Stop listening; what was said so far is still written.
#[tauri::command]
pub async fn voice_stop(app: AppHandle) -> Result<(), String> {
    app.state::<AppState>().voice.stop();
    Ok(())
}

//! Connections and Claude chats (Settings).

use super::*;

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
    pub(super) message: String,
    /// The sign-in is no longer accepted.
    pub(super) reconnect: bool,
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

/// A list of connection `id`, off the UI thread: for Settings and for the CargoFrame window.
pub(super) async fn fetch(
    app: AppHandle,
    id: String,
    list: String,
) -> Result<Vec<OptionItem>, OptionsError> {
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

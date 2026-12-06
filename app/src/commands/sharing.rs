//! Sharing from the CargoFrame window: lists, files, edits of the picture and the clip, reading text, the share itself.

use super::*;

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
            ConnectionKind::Notion => json!({"name": "n", "kind": "notion"}),
            // a pack's templates are checked against the pack itself (pack/validate.rs)
            ConnectionKind::Pack => {
                unreachable!("no built-in template is for a downloaded connector")
            }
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

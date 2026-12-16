//! Triggers: global shortcuts that start a capture, plus the tray entries that do the same.
//! On Wayland the desktop holds the shortcuts (see `desktop_keys`).

use crate::state::AppState;
use crate::video::{self, Step};
use crate::{notify, session, tray, windowing};
use cargoframe_config::{shortcut, Kind, Trigger, Video};
use cargoframe_i18n::{t, tf};
use std::collections::BTreeMap;
use tauri::{AppHandle, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

/// Register the shortcut of every enabled trigger, replacing what was registered before.
/// Call at start-up and whenever triggers change.
pub fn reload(app: &AppHandle) {
    let Some(state) = app.try_state::<AppState>() else {
        return;
    };
    let wayland = crate::desktop_keys::wayland();
    let shortcuts = app.global_shortcut();
    let _ = shortcuts.unregister_all();

    let mut errors = BTreeMap::new();
    let loaded = match state.store.load_all::<Trigger>(Kind::Triggers) {
        Ok(l) => l,
        Err(e) => {
            tracing::error!("cannot read triggers: {e}");
            return;
        }
    };
    for e in &loaded.errors {
        tracing::warn!("skipping a damaged trigger file: {e}");
    }
    let mut claimed: BTreeMap<String, String> = BTreeMap::new();
    let mut for_desktop = Vec::new();
    // the shortcuts the system cannot hold, watched by CargoFrame (see `cargoframe_keys::combo`)
    let mut watched: Vec<cargoframe_keys::Combo> = Vec::new();
    for (id, trigger) in &loaded.items {
        if !trigger.enabled || trigger.shortcut.trim().is_empty() {
            continue;
        }
        let canonical = match shortcut::normalize(&trigger.shortcut) {
            Ok(c) => c,
            Err(e) => {
                errors.insert(id.clone(), e.to_string());
                continue;
            }
        };
        if let Some(other) = claimed.get(&canonical) {
            errors.insert(
                id.clone(),
                tf(
                    "{canonical} is already used by \"{other}\"",
                    &[("canonical", &canonical), ("other", &other)],
                ),
            );
            continue;
        }
        if wayland {
            // The plugin only hears keys pressed in X11 programs: the desktop takes them, and a
            // desktop's shortcut is modifiers and one key.
            if !shortcut::desktop_ready(&canonical) {
                errors.insert(id.clone(), t(cargoframe_keys::WAYLAND_SHORTCUTS).into());
                continue;
            }
            claimed.insert(canonical.clone(), id.clone());
            for_desktop.push(cargoframe_shortcuts::Binding {
                id: id.clone(),
                name: trigger.name.clone(),
                shortcut: canonical,
            });
            continue;
        }
        if !shortcut::held_by_system(&canonical) {
            match cargoframe_keys::Combo::new(id, &shortcut::key_codes(&canonical)) {
                Some(c) => {
                    tracing::info!(trigger = %id, shortcut = %canonical, "shortcut watched");
                    claimed.insert(canonical, id.clone());
                    watched.push(c);
                }
                None => {
                    errors.insert(
                        id.clone(),
                        tf(
                            "{canonical} is not supported here",
                            &[("canonical", &canonical)],
                        ),
                    );
                }
            }
            continue;
        }
        let parsed: Shortcut = match canonical.parse() {
            Ok(s) => s,
            Err(e) => {
                errors.insert(
                    id.clone(),
                    tf(
                        "{canonical} is not supported here: {e}",
                        &[("canonical", &canonical), ("e", &e)],
                    ),
                );
                continue;
            }
        };
        let trigger_id = id.clone();
        let registered = shortcuts.on_shortcut(parsed, move |app, _shortcut, event| {
            key(app, &trigger_id, event.state == ShortcutState::Pressed);
        });
        match registered {
            Ok(()) => {
                tracing::info!(trigger = %id, shortcut = %canonical, "shortcut registered");
                claimed.insert(canonical, id.clone());
            }
            Err(e) => {
                tracing::warn!(trigger = %id, "shortcut not registered: {e}");
                errors.insert(id.clone(), e.to_string());
            }
        }
    }
    // the watcher of the last load stops; a new one starts only when a shortcut needs it
    state.set_combos(None);
    if !watched.is_empty() {
        let handle = app.clone();
        match cargoframe_keys::Combos::start(watched, move |id, down| key(&handle, id, down)) {
            Ok(c) => state.set_combos(Some(c)),
            Err(e) => tracing::warn!("the shortcuts of several keys cannot be watched: {e}"),
        }
    }
    if wayland {
        crate::desktop_keys::apply(app, for_desktop, errors);
    } else {
        state.set_shortcut_status(cargoframe_shortcuts::Status {
            route: Some(cargoframe_shortcuts::Route::System),
            errors,
            ..Default::default()
        });
    }
    tray::refresh_menu(app);
}

/// Continuous recording is on in the settings: a shortcut is then acted on when it comes up, so
/// holding it can mean something else.
fn holds_count(app: &AppHandle) -> bool {
    app.try_state::<AppState>().is_some_and(|s| {
        s.store
            .load_or_default::<Video>()
            .map(|v| v.continuous)
            .unwrap_or(false)
    })
}

/// A shortcut's key went down (`down`) or came up.
fn key(app: &AppHandle, trigger_id: &str, down: bool) {
    let Some(state) = app.try_state::<AppState>() else {
        return;
    };
    if !holds_count(app) && !state.recording.is_continuous() {
        // as always: a press is acted on at once
        if down {
            tracing::debug!(trigger = %trigger_id, "shortcut pressed");
            run(app, trigger_id.to_string());
        }
        return;
    }
    if down {
        let now = std::time::Instant::now();
        if !state.holds.down(trigger_id, now) {
            return;
        }
        let app = app.clone();
        let id = trigger_id.to_string();
        let wait = crate::hold::Holds::after(now, Video::HOLD_MS) - now;
        let _ = std::thread::Builder::new()
            .name("shortcut-hold".into())
            .spawn(move || {
                std::thread::sleep(wait);
                let state = app.state::<AppState>();
                if state.holds.held(&id, now) {
                    held(&app, &id);
                }
            });
        return;
    }
    if state.holds.up(trigger_id) == crate::hold::Act::Press {
        tracing::debug!(trigger = %trigger_id, "shortcut pressed");
        run(app, trigger_id.to_string());
    }
}

/// A shortcut was held: stop the continuous recording, or ask to start one.
pub fn held(app: &AppHandle, trigger_id: &str) {
    let state = app.state::<AppState>();
    if state.recording.is_continuous() {
        stop_continuous(app);
        return;
    }
    if !matches!(
        state.recording.view(),
        video::RecordingView::Idle | video::RecordingView::Failed { .. }
    ) {
        notify::problem(
            app,
            cargoframe_i18n::t("CargoFrame is already recording"),
            cargoframe_i18n::t("Press the shortcut to stop that recording first, then hold it to record continuously."),
        );
        return;
    }
    let keep = video_settings(&state).window_secs;
    let app2 = app.clone();
    let id = trigger_id.to_string();
    // the question waits for an answer: not on the thread that got the key
    std::thread::spawn(move || {
        use tauri_plugin_dialog::{DialogExt, MessageDialogButtons};
        let yes = app2
            .dialog()
            .message(tf("CargoFrame records your screen until you hold the shortcut again. Each press of a shortcut then opens its window with the last {keep} seconds, and the recording goes on.", &[("keep", &keep)]))
            .title(t("Record continuously?"))
            .buttons(MessageDialogButtons::OkCancelCustom(
                t("Start recording").into(),
                t("Not now").into(),
            ))
            .blocking_show();
        if yes {
            start_continuous(&app2, &id);
        }
    });
}

/// Start a continuous recording, as the layout of `trigger_id` asks (the sounds); it records
/// the whole screen, so the window in focus can change while it runs.
pub fn start_continuous(app: &AppHandle, trigger_id: &str) {
    let state = app.state::<AppState>();
    let settings = video_settings(&state);
    let layout = layout_of(&state, trigger_id);
    let (mut wish, mut notes) = video::wish_for(layout.as_ref(), &focus);
    // the window in focus changes while it runs: the whole screen is recorded, and the window
    // the clip is about is chosen when it is handed out
    wish.area = None;
    wish.window = None;
    let wayland = video::Session::current().wayland;
    let started = state.recording.start_continuous(
        &settings,
        video::Os::current(),
        &video::Session::current(),
        &video::work_dir(&state.store),
        &wish,
    );
    match started {
        Ok(s) => {
            tracing::info!(sound = s.sound, "continuous recording started");
            notes.extend(s.notes);
            // any shortcut may open its layout during it: the keys are read if one shows them
            let watch = crate::watch::Watch::begin(
                app,
                &settings.sign,
                wayland,
                crate::watch::Plan {
                    area: None,
                    keep_ms: Some(u64::from(settings.window_secs) * 1000),
                    keys: any_layout_shows_keys(&state),
                    places: if settings.follow_window {
                        crate::watch::Places::Focused
                    } else {
                        crate::watch::Places::None
                    },
                    frame: None,
                },
            );
            notes.extend(watch.keys_problem().map(str::to_string));
            state.set_watch(watch);
            let mut body = tf("Press a shortcut to open its window with the last {window_secs} seconds; the recording goes on. Hold it two seconds to stop.", &[("window_secs", &settings.window_secs)]);
            for n in &notes {
                body.push(' ');
                body.push_str(n);
            }
            notify::info(app, t("CargoFrame is recording continuously"), &body);
            tray::refresh_menu(app);
        }
        Err(e) => {
            tracing::error!("continuous recording could not start: {e}");
            notify::problem(
                app,
                cargoframe_i18n::t("CargoFrame could not start recording"),
                &e,
            );
        }
    }
}

/// Stop the continuous recording and throw it away (what was handed out stays).
pub fn stop_continuous(app: &AppHandle) {
    let state = app.state::<AppState>();
    state.recording.cancel();
    drop(state.take_watch());
    tray::refresh_menu(app);
    notify::info(
        app,
        t("Continuous recording stopped"),
        t("Nothing more is recorded."),
    );
}

/// Does any layout's Video block show the keys pressed?
fn any_layout_shows_keys(state: &AppState) -> bool {
    state
        .store
        .load_all::<cargoframe_layout::Layout>(Kind::Layouts)
        .map(|l| l.items.iter().any(|(_, l)| shows_keys(Some(l))))
        .unwrap_or(false)
}

/// Does this layout's Video block show the keys pressed?
fn shows_keys(layout: Option<&cargoframe_layout::Layout>) -> bool {
    layout.is_some_and(|l| {
        l.blocks
            .iter()
            .any(|b| matches!(&b.kind, cargoframe_layout::BlockKind::Video(v) if v.keys))
    })
}

/// The recording settings, as they are used (numbers kept in their bounds).
fn video_settings(state: &AppState) -> Video {
    state
        .store
        .load_or_default::<Video>()
        .map(video::normalized)
        .unwrap_or_default()
}

/// How much of the end of a recording is kept, in milliseconds.
fn keep_ms(state: &AppState) -> u64 {
    u64::from(video_settings(state).window_secs) * 1000
}

/// The layout a trigger opens.
fn layout_of(state: &AppState, trigger_id: &str) -> Option<cargoframe_layout::Layout> {
    state
        .store
        .load_item::<Trigger>(Kind::Triggers, trigger_id)
        .ok()
        .flatten()
        .and_then(|t| t.layout_id)
        .and_then(|id| {
            state
                .store
                .load_item::<cargoframe_layout::Layout>(Kind::Layouts, &id)
                .ok()
                .flatten()
        })
}

/// Copy the files ticked by default into the capture's temporary folder, off the thread that
/// opens the window. A share that starts while this runs waits for it (see `Session::with_dir`).
fn stage_files_in_background(app: &AppHandle, session: std::sync::Arc<session::Session>) {
    if session.preselected().is_empty() {
        return;
    }
    let app = app.clone();
    let spawned = std::thread::Builder::new()
        .name("stage-files".into())
        .spawn(move || {
            let state = app.state::<AppState>();
            let open = || {
                // the window may have been closed while the files were being copied
                state
                    .sessions
                    .by_id(session.view.session_id)
                    .is_some_and(|c| std::sync::Arc::ptr_eq(&c, &session))
            };
            let staged = session.stage_preselected(
                &state.workspace,
                crate::share::MAX_STAGED_FILE_BYTES,
                crate::share::MAX_STAGED_TOTAL_BYTES,
                &open,
            );
            tracing::debug!(staged, "files copied for this capture");
        });
    if let Err(e) = spawned {
        tracing::warn!("could not start copying the files: {e}");
    }
}

/// Tell the person every CargoFrame window is in use. True when there is no room.
fn no_room(app: &AppHandle, state: &AppState) -> bool {
    if !state.sessions.is_full() {
        return false;
    }
    notify::problem(
        app,
        &tf(
            "CargoFrame has {MAX_WINDOWS} windows open",
            &[("MAX_WINDOWS", &session::MAX_WINDOWS)],
        ),
        cargoframe_i18n::t("Close one of them, then press the shortcut again."),
    );
    true
}

/// Give a finished capture a window of its own and open it. The windows already open keep
/// their captures: up to ten can be open together.
fn show(app: &AppHandle, state: &AppState, s: session::Session) {
    // what was captured, for the log: the program (its file name only), the layout, the size
    let program = s
        .view
        .app
        .as_ref()
        .and_then(|a| a.exe_path.as_deref())
        .and_then(|p| p.rsplit(['/', '\\']).next())
        .unwrap_or("-")
        .to_string();
    tracing::info!(
        trigger = %s.view.trigger_id,
        layout = s.view.layout.as_ref().map_or("-", |l| l.id.as_str()),
        program = %program,
        subject = s.view.subject,
        width = s.view.image.width,
        height = s.view.image.height,
        video = s.view.video.is_some(),
        debug = s.debug.is_some(),
        "capture taken"
    );
    match state.sessions.place(s) {
        Ok((label, session)) => {
            stage_files_in_background(app, session);
            if let Some(ms) = state.timings.mark("capture", "ready") {
                tracing::info!(ready_ms = ms, "timing: capture ready");
            }
            windowing::open_capture(app, label);
        }
        Err(session::AllWindowsOpen) => {
            // a window was opened while this capture was being taken
            no_room(app, state);
        }
    }
}

/// Take a capture for `trigger_id` and open the CargoFrame window. Safe to call from any
/// thread; does nothing while paused or while another capture is running.
pub fn run(app: &AppHandle, trigger_id: String) {
    run_with(app, trigger_id, session::Incoming::default());
}

/// The same, with values another program sent for the window's blocks (`cargoframe open`).
pub fn run_with(app: &AppHandle, trigger_id: String, incoming: session::Incoming) {
    let Some(state) = app.try_state::<AppState>() else {
        return;
    };
    if state.paused() {
        tracing::debug!("triggers are paused");
        return;
    }
    // read once: whether it records, then what the capture uses
    let trigger = match state
        .store
        .load_item::<Trigger>(Kind::Triggers, &trigger_id)
    {
        Ok(Some(t)) => t,
        found => {
            let why = match found {
                Err(e) => e.to_string(),
                _ => cargoframe_i18n::tf(
                    "trigger \"{value}\" does not exist",
                    &[("value", &trigger_id)],
                ),
            };
            tracing::error!(trigger = %trigger_id, "capture failed: {why}");
            notify::problem(
                app,
                cargoframe_i18n::t("CargoFrame could not capture"),
                &why,
            );
            return;
        }
    };
    // A trigger whose layout has a Video block starts a recording, and stops it the next time.
    if session::records(&state.store, &trigger) {
        // what another program sent waits for the recording to stop (this press, or a later one)
        if !incoming.is_empty() {
            state.keep_incoming(&trigger_id, incoming);
        }
        press_video(app, trigger_id);
        return;
    }
    if no_room(app, &state) {
        return;
    }
    if !state.try_begin_capture() {
        tracing::debug!("a capture is already running");
        return;
    }
    state.timings.begin("capture");
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let worker = app.clone();
        let id = trigger_id.clone();
        let result = tauri::async_runtime::spawn_blocking(move || {
            let state = worker.state::<AppState>();
            let session_id = state.sessions.next_id();
            session::capture_and_prepare(
                &state.store,
                &state.connections,
                &id,
                &trigger,
                session_id,
            )
        })
        .await;
        let state = app.state::<AppState>();
        match result {
            Ok(Ok(mut s)) => {
                crate::debug::attach(&state.store, &state.workspace, &mut s);
                session::apply(&mut s, &state.workspace, &incoming);
                state.set_last_program(s.view.app.as_ref().and_then(|a| a.exe_path.clone()));
                show(&app, &state, s);
            }
            Ok(Err(e)) => {
                tracing::error!(trigger = %trigger_id, "capture failed: {e}");
                notify::problem(
                    &app,
                    cargoframe_i18n::t("CargoFrame could not capture"),
                    &e.to_string(),
                );
            }
            Err(e) => tracing::error!("capture task failed: {e}"),
        }
        state.end_capture();
    });
}

/// A press of a video trigger: the first starts recording, the next stops it and opens the
/// window with the clip. Runs off the thread that got the key, because stopping waits for ffmpeg.
fn press_video(app: &AppHandle, trigger_id: String) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let worker = app.clone();
        let done =
            tauri::async_runtime::spawn_blocking(move || video_step(&worker, &trigger_id)).await;
        if let Err(e) = done {
            tracing::error!("video trigger task failed: {e}");
        }
    });
}

fn video_step(app: &AppHandle, trigger_id: &str) {
    let state = app.state::<AppState>();
    match video::step(
        &state.recording.view(),
        state.recording.started_by_trigger(),
        state.recording.is_continuous(),
    ) {
        Step::Refuse(why) => {
            // no recording to fill: what another program sent for it goes too
            drop(state.take_incoming(trigger_id));
            notify::problem(app, "CargoFrame", why);
        }
        Step::Report(why) => {
            drop(state.take_incoming(trigger_id));
            // hand the failure over (this also clears it), so the next press starts again
            let _ = state.recording.stop();
            drop(state.take_watch());
            tray::refresh_menu(app);
            notify::problem(app, t("The recording stopped by itself"), &why);
        }
        // a recording is not started, or finished, when there would be no window to show it in
        Step::Start | Step::Stop | Step::Snapshot if no_room(app, &state) => {}
        Step::Start => start_recording(app, &state, trigger_id),
        Step::Stop => stop_recording(app, &state, trigger_id),
        Step::Snapshot => snapshot_recording(app, &state, trigger_id),
    }
}

/// The window in focus: where it is, as a part of the desktop to record, and which program it is.
fn focus() -> Option<video::Focus> {
    let app = cargoframe_capture::focused_app().ok().flatten()?;
    let b = app.bounds;
    Some(video::Focus {
        area: cargoframe_video::recorder::Area {
            x: b.x,
            y: b.y,
            w: b.w,
            h: b.h,
        },
        program: app.pid,
        window: Some(app.window),
    })
}

fn start_recording(app: &AppHandle, state: &AppState, trigger_id: &str) {
    let settings = video_settings(state);
    let work = crate::video::work_dir(&state.store);
    // the layout this trigger opens says what to record: the screen or the window in focus, and
    // which sounds go in
    let layout = layout_of(state, trigger_id);
    let (mut wish, mut notes) = video::wish_for(layout.as_ref(), &focus);
    let window = wish.area.is_some();
    let wayland = video::Session::current().wayland;
    // the window is followed if it is moved: the whole screen is recorded, and the clip is
    // cropped to where the window is, moment by moment
    let outline = wish.area.map(|a| cargoframe_indicator::Rect {
        x: a.x,
        y: a.y,
        w: a.w,
        h: a.h,
    });
    let followed = wish
        .window
        .filter(|_| settings.follow_window && !wayland && window);
    // A window followed is recorded with the screen it is on, not the whole desktop: a smaller
    // picture to copy and encode, and on Windows the main screen is copied by the graphics card.
    let mut frame = None;
    if followed.is_some() {
        frame = outline.and_then(|o| crate::watch::screen_of(app, o));
        wish.area = frame.map(|f| cargoframe_video::recorder::Area {
            x: f.x,
            y: f.y,
            w: f.w,
            h: f.h,
        });
    }
    let started = state.recording.start_for_trigger(
        &settings,
        video::Os::current(),
        &video::Session::current(),
        &work,
        settings.window_secs,
        &wish,
    );
    match started {
        Ok(s) => {
            tracing::info!(window, sound = s.sound, "recording started by a trigger");
            notes.extend(s.notes);
            let watch = crate::watch::Watch::begin(
                app,
                &settings.sign,
                wayland,
                crate::watch::Plan {
                    area: outline,
                    keep_ms: None,
                    keys: wish.keys,
                    places: followed
                        .map_or(crate::watch::Places::None, crate::watch::Places::Window),
                    frame,
                },
            );
            notes.extend(watch.keys_problem().map(str::to_string));
            state.set_watch(watch);
            let what = match (window, s.sound) {
                (true, true) => t("your window, with sound"),
                (true, false) => t("your window"),
                (false, true) => t("your screen, with sound"),
                (false, false) => t("your screen"),
            };
            let mut body = tf(
                "Press the shortcut again to stop. Only the last {window_secs} seconds are kept.",
                &[("window_secs", &settings.window_secs)],
            );
            for n in &notes {
                body.push(' ');
                body.push_str(n);
            }
            notify::info(
                app,
                &tf("CargoFrame is recording {what}", &[("what", &what)]),
                &body,
            );
            tray::refresh_menu(app);
        }
        Err(e) => {
            tracing::error!("recording could not start: {e}");
            notify::problem(
                app,
                cargoframe_i18n::t("CargoFrame could not start recording"),
                &e,
            );
        }
    }
}

fn stop_recording(app: &AppHandle, state: &AppState, trigger_id: &str) {
    if !state.try_begin_capture() {
        busy(app);
        return;
    }
    let trial = state.recording.stop();
    let watched = state.take_watch().map(|w| w.finish());
    tray::refresh_menu(app);
    let keep_ms = keep_ms(state);
    let span = watched
        .as_ref()
        .map(|w| crate::watch::Span::ending(w.ran_ms, trial.clip_ms));
    // a window followed as it was moved: the places noted are all of it
    let followed = watched
        .as_ref()
        .and_then(|w| w.places.first())
        .map(|p| p.window);
    let layout = layout_of(state, trigger_id);
    let made = session_from_recording(state, trigger_id, trial, watched.as_ref(), keep_ms)
        .map(|s| with_watched(app, s, watched.as_ref(), span, layout.as_ref(), followed));
    state.end_capture();
    open_recorded(
        app,
        state,
        trigger_id,
        made,
        cargoframe_i18n::t("CargoFrame could not finish the recording"),
    );
}

/// A recording's window, once its session is made: what another program sent for it goes in
/// first. A session that could not be made is said, with `failed`.
fn open_recorded(
    app: &AppHandle,
    state: &AppState,
    trigger_id: &str,
    made: Result<session::Session, String>,
    failed: &str,
) {
    match made {
        Ok(mut s) => {
            if let Some(incoming) = state.take_incoming(trigger_id) {
                session::apply(&mut s, &state.workspace, &incoming);
            }
            state.set_last_program(s.view.app.as_ref().and_then(|a| a.exe_path.clone()));
            show(app, state, s);
        }
        Err(e) => {
            tracing::error!(trigger = %trigger_id, "the recording could not be opened: {e}");
            notify::problem(app, failed, &e);
        }
    }
}

/// A press that would end or cut the recording came while another capture is being prepared:
/// said, so the person knows to press again rather than think the recording stopped.
fn busy(app: &AppHandle) {
    tracing::debug!("a capture is already running");
    notify::problem(
        app,
        "CargoFrame",
        cargoframe_i18n::t("Another capture is being taken: press the shortcut again in a moment."),
    );
}

/// A press during a continuous recording: the window opens with its last seconds, and the
/// recording goes on. The window in focus the longest in that part is what the capture is about.
fn snapshot_recording(app: &AppHandle, state: &AppState, trigger_id: &str) {
    if !state.try_begin_capture() {
        busy(app);
        return;
    }
    let trial = state.recording.snapshot();
    let watched = state.peek_watch();
    let keep_ms = keep_ms(state);
    // the clip ends where the last finished piece does, a little before now
    let span = watched.as_ref().map(|w| {
        crate::watch::Span::ending(w.ran_ms.saturating_sub(trial.behind_ms), trial.clip_ms)
    });
    let layout = layout_of(state, trigger_id);
    let made =
        session_from_recording(state, trigger_id, trial, watched.as_ref(), keep_ms).map(|s| {
            let (s, followed) = crop_to_focus(app, s, watched.as_ref(), keep_ms, layout.as_ref());
            with_watched(app, s, watched.as_ref(), span, layout.as_ref(), followed)
        });
    state.end_capture();
    open_recorded(
        app,
        state,
        trigger_id,
        made,
        cargoframe_i18n::t("CargoFrame could not open the recording"),
    );
}

/// A continuous recording holds the whole screen. When the layout records the window in focus,
/// the window starts cropped to the one in focus the longest in the clip, which the person can
/// change or take away. Gives back that window, to follow it if it was moved.
fn crop_to_focus(
    app: &AppHandle,
    mut s: session::Session,
    watched: Option<&crate::watch::Watched>,
    keep_ms: u64,
    layout: Option<&cargoframe_layout::Layout>,
) -> (session::Session, Option<u64>) {
    let wants_window = layout.is_some_and(|l| {
        l.blocks.iter().any(|b| {
            matches!(&b.kind, cargoframe_layout::BlockKind::Video(v) if v.subject == cargoframe_layout::VideoSubject::FocusedWindow)
        })
    });
    let Some(video) = s.view.video.as_mut() else {
        return (s, None);
    };
    if !wants_window {
        return (s, None);
    }
    let Some((focused, _)) = watched.and_then(|w| crate::watch::longest(w, keep_ms)) else {
        return (s, None);
    };
    let b = focused.bounds;
    let desktop = crate::watch::desktop_of(app);
    video.crop = crate::watch::crop_in(
        cargoframe_indicator::Rect {
            x: b.x,
            y: b.y,
            w: b.w,
            h: b.h,
        },
        desktop.as_ref(),
        (video.width, video.height),
    );
    (s, Some(focused.window))
}

/// What was noted while it recorded, put on the clip: the keys pressed (when the layout shows
/// them), and the crop that follows `followed` as it was moved (when its places were noted).
fn with_watched(
    app: &AppHandle,
    mut s: session::Session,
    watched: Option<&crate::watch::Watched>,
    span: Option<crate::watch::Span>,
    layout: Option<&cargoframe_layout::Layout>,
    followed: Option<u64>,
) -> session::Session {
    let (Some(w), Some(span)) = (watched, span) else {
        return s;
    };
    let Some(video) = s.view.video.as_mut() else {
        return s;
    };
    if shows_keys(layout) {
        video.keys = crate::watch::key_lines(&w.presses, span);
    }
    if let Some(window) = followed.filter(|_| !w.places.is_empty()) {
        // what the recording covers: the window's screen, or (before 0.7.1) the whole desktop
        let desktop = w.frame.or_else(|| crate::watch::desktop_of(app));
        if let Some((crop, path)) = crate::watch::follow_path(
            &w.places,
            window,
            span,
            desktop.as_ref(),
            (video.width, video.height),
        ) {
            video.crop = Some(crop);
            video.follow = path;
        }
    }
    s
}

/// The capture the window shows, from a recording that has just been stopped.
fn session_from_recording(
    state: &AppState,
    trigger_id: &str,
    trial: video::Trial,
    watched: Option<&crate::watch::Watched>,
    keep_ms: u64,
) -> Result<session::Session, String> {
    if !trial.ok {
        return Err(trial.message);
    }
    let clip = trial
        .clip
        .map(std::path::PathBuf::from)
        .ok_or(t("The recording left no clip"))?;
    let trigger = state
        .store
        .load_item::<Trigger>(Kind::Triggers, trigger_id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| {
            tf(
                "trigger \"{trigger_id}\" does not exist",
                &[("trigger_id", &trigger_id)],
            )
        })?;
    let mut captured = session::capture_for_video(&trigger).map_err(|e| e.to_string())?;
    // the data comes from the program in focus the longest in the part kept, not from the one
    // the shortcut was pressed in
    if let Some((app, others)) = watched.and_then(|w| crate::watch::longest(w, keep_ms)) {
        let same = captured.app.as_ref().map(|a| (&a.exe_path, &a.title))
            == Some((&app.exe_path, &app.title));
        if !same || !others.is_empty() {
            let name = app
                .exe_path
                .as_ref()
                .and_then(|p| p.file_stem())
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_else(|| app.title.clone());
            captured.notes.push(if others.is_empty() {
                tf("The data is from {name}, in focus during the recording.", &[("name", &name)])
            } else {
                tf("The recording also shows {value}; the data is from {name}, in focus the longest.", &[("value", &others.join(", ")), ("name", &name)])
            });
            captured.app = Some(app);
        }
    }
    session::prepare_video(
        &state.store,
        &state.connections,
        &state.workspace,
        trigger_id,
        &trigger,
        captured,
        session::now(),
        state.sessions.next_id(),
        &clip,
        session::ClipInfo {
            width: trial.width,
            height: trial.height,
            duration_ms: trial.clip_ms,
            bytes: trial.clip_bytes,
            has_audio: trial.clip_audio,
            ends_before_ms: trial.behind_ms,
        },
    )
    .map_err(|e| e.to_string())
}

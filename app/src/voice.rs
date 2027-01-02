//! Typing by voice (0.9.5, #182): the models downloaded from Preferences, and the microphone
//! heard for the CargoFrame window.
//!
//! A model is downloaded only when the person presses Download, from its publisher, and kept only
//! when its fingerprint is the one written in `cargoframe_voice::MODELS`. The sound is heard here
//! and dropped as soon as it is text; nothing of it is sent or written.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use cargoframe_config::Voice;
use cargoframe_i18n::t;
use cargoframe_net::{Http, Request};
use cargoframe_voice::{Engine, Hearing, Microphone, Stop, MODELS};
use serde::Serialize;

/// A loaded model is dropped after this long without use: it holds tens to hundreds of MB.
const KEEP_LOADED: Duration = Duration::from_secs(3 * 60);
/// The microphone is closed when nothing has asked to hear it for this long (the window's
/// button asks again at once after each thing said).
const MIC_IDLE: Duration = Duration::from_secs(5);
/// A pause this long ends what is said.
const PAUSE_MS: usize = 700;
/// One thing said lasts at most this long (whisper hears 30 s at a time).
const LONGEST_MS: usize = 28_000;

/// One model as Preferences shows it.
/// The window's copy is `VoiceModel` in ui/src/lib/types.ts.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct VoiceModel {
    pub id: String,
    /// Fast, Balanced, Accurate (#191).
    pub name: String,
    pub label: String,
    pub bytes: u64,
    pub installed: bool,
    /// Bytes downloaded so far and the whole, while it downloads.
    pub downloading: Option<(u64, u64)>,
    /// Why the last download did not finish.
    pub problem: Option<String>,
}

/// What the windows said of their field: its choices, by window, and the window last in use.
#[derive(Default)]
struct Targets {
    hints: HashMap<String, Vec<String>>,
    last: Option<String>,
}

/// The microphone button's state, the same in every CargoFrame window (`voice-state`).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct VoiceOn {
    pub on: bool,
    /// Why it went off by itself (no model, no microphone).
    pub problem: Option<String>,
}

#[derive(Default)]
struct Loaded {
    engine: Option<Engine>,
    used: Option<Instant>,
}

pub struct VoiceState {
    http: Arc<dyn Http>,
    dir: PathBuf,
    loaded: Arc<Mutex<Loaded>>,
    /// The microphone, open while the window's button is on (#190), and when it was last heard.
    mic: Arc<Mutex<Option<(Microphone, Instant)>>>,
    stop: Stop,
    listening: AtomicBool,
    downloads: Arc<Mutex<HashMap<String, (u64, u64)>>>,
    /// The microphone button, one for every CargoFrame window (#201).
    on: AtomicBool,
    /// The thread that listens for the windows runs.
    running: AtomicBool,
    /// Each window's field and its choices, and the window last in use.
    targets: Mutex<Targets>,
    problems: Arc<Mutex<HashMap<String, String>>>,
    janitor: AtomicBool,
}

impl VoiceState {
    /// `dir` is the data folder's `voice`, where the models go.
    pub fn new(http: Arc<dyn Http>, dir: PathBuf) -> Self {
        Self {
            http,
            dir,
            loaded: Arc::default(),
            mic: Arc::default(),
            stop: Stop::default(),
            listening: AtomicBool::new(false),
            downloads: Arc::default(),
            on: AtomicBool::new(false),
            running: AtomicBool::new(false),
            targets: Mutex::default(),
            problems: Arc::default(),
            janitor: AtomicBool::new(false),
        }
    }

    fn path(&self, id: &str) -> Option<PathBuf> {
        cargoframe_voice::model(id).map(|m| self.dir.join(m.file))
    }

    /// Every model, whether it is here, and any download going.
    pub fn models(&self) -> Vec<VoiceModel> {
        let downloads = self.downloads.lock().unwrap_or_else(|e| e.into_inner());
        let problems = self.problems.lock().unwrap_or_else(|e| e.into_inner());
        MODELS
            .iter()
            .map(|m| VoiceModel {
                id: m.id.to_string(),
                name: t(m.name).to_string(),
                label: t(m.label).to_string(),
                bytes: m.bytes,
                installed: self.dir.join(m.file).is_file(),
                downloading: downloads.get(m.id).copied(),
                problem: problems.get(m.id).cloned(),
            })
            .collect()
    }

    /// Download a model on its own thread; `changed` is called as it goes and when it ends.
    pub fn download(
        &self,
        id: &str,
        changed: impl Fn() + Send + Sync + 'static,
    ) -> Result<(), String> {
        let model = cargoframe_voice::model(id)
            .ok_or_else(|| t("There is no such voice model").to_string())?;
        {
            let mut d = self.downloads.lock().unwrap_or_else(|e| e.into_inner());
            if d.contains_key(id) {
                return Err(t("This model is already being downloaded").into());
            }
            d.insert(id.to_string(), (0, model.bytes));
        }
        self.problems
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(id);
        let http = self.http.clone();
        let to = self.dir.join(model.file);
        let downloads = self.downloads.clone();
        let problems = self.problems.clone();
        let id = id.to_string();
        std::thread::spawn(move || {
            let request = Request::get(model.url()).timeout(Duration::from_secs(30 * 60));
            let mut last = Instant::now();
            let result = cargoframe_update::fetch_pinned(
                http.as_ref(),
                &request,
                model.sha256,
                &to,
                model.bytes + model.bytes / 4,
                &mut |p| {
                    downloads
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .insert(id.clone(), (p.done, p.total.unwrap_or(model.bytes)));
                    if last.elapsed() > Duration::from_millis(250) {
                        last = Instant::now();
                        changed();
                    }
                },
            );
            downloads
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .remove(&id);
            if let Err(e) = result {
                tracing::warn!("voice model {id}: {e}");
                problems
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .insert(id.clone(), e.to_string());
            }
            changed();
        });
        Ok(())
    }

    /// Remove a downloaded model (through cleanup.rs), first letting go of it if it is loaded.
    pub fn remove(&self, id: &str, data: &std::path::Path) -> Result<(), String> {
        let model = cargoframe_voice::model(id)
            .ok_or_else(|| t("There is no such voice model").to_string())?;
        {
            let mut l = self.loaded.lock().unwrap_or_else(|e| e.into_inner());
            if l.engine.as_ref().is_some_and(|e| e.model() == id) {
                l.engine = None;
            }
        }
        crate::cleanup::remove_voice_model(data, model.file);
        Ok(())
    }

    /// Hear the microphone until one thing has been said, and return its text ("" when nothing
    /// was). Blocking: call it off the main thread.
    pub fn listen(&self, settings: &Voice, hints: Vec<String>) -> Result<String, String> {
        if !settings.enabled {
            return Err(t("Typing by voice is off in Preferences").into());
        }
        let path = self
            .path(&settings.model)
            .filter(|p| p.is_file())
            .ok_or_else(|| {
                t("Download a voice model in Settings, Preferences, first").to_string()
            })?;
        if self.listening.swap(true, Ordering::SeqCst) {
            return Err(t("The microphone is already listening").into());
        }
        self.stop.reset();
        let result = (|| {
            // the model loads while the person starts speaking
            let loader = {
                let loaded = self.loaded.clone();
                let id = settings.model.clone();
                std::thread::spawn(move || -> Result<(), String> {
                    let mut l = loaded.lock().unwrap_or_else(|e| e.into_inner());
                    if l.engine.as_ref().is_none_or(|e| e.model() != id) {
                        l.engine = None;
                        l.engine = Some(Engine::load(&path, &id).map_err(|e| e.to_string())?);
                    }
                    l.used = Some(Instant::now());
                    Ok(())
                })
            };
            let heard = self.hear_one(&settings.microphone, settings.denoise);
            let loaded_ok = loader
                .join()
                .unwrap_or_else(|_| Err("the model could not be loaded".into()));
            let samples = heard?;
            loaded_ok?;
            if samples.is_empty() {
                return Ok(String::new());
            }
            let how = Hearing {
                language: language_of(settings),
                translate: settings.translate,
                hints,
            };
            let mut l = self.loaded.lock().unwrap_or_else(|e| e.into_inner());
            l.used = Some(Instant::now());
            let engine = l
                .engine
                .as_ref()
                .ok_or_else(|| "the model is not loaded".to_string())?;
            engine.hear(&samples, &how).map_err(|e| e.to_string())
        })();
        self.listening.store(false, Ordering::SeqCst);
        self.watch_idle();
        result
    }

    /// One thing said, from the microphone kept open between calls (opened again when another
    /// one was chosen). Stopped, the microphone is closed.
    fn hear_one(&self, name: &str, denoise: bool) -> Result<Vec<f32>, String> {
        let mut slot = self.mic.lock().unwrap_or_else(|e| e.into_inner());
        if slot.as_ref().is_none_or(|(m, _)| m.name() != name) {
            *slot = None;
            *slot = Some((
                Microphone::open(name).map_err(|e| e.to_string())?,
                Instant::now(),
            ));
        }
        let heard = match slot.as_mut() {
            Some((mic, used)) => {
                let heard = mic.next(&self.stop, PAUSE_MS, LONGEST_MS, denoise);
                *used = Instant::now();
                heard.map_err(|e| e.to_string())
            }
            None => Err("the microphone is not open".to_string()),
        };
        if heard.is_err() || self.stop.is_stopped() {
            *slot = None;
        }
        heard
    }

    /// Whether the microphone button is on.
    pub fn is_on(&self) -> bool {
        self.on.load(Ordering::SeqCst)
    }

    /// The window `label` shows a field with these choices (empty: a text), and is in use.
    pub fn focus(&self, label: &str, hints: Vec<String>) {
        let mut t = self.targets.lock().unwrap_or_else(|e| e.into_inner());
        t.hints.insert(label.to_string(), hints);
        t.last = Some(label.to_string());
    }

    /// The window `label` is closed: it takes no more words.
    pub fn forget(&self, label: &str) {
        let mut t = self.targets.lock().unwrap_or_else(|e| e.into_inner());
        t.hints.remove(label);
        if t.last.as_deref() == Some(label) {
            t.last = None;
        }
    }

    /// Which of `open` windows takes the words: the one in focus, else the one last in use,
    /// else any. With its field's choices.
    fn target(&self, open: &[String], focused: Option<&str>) -> Option<(String, Vec<String>)> {
        let t = self.targets.lock().unwrap_or_else(|e| e.into_inner());
        let label = focused
            .filter(|f| open.iter().any(|o| o == f))
            .map(str::to_string)
            .or_else(|| t.last.clone().filter(|l| open.contains(l)))
            .or_else(|| open.first().cloned())?;
        let hints = t.hints.get(&label).cloned().unwrap_or_default();
        Some((label, hints))
    }

    /// Close the microphone now, the button staying as it is (no window open, #201).
    fn close_mic(&self) {
        if let Ok(mut slot) = self.mic.try_lock() {
            *slot = None;
        }
    }

    /// Typing by voice was turned off: stop listening, close the microphone and let go of the
    /// model at once (#189).
    pub fn turn_off(&self) {
        self.on.store(false, Ordering::SeqCst);
        self.stop.stop();
        if let Ok(mut slot) = self.mic.try_lock() {
            *slot = None;
        }
        self.loaded.lock().unwrap_or_else(|e| e.into_inner()).engine = None;
    }

    /// One thread that closes the microphone when nothing asks to hear it any more (a window
    /// gone without saying so), and drops a model not used for a while.
    fn watch_idle(&self) {
        if self.janitor.swap(true, Ordering::SeqCst) {
            return;
        }
        let loaded = self.loaded.clone();
        let mic = self.mic.clone();
        std::thread::spawn(move || loop {
            std::thread::sleep(Duration::from_secs(2));
            // held while listening: then it is in use
            if let Ok(mut slot) = mic.try_lock() {
                if slot
                    .as_ref()
                    .is_some_and(|(_, used)| used.elapsed() > MIC_IDLE)
                {
                    *slot = None;
                }
            }
            let mut l = loaded.lock().unwrap_or_else(|e| e.into_inner());
            if l.engine.is_some() && l.used.is_none_or(|u| u.elapsed() > KEEP_LOADED) {
                l.engine = None;
            }
        });
    }
}

/// The microphone button of every CargoFrame window turned on or off (#201). On, one thread
/// hears the microphone for all of them and sends each thing said to the window in use; while no
/// CargoFrame window is open it closes the microphone and waits for one.
pub fn set_on(app: &tauri::AppHandle, on: bool) {
    use tauri::Manager;
    let state = app.state::<crate::state::AppState>();
    let voice = &state.voice;
    voice.on.store(on, Ordering::SeqCst);
    if !on {
        voice.stop.stop();
    } else if !voice.running.swap(true, Ordering::SeqCst) {
        let app = app.clone();
        let spawned = std::thread::Builder::new()
            .name("voice".into())
            .spawn(move || run(&app));
        if spawned.is_err() {
            voice.running.store(false, Ordering::SeqCst);
            voice.on.store(false, Ordering::SeqCst);
        }
    }
    tell(app, None);
}

/// Every window hears the button's state.
fn tell(app: &tauri::AppHandle, problem: Option<String>) {
    use tauri::{Emitter, Manager};
    let on = app.state::<crate::state::AppState>().voice.is_on();
    let _ = app.emit("voice-state", VoiceOn { on, problem });
}

/// The windows showing a capture, and the one in focus among them.
fn open_windows(app: &tauri::AppHandle) -> (Vec<String>, Option<String>) {
    use tauri::Manager;
    let state = app.state::<crate::state::AppState>();
    let open = state.sessions.labels();
    let focused = open
        .iter()
        .find(|l| {
            app.get_webview_window(l)
                .and_then(|w| w.is_focused().ok())
                .unwrap_or(false)
        })
        .cloned();
    (open, focused)
}

fn run(app: &tauri::AppHandle) {
    use tauri::{Emitter, Manager};
    let state = app.state::<crate::state::AppState>();
    let voice = &state.voice;
    let mut problem = None;
    while voice.is_on() {
        let (open, focused) = open_windows(app);
        let Some((_, hints)) = voice.target(&open, focused.as_deref()) else {
            // no CargoFrame window: the microphone is closed until one opens
            voice.close_mic();
            std::thread::sleep(Duration::from_millis(300));
            continue;
        };
        // the last window closing while it listens stops the listening
        let watching = Arc::new(AtomicBool::new(true));
        {
            let app = app.clone();
            let watching = watching.clone();
            std::thread::spawn(move || {
                while watching.load(Ordering::SeqCst) {
                    std::thread::sleep(Duration::from_millis(250));
                    let state = app.state::<crate::state::AppState>();
                    if state.sessions.labels().is_empty() {
                        state.voice.stop.stop();
                        break;
                    }
                }
            });
        }
        let general = state
            .store
            .load_or_default::<cargoframe_config::General>()
            .unwrap_or_default();
        let heard = voice.listen(&general.voice, hints);
        watching.store(false, Ordering::SeqCst);
        match heard {
            Ok(text) if !text.is_empty() => {
                // the window in use when it was said; it may have changed while it was heard
                let (open, focused) = open_windows(app);
                if let Some((label, _)) = voice.target(&open, focused.as_deref()) {
                    let _ = app.emit_to(label.as_str(), "voice-said", text);
                }
            }
            Ok(_) => {}
            Err(e) => {
                problem = Some(e);
                voice.on.store(false, Ordering::SeqCst);
            }
        }
    }
    voice.close_mic();
    voice.running.store(false, Ordering::SeqCst);
    tell(app, problem);
}

/// The language to hear: the windows' own for `ui`, the model's guess for `auto`.
fn language_of(v: &Voice) -> Option<String> {
    match v.language.as_str() {
        "auto" | "" => None,
        "ui" => Some(cargoframe_i18n::language().to_string()),
        code => Some(code.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_language_follows_the_setting() {
        let mut v = Voice {
            language: "auto".into(),
            ..Voice::default()
        };
        assert_eq!(language_of(&v), None);
        v.language = "de".into();
        assert_eq!(language_of(&v).as_deref(), Some("de"));
        v.language = "ui".into();
        assert_eq!(
            language_of(&v).as_deref(),
            Some(cargoframe_i18n::language())
        );
    }

    #[test]
    fn the_words_go_to_the_window_in_use() {
        let dir = tempfile::tempdir().unwrap();
        let state = VoiceState::new(
            Arc::new(cargoframe_net::UreqHttp::new()),
            dir.path().join("voice"),
        );
        let open = vec!["capture".to_string(), "capture-2".to_string()];
        // no window said anything yet: the first one open
        assert_eq!(state.target(&open, None).unwrap().0, "capture");
        state.focus("capture-2", vec!["Bug".into(), "Story".into()]);
        state.focus("capture", vec![]);
        // the window in focus, with its field's choices
        assert_eq!(
            state.target(&open, Some("capture-2")).unwrap(),
            (
                "capture-2".to_string(),
                vec!["Bug".to_string(), "Story".to_string()]
            )
        );
        // none in focus (another program is): the window last in use
        assert_eq!(state.target(&open, None).unwrap().0, "capture");
        // it closes: the other one
        state.forget("capture");
        assert_eq!(
            state.target(&["capture-2".to_string()], None).unwrap().0,
            "capture-2"
        );
        // no window open: nothing hears
        assert!(state.target(&[], None).is_none());
    }

    #[test]
    fn listening_needs_it_on_and_a_model() {
        let dir = tempfile::tempdir().unwrap();
        let state = VoiceState::new(
            Arc::new(cargoframe_net::UreqHttp::new()),
            dir.path().join("voice"),
        );
        let mut v = Voice::default();
        assert!(state.listen(&v, vec![]).unwrap_err().contains("off"));
        v.enabled = true;
        assert!(state.listen(&v, vec![]).unwrap_err().contains("Download"));
        let models = state.models();
        assert_eq!(models.len(), 3);
        assert!(models
            .iter()
            .all(|m| !m.installed && m.downloading.is_none()));
    }
}

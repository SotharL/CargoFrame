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
use cargoframe_voice::{Engine, Hearing, Stop, MODELS};
use serde::Serialize;

/// A loaded model is dropped after this long without use: it holds tens to hundreds of MB.
const KEEP_LOADED: Duration = Duration::from_secs(3 * 60);
/// A pause this long ends what is said.
const PAUSE_MS: usize = 900;
/// One thing said lasts at most this long (whisper hears 30 s at a time).
const LONGEST_MS: usize = 28_000;

/// One model as Preferences shows it.
/// The window's copy is `VoiceModel` in ui/src/lib/types.ts.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct VoiceModel {
    pub id: String,
    pub label: String,
    pub bytes: u64,
    pub installed: bool,
    /// Bytes downloaded so far and the whole, while it downloads.
    pub downloading: Option<(u64, u64)>,
    /// Why the last download did not finish.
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
    stop: Stop,
    listening: AtomicBool,
    downloads: Arc<Mutex<HashMap<String, (u64, u64)>>>,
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
            stop: Stop::default(),
            listening: AtomicBool::new(false),
            downloads: Arc::default(),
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
            let heard = cargoframe_voice::listen(&self.stop, PAUSE_MS, LONGEST_MS)
                .map_err(|e| e.to_string());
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

    /// Stop listening: what was said so far is still written.
    pub fn stop(&self) {
        self.stop.stop();
    }

    /// One thread, while a model is loaded, that drops it once it has not been used for a while.
    fn watch_idle(&self) {
        if self.janitor.swap(true, Ordering::SeqCst) {
            return;
        }
        let loaded = self.loaded.clone();
        std::thread::spawn(move || loop {
            std::thread::sleep(Duration::from_secs(20));
            let mut l = loaded.lock().unwrap_or_else(|e| e.into_inner());
            if l.engine.is_none() {
                continue;
            }
            if l.used.is_none_or(|u| u.elapsed() > KEEP_LOADED) {
                l.engine = None;
            }
        });
    }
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

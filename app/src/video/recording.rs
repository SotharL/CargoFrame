//! The recording running: started by a shortcut, by continuous recording or by the test, stopped, and its clip.

use super::*;

/// How long a recording started from Settings may run before it is stopped for the person.
const MANUAL_LIMIT: Duration = Duration::from_secs(600);

/// A recording that is running.
struct Active {
    recorder: Recorder,
    found: Found,
    choice: Choice,
    work: PathBuf,
    /// How many seconds the clip keeps; the rest of a long recording is thrown away as it goes.
    keep_secs: u32,
    began: Instant,
}

enum Slot {
    Idle {
        /// Why the last recording ended by itself, until the person has been told.
        failure: Option<String>,
    },
    Running(Box<Active>),
    /// Stopped; the clip is being joined.
    Finishing,
}

/// What the settings window shows of a recording.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum RecordingView {
    Idle,
    Recording {
        elapsed_ms: u64,
        /// How much of the end of the recording is kept right now.
        buffered_ms: u64,
        /// The disk budget, not the window, cut the start.
        squeezed: bool,
        keep_secs: u32,
    },
    Finishing,
    /// It ended by itself.
    Failed {
        message: String,
    },
}

/// The folder (inside the app's data folder) a recording started by a trigger works in. Settings,
/// Video has its own (`video-test`), so a test never touches a real recording.
pub fn work_dir(store: &cargoframe_config::Store) -> PathBuf {
    store.dirs().data().join("video-recording")
}

/// What a press of a video trigger does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// Nothing is recording: start.
    Start,
    /// A recording this trigger family started is running: stop it and open the window.
    Stop,
    /// A continuous recording is running: open the window with its last seconds, and go on.
    Snapshot,
    /// Something else is going on; this is what to tell the person.
    Refuse(&'static str),
    /// The recording ended by itself: say why (and the next press starts a new one).
    Report(String),
}

/// Decide what a press of a video trigger does, from where the recording stands.
pub fn step(view: &RecordingView, started_by_trigger: bool, continuous: bool) -> Step {
    match view {
        RecordingView::Idle => Step::Start,
        RecordingView::Failed { message } if started_by_trigger => Step::Report(message.clone()),
        RecordingView::Failed { .. } => Step::Start,
        RecordingView::Recording { .. } if started_by_trigger && continuous => Step::Snapshot,
        RecordingView::Recording { .. } if started_by_trigger => Step::Stop,
        RecordingView::Recording { .. } => Step::Refuse(t(
            "A test recording started from Settings is running. Stop it there first.",
        )),
        RecordingView::Finishing => Step::Refuse(t("The last recording is still being finished.")),
    }
}

/// The one recording that can run at a time: started, watched and stopped by commands.
pub struct Recording {
    slot: Mutex<Slot>,
    /// The running recording was started by a trigger: it is not stopped after ten minutes (the
    /// person stops it with the shortcut, and only the last seconds are kept anyway).
    pub(super) by_trigger: std::sync::atomic::AtomicBool,
    /// The running recording goes on until a shortcut is held again: a press hands out its last
    /// seconds instead of stopping it.
    pub(super) continuous: std::sync::atomic::AtomicBool,
    /// Counts the copies handed out, so each has a folder of its own.
    snapshots: std::sync::atomic::AtomicU64,
}

impl Default for Recording {
    fn default() -> Self {
        Self::new()
    }
}

impl Recording {
    pub fn new() -> Self {
        Self {
            slot: Mutex::new(Slot::Idle { failure: None }),
            by_trigger: std::sync::atomic::AtomicBool::new(false),
            continuous: std::sync::atomic::AtomicBool::new(false),
            snapshots: std::sync::atomic::AtomicU64::new(0),
        }
    }

    /// Is a continuous recording running (one that a press does not stop)?
    pub fn is_continuous(&self) -> bool {
        self.continuous.load(std::sync::atomic::Ordering::SeqCst)
            && matches!(&*self.lock(), Slot::Running(_))
    }

    /// Like `start_for_trigger`, for a recording that goes on until a shortcut is held again.
    pub fn start_continuous(
        &self,
        video: &Video,
        os: Os,
        session: &Session,
        work: &Path,
        wish: &Wish,
    ) -> Result<Started, String> {
        let started = self.start_wanting_for(
            video,
            os,
            session,
            work,
            video.window_secs,
            wish,
            Some(Video::MAX_CONTINUOUS_SECS),
        )?;
        self.by_trigger
            .store(true, std::sync::atomic::Ordering::SeqCst);
        self.continuous
            .store(true, std::sync::atomic::Ordering::SeqCst);
        Ok(started)
    }

    /// The last seconds of the running recording as a clip of their own, while it goes on.
    pub fn snapshot(&self) -> Trial {
        let n = self
            .snapshots
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        // copy the pieces under the lock (a few files), join them without it
        let taken = {
            let mut slot = self.lock();
            let Slot::Running(a) = &mut *slot else {
                return Trial::failed(t("No recording is running."), None);
            };
            let dir = a.work.join(format!("snapshot-{n}"));
            let _ = std::fs::remove_dir_all(&dir);
            let ran = u64::try_from(a.recorder.elapsed().as_millis()).unwrap_or(u64::MAX);
            a.recorder.snapshot(&dir).map(|segments| {
                let end = segments.last().map_or(ran, |s| s.end_ms);
                (
                    segments,
                    dir,
                    a.found.clone(),
                    a.choice.clone(),
                    ran.saturating_sub(end),
                )
            })
        };
        let (segments, dir, found, choice, behind_ms) = match taken {
            Ok(t) => t,
            Err(e) => return Trial::failed(e.to_string(), None),
        };
        let clip = dir.join(TRIAL_CLIP);
        let joined = recorder::assemble(&found.ffmpeg, &segments, &dir, &clip, &|| false);
        drop(segments);
        if let Err(e) = joined {
            let _ = std::fs::remove_dir_all(&dir);
            return Trial::failed(e.to_string(), Some(&choice));
        }
        let info = match probe(&found.ffprobe, &clip) {
            Ok(i) => i,
            Err(e) => {
                let _ = std::fs::remove_dir_all(&dir);
                return Trial::failed(
                    tf("The clip could not be read back: {e}", &[("e", &e)]),
                    Some(&choice),
                );
            }
        };
        Trial {
            ok: true,
            message: tf(
                "The last {seconds} s of the recording.",
                &[(
                    "seconds",
                    &format!("{:.1}", info.duration_ms as f64 / 1000.0),
                )],
            ),
            capture: Some(choice.capture),
            encoder: Some(choice.encoder),
            width: info.width,
            height: info.height,
            clip_ms: info.duration_ms,
            clip_bytes: std::fs::metadata(&clip).map(|m| m.len()).unwrap_or(0),
            clip_audio: info.has_audio,
            took_ms: 0,
            clip: Some(clip.display().to_string()),
            behind_ms,
        }
    }

    /// Was the running recording started by a video trigger (and not from Settings)?
    pub fn started_by_trigger(&self) -> bool {
        self.by_trigger.load(std::sync::atomic::Ordering::SeqCst)
    }

    /// Like `start`, for a video trigger.
    pub fn start_for_trigger(
        &self,
        video: &Video,
        os: Os,
        session: &Session,
        work: &Path,
        keep_secs: u32,
        wish: &Wish,
    ) -> Result<Started, String> {
        let started = self.start_wanting(video, os, session, work, keep_secs, wish)?;
        self.by_trigger
            .store(true, std::sync::atomic::Ordering::SeqCst);
        Ok(started)
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Slot> {
        self.slot.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Find ffmpeg, choose how to record, and start. `keep_secs` is how much of the end the
    /// clip keeps.
    pub fn start(
        &self,
        video: &Video,
        os: Os,
        session: &Session,
        work: &Path,
        keep_secs: u32,
    ) -> Result<(), String> {
        self.start_wanting(video, os, session, work, keep_secs, &Wish::default())
            .map(|_| ())
    }

    /// `start`, with what a layout's video block asks for.
    pub fn start_wanting(
        &self,
        video: &Video,
        os: Os,
        session: &Session,
        work: &Path,
        keep_secs: u32,
        wish: &Wish,
    ) -> Result<Started, String> {
        self.start_wanting_for(video, os, session, work, keep_secs, wish, None)
    }

    #[allow(clippy::too_many_arguments)]
    fn start_wanting_for(
        &self,
        video: &Video,
        os: Os,
        session: &Session,
        work: &Path,
        keep_secs: u32,
        wish: &Wish,
        max_run_secs: Option<u32>,
    ) -> Result<Started, String> {
        validate(video)?;
        // a recording started by hand has the ten-minute limit (see `view`)
        let idle = matches!(&*self.lock(), Slot::Idle { .. });
        if idle {
            self.by_trigger
                .store(false, std::sync::atomic::Ordering::SeqCst);
            self.continuous
                .store(false, std::sync::atomic::Ordering::SeqCst);
        }
        // refuse early, before looking for ffmpeg, so the message is the right one
        match &*self.lock() {
            Slot::Idle { .. } => {}
            Slot::Running(_) => return Err(t("A recording is already running.").into()),
            Slot::Finishing => return Err(t("The last recording is still being finished.").into()),
        }
        let found = find(video, program_beside_app().as_deref())?;
        let choice = choose(video, &found, os, session)?;
        let mut notes = Vec::new();
        let sources = match &wish.audio {
            Some(audio) => {
                let plan = crate::audio::plan(
                    audio,
                    os,
                    crate::audio::pulse_running(),
                    wish.program,
                    &|| crate::audio::list(&found.ffmpeg, os),
                );
                notes.extend(plan.notes);
                plan.sources
            }
            None => Vec::new(),
        };
        let extras = Extras {
            area: wish.area,
            sources,
            patience: SOUND_PATIENCE,
            listen: None,
            max_run_secs,
            screens: cargoframe_capture::screens(),
        };
        let mut started =
            self.start_with_extras(found, choice, video, session, work, keep_secs, &extras)?;
        notes.append(&mut started.notes);
        started.notes = notes;
        Ok(started)
    }

    #[cfg(test)]
    pub(super) fn start_with(
        &self,
        found: Found,
        choice: Choice,
        video: &Video,
        session: &Session,
        work: &Path,
        keep_secs: u32,
    ) -> Result<(), String> {
        self.start_with_extras(
            found,
            choice,
            video,
            session,
            work,
            keep_secs,
            &Extras::default(),
        )
        .map(|_| ())
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn start_with_extras(
        &self,
        found: Found,
        choice: Choice,
        video: &Video,
        session: &Session,
        work: &Path,
        keep_secs: u32,
        extras: &Extras,
    ) -> Result<Started, String> {
        let mut choice = choice;
        // The graphics-card capture sees the main screen only (output 0 is the screen Windows
        // calls main). What it cannot see is taken by GDI, which sees the whole desktop.
        if choice.capture == VideoCapture::Ddagrab
            && found.captures.contains(&VideoCapture::Gdigrab)
            && !dda_sees(
                extras.area,
                extras.screens,
                video.capture == VideoCapture::Ddagrab,
            )
        {
            choice.capture = VideoCapture::Gdigrab;
        }
        let mut slot = self.lock();
        match &*slot {
            Slot::Idle { .. } => {}
            Slot::Running(_) => return Err(t("A recording is already running.").into()),
            Slot::Finishing => return Err(t("The last recording is still being finished.").into()),
        }
        let _ = std::fs::remove_dir_all(work);
        let ring = work.join("ring");
        std::fs::create_dir_all(&ring).map_err(|e| {
            tf(
                "CargoFrame could not make a folder for the recording: {e}",
                &[("e", &e)],
            )
        })?;
        let mut cfg = recorder_config(&found, &choice, video, session, &ring);
        cfg.window = Window::seconds(keep_secs);
        cfg.area = extras.area;
        // about one main screen's pixels: three screens cost what one does
        cfg.max_pixels =
            recorder::pixels_for(extras.screens.map(|s| (s.main_width, s.main_height)));
        if let Some(secs) = extras.max_run_secs {
            cfg.max_run_secs = secs;
        }
        let mut notes = Vec::new();
        let listen = extras.listen.unwrap_or(listen_to_the_computer);
        // Wayland: the desktop shares the screen as a stream, which GStreamer reads for ffmpeg.
        // The feed serves each ffmpeg started, so it stays here until the recording runs.
        let picture = if choice.capture == VideoCapture::Wayland {
            let (feed, part) = open_wayland_picture(
                &found,
                cfg.fps,
                extras.area,
                cfg.max_height,
                work,
                &mut notes,
            )?;
            cfg.capture = Capture::Feed {
                port: feed.port(),
                part,
            };
            cfg.area = None;
            Some(feed)
        } else {
            None
        };
        // A sound CargoFrame listens to serves one ffmpeg only: each start opens them again.
        let launch =
            |cfg: &mut Config, notes: &mut Vec<String>, sound: bool| -> Result<Recorder, String> {
                let (inputs, feeds) = if sound {
                    open_sounds(&extras.sources, listen, notes)
                } else {
                    (Vec::new(), Vec::new())
                };
                cfg.audio = inputs;
                let mut recorder = Recorder::start(cfg).map_err(|e| e.to_string())?;
                for feed in feeds {
                    recorder.keep(Box::new(feed));
                }
                Ok(recorder)
            };
        let mut recorder = launch(&mut cfg, &mut notes, true)?;
        // What ffmpeg refuses at once (a sound device that is not there, a capture or a
        // hardware encoder this PC does not have) is swapped for what always works: GDI,
        // software compression, no sound. The picture matters more than the sound.
        let auto_capture = video.capture == VideoCapture::Auto;
        let auto_encoder = video.encoder == VideoEncoder::Auto;
        let mut sound = true;
        let mut again = Vec::new();
        for _ in 0..3 {
            let can_swap_capture = auto_capture
                && choice.capture == VideoCapture::Ddagrab
                && found.captures.contains(&VideoCapture::Gdigrab);
            let can_swap_encoder = auto_encoder
                && choice.encoder != VideoEncoder::Software
                && found.encoders.contains(&VideoEncoder::Software);
            if cfg.audio.is_empty() && !can_swap_capture && !can_swap_encoder {
                break;
            }
            let Some(why) = recorder.early_failure(extras.patience) else {
                break;
            };
            recorder.cancel();
            let _ = std::fs::remove_dir_all(&ring);
            let _ = std::fs::create_dir_all(&ring);
            match early_failure_of(
                &why,
                !cfg.audio.is_empty(),
                can_swap_capture,
                can_swap_encoder,
            ) {
                Failed::Capture => {
                    tracing::warn!("the graphics-card capture failed ({why}): recording with GDI");
                    choice.capture = VideoCapture::Gdigrab;
                    cfg.capture = Capture::Gdigrab;
                }
                Failed::Encoder => {
                    tracing::warn!("the hardware encoder failed ({why}): recording with software");
                    forget_fast(&found.ffmpeg);
                    choice.encoder = VideoEncoder::Software;
                    cfg.encoder = Encoder::X264 {
                        preset: X264Preset::Ultrafast,
                    };
                }
                Failed::Sound => {
                    notes.push(tf(
                        "The sound could not be recorded, so this recording has none ({why}).",
                        &[("why", &why)],
                    ));
                    sound = false;
                }
            }
            recorder = launch(&mut cfg, &mut again, sound)?;
        }
        if let Some(p) = picture {
            recorder.keep(Box::new(p));
        }
        let sound = !cfg.audio.is_empty();
        // what this recording is, for the log a bug report attaches: a crash or a slow PC is
        // explained by the size, the capture and the encoder
        tracing::info!(
            capture = capture_name(choice.capture),
            encoder = encoder_name(choice.encoder),
            fps = cfg.fps,
            max_pixels = cfg.max_pixels,
            area = ?cfg.area.map(|a| (a.x, a.y, a.w, a.h)),
            screens = ?extras.screens.map(|s| (s.count, s.main_width, s.main_height)),
            sound,
            "recording started"
        );
        cargoframe_voice::recording_runs(true);
        *slot = Slot::Running(Box::new(Active {
            recorder,
            found,
            choice,
            work: work.to_path_buf(),
            keep_secs: cfg.window.as_secs(),
            began: Instant::now(),
        }));
        Ok(Started { sound, notes })
    }

    /// Where the recording stands. Also notices a recorder that has stopped by itself, and stops
    /// one that has run past the limit for a recording started by hand.
    pub fn view(&self) -> RecordingView {
        let mut slot = self.lock();
        let (progress, elapsed) = match &mut *slot {
            Slot::Idle { failure: None } => return RecordingView::Idle,
            Slot::Idle {
                failure: Some(message),
            } => {
                return RecordingView::Failed {
                    message: message.clone(),
                }
            }
            Slot::Finishing => return RecordingView::Finishing,
            Slot::Running(a) => (a.recorder.poll(), a.recorder.elapsed()),
        };
        let message = match progress {
            Ok(p) if elapsed <= MANUAL_LIMIT || self.started_by_trigger() => {
                let Slot::Running(a) = &*slot else {
                    return RecordingView::Idle;
                };
                return RecordingView::Recording {
                    elapsed_ms: u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX),
                    buffered_ms: p.buffered_ms,
                    squeezed: p.squeezed,
                    keep_secs: a.keep_secs,
                };
            }
            Ok(_) => t("The recording was stopped after 10 minutes. Start it again to go on.")
                .to_string(),
            Err(e) => e.to_string(),
        };
        // it is over: throw it away and remember why
        let advice = match std::mem::replace(&mut *slot, Slot::Idle { failure: None }) {
            Slot::Running(a) => {
                let advice = hint(&a.choice);
                a.recorder.cancel();
                let _ = std::fs::remove_dir_all(a.work.join("ring"));
                cargoframe_voice::recording_runs(false);
                advice
            }
            _ => "",
        };
        let message = format!("{message}{advice}");
        *slot = Slot::Idle {
            failure: Some(message.clone()),
        };
        RecordingView::Failed { message }
    }

    /// Stop, join the pieces into a clip and read it back. If the recording had ended by itself,
    /// this says why.
    pub fn stop(&self) -> Trial {
        let active = {
            let mut slot = self.lock();
            match std::mem::replace(&mut *slot, Slot::Finishing) {
                Slot::Running(a) => a,
                Slot::Idle { failure } => {
                    *slot = Slot::Idle { failure: None };
                    return Trial::failed(
                        failure.unwrap_or_else(|| t("No recording is running.").into()),
                        None,
                    );
                }
                Slot::Finishing => {
                    return Trial::failed(t("The recording is already being finished."), None)
                }
            }
        };
        let trial = finish(*active);
        *self.lock() = Slot::Idle { failure: None };
        cargoframe_voice::recording_runs(false);
        trial
    }

    /// Stop and throw away whatever is running (CargoFrame is closing).
    pub fn cancel(&self) {
        if let Slot::Running(a) = std::mem::replace(&mut *self.lock(), Slot::Idle { failure: None })
        {
            let work = a.work.clone();
            a.recorder.cancel();
            let _ = std::fs::remove_dir_all(work.join("ring"));
        }
        cargoframe_voice::recording_runs(false);
    }

    /// Record for `seconds` and report. The whole recording is kept (the window is a little
    /// longer than the test), so the clip is as long as the test.
    pub fn trial(
        &self,
        video: &Video,
        os: Os,
        session: &Session,
        work: &Path,
        seconds: u64,
    ) -> Trial {
        match self.start(video, os, session, work, trial_window(seconds)) {
            Ok(()) => self.run_for(seconds),
            Err(e) => Trial::failed(e, None),
        }
    }

    pub(super) fn run_for(&self, seconds: u64) -> Trial {
        let began = Instant::now();
        while began.elapsed() < Duration::from_secs(seconds) {
            if matches!(self.view(), RecordingView::Failed { .. }) {
                // say why, once
                return self.stop();
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        self.stop()
    }
}

pub(super) fn trial_window(seconds: u64) -> u32 {
    u32::try_from(seconds).unwrap_or(5).max(2) + 5
}

/// Stop the recorder, join the pieces and read the clip back.
fn finish(active: Active) -> Trial {
    let Active {
        recorder,
        found,
        choice,
        work,
        keep_secs,
        began,
    } = active;
    let fail = |m: String| {
        tracing::warn!(
            capture = capture_name(choice.capture),
            encoder = encoder_name(choice.encoder),
            "recording failed: {m}"
        );
        Trial::failed(format!("{m}{}", hint(&choice)), Some(&choice))
    };
    let ring = work.join("ring");
    let ran = recorder.elapsed();
    let segments = match recorder.stop(Duration::from_secs(10)) {
        Ok(s) => s,
        Err(e) => {
            let _ = std::fs::remove_dir_all(&ring);
            return fail(e.to_string());
        }
    };
    let clip = work.join(TRIAL_CLIP);
    let joined = recorder::assemble(&found.ffmpeg, &segments, &work, &clip, &|| false);
    drop(segments);
    let _ = std::fs::remove_dir_all(&ring);
    if let Err(e) = joined {
        return fail(e.to_string());
    }
    let info = match probe(&found.ffprobe, &clip) {
        Ok(i) => i,
        Err(e) => return fail(tf("The clip could not be read back: {e}", &[("e", &e)])),
    };
    let bytes = std::fs::metadata(&clip).map(|m| m.len()).unwrap_or(0);
    let took_ms = u64::try_from(began.elapsed().as_millis()).unwrap_or(u64::MAX);
    tracing::info!(
        duration_ms = info.duration_ms,
        width = info.width,
        height = info.height,
        bytes,
        ran_ms = u64::try_from(ran.as_millis()).unwrap_or(u64::MAX),
        "recording stopped"
    );
    let mut message = format!(
        "Recorded {:.1} s at {}×{} with {} and {}.",
        info.duration_ms as f64 / 1000.0,
        info.width,
        info.height,
        capture_name(choice.capture),
        encoder_name(choice.encoder),
    );
    if u64::try_from(ran.as_millis()).unwrap_or(u64::MAX) > info.duration_ms + 2_500 {
        message.push_str(&format!(
            " The recording ran for {:.0} s and only the last {} s are kept, as they will be in a real recording.",
            ran.as_secs_f64(),
            keep_secs
        ));
    }
    message.push_str(" Open the clip to check that it shows your screen.");
    Trial {
        ok: true,
        message,
        capture: Some(choice.capture),
        encoder: Some(choice.encoder),
        width: info.width,
        height: info.height,
        clip_ms: info.duration_ms,
        clip_bytes: bytes,
        clip_audio: info.has_audio,
        took_ms,
        clip: Some(clip.display().to_string()),
        behind_ms: 0,
    }
}

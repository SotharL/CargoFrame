//! Starting ffmpeg: the sound, the Wayland picture, the recorder's settings, the tools' view and the test recording's result.

use super::*;

/// A wish after the computer has been asked what it has.
#[derive(Debug, Clone, Default)]
pub struct Extras {
    pub area: Option<Area>,
    pub sources: Vec<AudioSource>,
    /// How long to wait to hear that ffmpeg could not open a sound device.
    pub patience: Duration,
    /// How a sound CargoFrame listens to itself is opened. `None` is the real one (the Windows
    /// sound system); a test gives a stand-in.
    pub listen: Option<Listen>,
    /// The most it may run, in seconds; `None` is the recorder's own limit (an hour).
    pub max_run_secs: Option<u32>,
    /// The screens (Windows), to know what the graphics-card capture can see.
    pub screens: Option<cargoframe_capture::Screens>,
}

/// Open a sound CargoFrame listens to itself: the computer's (`None`), or one program's.
pub type Listen = fn(Option<u32>) -> Result<Feed, String>;

pub(super) fn listen_to_the_computer(program: Option<u32>) -> Result<Feed, String> {
    Feed::open(move || cargoframe_video::loopback::open(program))
}

/// The microphone, shared with typing by voice (#204): the recording is one more listener of
/// the microphone CargoFrame has open, so turning typing by voice on or off changes nothing in
/// it, and neither takes the microphone from the other.
pub(super) fn listen_to_the_microphone(device: String) -> Result<Feed, String> {
    Feed::open(move || {
        let tap = cargoframe_voice::tap(&device).map_err(|e| e.to_string())?;
        Ok(Box::new(Shared {
            tap,
            started: false,
        }) as Box<dyn cargoframe_video::pcm::PcmSource>)
    })
}

/// A listener of the shared microphone, as the recording's sound feed reads it.
struct Shared {
    tap: cargoframe_voice::Tap,
    /// ffmpeg has asked for the sound: what the microphone heard before is not part of it.
    started: bool,
}

impl cargoframe_video::pcm::PcmSource for Shared {
    fn format(&self) -> cargoframe_video::pcm::PcmFormat {
        cargoframe_video::pcm::PcmFormat {
            rate: self.tap.rate(),
            channels: 1,
        }
    }

    fn read(&mut self, out: &mut Vec<u8>, wait: Duration) -> Result<(), String> {
        // the microphone was open while ffmpeg started (a second or so); that sound would go
        // first and put every word that late over the picture (#205)
        if !self.started {
            self.started = true;
            while self.tap.recv_timeout(Duration::ZERO).is_ok() {}
        }
        match self.tap.recv_timeout(wait) {
            Ok(chunk) => {
                for s in chunk {
                    out.extend_from_slice(&s.to_le_bytes());
                }
                // what came in the meantime too, so the feed keeps up
                while let Ok(more) = self.tap.recv_timeout(Duration::ZERO) {
                    for s in more {
                        out.extend_from_slice(&s.to_le_bytes());
                    }
                }
                Ok(())
            }
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => Ok(()),
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                Err("the microphone stopped".into())
            }
        }
    }
}

/// Make ffmpeg inputs of the sounds. The ones CargoFrame listens to itself are opened and come
/// back as their feeds, to be kept as long as the recording runs; one that cannot be opened is
/// left out and said, so the picture (and any other sound) still gets recorded.
pub(super) fn open_sounds(
    sources: &[AudioSource],
    listen: Listen,
    notes: &mut Vec<String>,
) -> (Vec<AudioSource>, Vec<Feed>) {
    let mut inputs = Vec::new();
    let mut feeds = Vec::new();
    for source in sources {
        if source.backend == AudioBackend::Microphone {
            match listen_to_the_microphone(source.device.clone()) {
                Ok(feed) => {
                    let format = feed.format();
                    inputs.push(AudioSource {
                        backend: AudioBackend::Pcm {
                            port: feed.port(),
                            rate: format.rate,
                            channels: format.channels,
                        },
                        device: source.device.clone(),
                    });
                    feeds.push(feed);
                }
                Err(why) => notes.push(tf(
                    "The microphone could not be recorded ({why}), so this recording has none of it.",
                    &[("why", &why)],
                )),
            }
            continue;
        }
        let AudioBackend::Loopback { program } = source.backend else {
            inputs.push(source.clone());
            continue;
        };
        match listen(program) {
            Ok(feed) => {
                let format = feed.format();
                inputs.push(AudioSource {
                    backend: AudioBackend::Pcm {
                        port: feed.port(),
                        rate: format.rate,
                        channels: format.channels,
                    },
                    device: source.device.clone(),
                });
                feeds.push(feed);
            }
            Err(why) => notes.push(if program.is_some() {
                tf(
                    "The sound of the program in focus could not be recorded ({why}), so this recording has none of it.",
                    &[("why", &why)],
                )
            } else {
                tf(
                    "The sound of the computer could not be recorded ({why}), so this recording has none of it.",
                    &[("why", &why)],
                )
            }),
        }
    }
    (inputs, feeds)
}

/// Where the desktop's "remember this screen" answer is kept, beside the recording's folder.
#[cfg(target_os = "linux")]
fn screen_sharing_token(work: &Path) -> PathBuf {
    work.parent().unwrap_or(work).join("screen-sharing.token")
}

/// Ask the desktop to share a screen (it may ask the person which, the first time) and start
/// GStreamer reading it. The window to record, if any, becomes a part of that screen.
#[cfg(target_os = "linux")]
pub(super) fn open_wayland_picture(
    found: &Found,
    fps: u32,
    area: Option<Area>,
    max_height: Option<u32>,
    work: &Path,
    notes: &mut Vec<String>,
) -> Result<
    (
        cargoframe_video::screenfeed::PictureFeed,
        Option<cargoframe_video::recorder::Part>,
    ),
    String,
> {
    use cargoframe_capture::screencast::ScreenCast;
    use cargoframe_capture::CaptureError;
    let gst = found
        .gstreamer
        .clone()
        .ok_or_else(|| WAYLAND_RECORDING_NEEDS.to_string())?;
    let token_file = screen_sharing_token(work);
    let token = std::fs::read_to_string(&token_file).ok();
    let cast = ScreenCast::start(token.as_deref().map(str::trim)).map_err(|e| match e {
        CaptureError::Refused => {
            cargoframe_i18n::t("The screen was not shared, so nothing was recorded.").to_string()
        }
        other => tf(
            "The desktop did not share the screen: {other}",
            &[("other", &other)],
        ),
    })?;
    if let Some(t) = &cast.restore_token {
        let _ = std::fs::write(&token_file, t);
    }
    let part = match (area, cast.stream.position, cast.stream.size) {
        (Some(a), Some((x, y)), Some((w, h))) => {
            let part = cargoframe_video::recorder::Part::of(a, Area { x, y, w, h });
            if part.is_none() {
                notes.push(t("The window in focus is not on the shared screen, so the whole screen is recorded.").into());
            }
            part
        }
        (Some(_), _, _) => {
            notes.push(t("The desktop did not say where the shared screen is, so the whole screen is recorded.").into());
            None
        }
        _ => None,
    };
    // A whole screen larger than the clip is made smaller by GStreamer already, so a quarter of
    // the bytes (or less) go to ffmpeg. A part of it is cut by ffmpeg, at full size.
    let height = match (part, cast.stream.size, max_height) {
        (None, Some((_, h)), Some(max)) if h > max => Some(max),
        _ => None,
    };
    let args = cargoframe_video::screenfeed::pipewire_args(cast.stream.node, fps, height);
    let feed = cargoframe_video::screenfeed::PictureFeed::open(gst, args, Box::new(cast))?;
    Ok((feed, part))
}

#[cfg(not(target_os = "linux"))]
pub(super) fn open_wayland_picture(
    _found: &Found,
    _fps: u32,
    _area: Option<Area>,
    _max_height: Option<u32>,
    _work: &Path,
    _notes: &mut Vec<String>,
) -> Result<
    (
        cargoframe_video::screenfeed::PictureFeed,
        Option<cargoframe_video::recorder::Part>,
    ),
    String,
> {
    Err(t("Wayland screen sharing only works on Linux.").into())
}

/// How a recording began: whether it has sound, and what the person should be told about what
/// was left out.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Started {
    pub sound: bool,
    pub notes: Vec<String>,
}

/// The recorder's own settings for a choice.
pub fn recorder_config(
    found: &Found,
    choice: &Choice,
    video: &Video,
    session: &Session,
    dir: &Path,
) -> Config {
    let capture = match choice.capture {
        VideoCapture::Gdigrab => Capture::Gdigrab,
        VideoCapture::Ddagrab => Capture::Ddagrab { output: 0 },
        // the port is known once the screen-sharing stream is open (see `start_with_extras`)
        VideoCapture::Wayland => Capture::Feed {
            port: 0,
            part: None,
        },
        // Auto never reaches here; X11 takes the whole screen
        _ => Capture::X11 {
            display: session.display.clone().unwrap_or_else(|| ":0".into()),
            size: None,
        },
    };
    let mut cfg = Config::new(found.ffmpeg.clone(), capture, dir.to_path_buf());
    cfg.encoder = encoder_of(choice.encoder);
    cfg.fps = video.fps.clamp(recorder::MIN_FPS, recorder::MAX_FPS);
    cfg.window = Window::seconds(video.window_secs);
    cfg.max_height = (video.max_height != 0).then_some(video.max_height);
    cfg
}

/// What the settings window shows after "Test ffmpeg".
pub fn tools_view(video: &Video, os: Os, session: &Session) -> ToolsView {
    let found = match find(video, program_beside_app().as_deref()) {
        Ok(f) => f,
        Err(problem) => {
            return ToolsView {
                found: false,
                ffmpeg: None,
                version: None,
                encoders: vec![],
                captures: vec![],
                auto_capture: None,
                auto_encoder: None,
                os: os.name(),
                problem: Some(problem),
            }
        }
    };
    let auto = choose(
        &Video {
            capture: VideoCapture::Auto,
            encoder: VideoEncoder::Auto,
            ..video.clone()
        },
        &found,
        os,
        session,
    );
    let (auto_capture, auto_encoder, problem) = match auto {
        Ok(c) => (Some(c.capture), Some(c.encoder), None),
        Err(p) => (None, None, Some(p)),
    };
    ToolsView {
        found: true,
        ffmpeg: Some(found.ffmpeg.display().to_string()),
        version: Some(found.version),
        encoders: found.encoders,
        captures: found.captures,
        auto_capture,
        auto_encoder,
        os: os.name(),
        problem,
    }
}

/// How the test recording went.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Trial {
    pub ok: bool,
    /// One or two sentences for the person.
    pub message: String,
    pub capture: Option<VideoCapture>,
    pub encoder: Option<VideoEncoder>,
    pub width: u32,
    pub height: u32,
    pub clip_ms: u64,
    pub clip_bytes: u64,
    /// The clip has a sound track.
    pub clip_audio: bool,
    /// Wall time from start to finished clip.
    pub took_ms: u64,
    /// Where the clip is, to open and watch.
    pub clip: Option<String>,
    /// How far the end of the clip is behind the moment it was asked for: a continuous
    /// recording hands out only the pieces it has finished.
    #[serde(skip)]
    pub behind_ms: u64,
}

impl Trial {
    pub(super) fn failed(message: impl Into<String>, choice: Option<&Choice>) -> Self {
        Self {
            ok: false,
            message: message.into(),
            capture: choice.map(|c| c.capture),
            encoder: choice.map(|c| c.encoder),
            width: 0,
            height: 0,
            clip_ms: 0,
            clip_bytes: 0,
            clip_audio: false,
            took_ms: 0,
            clip: None,
            behind_ms: 0,
        }
    }
}

/// Words to add to a failure, from what was being tried.
pub(super) fn hint(choice: &Choice) -> &'static str {
    match (choice.capture, choice.encoder) {
        (_, e) if e != VideoEncoder::Software && e != VideoEncoder::Auto => {
            t(" Hardware encoders need the matching graphics card and driver: choose Software to carry on.")
        }
        (VideoCapture::Ddagrab, _) => {
            t(" Desktop Duplication does not work on every PC (remote sessions and some virtual machines): try GDI.")
        }
        _ => "",
    }
}

/// Can the graphics-card capture (main screen only) take what is recorded? A part must lie on
/// the main screen; the whole desktop must be one screen, unless the person chose this capture.
pub(super) fn dda_sees(
    area: Option<Area>,
    screens: Option<cargoframe_capture::Screens>,
    chosen: bool,
) -> bool {
    match (area, screens) {
        (Some(a), Some(s)) => {
            a.x >= 0
                && a.y >= 0
                && a.x as i64 + a.w as i64 <= s.main_width as i64
                && a.y as i64 + a.h as i64 <= s.main_height as i64
        }
        (Some(_), None) => false,
        (None, Some(s)) => s.count <= 1 || chosen,
        (None, None) => true,
    }
}

/// What ffmpeg gave up on at once, from what it said.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Failed {
    Capture,
    Encoder,
    Sound,
}

pub(super) fn early_failure_of(said: &str, sound: bool, capture: bool, encoder: bool) -> Failed {
    let s = said.to_ascii_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| s.contains(w));
    if capture && has(&["ddagrab", "dxgi", "d3d11", "duplicat"]) {
        Failed::Capture
    } else if encoder && has(&["nvenc", "qsv", "amf", "vaapi", "encoder", "cuda", "mfx"]) {
        Failed::Encoder
    } else if sound {
        Failed::Sound
    } else if capture {
        Failed::Capture
    } else {
        Failed::Encoder
    }
}

#[cfg(test)]
mod shared_microphone_tests {
    use super::*;
    use cargoframe_video::pcm::PcmSource;

    #[test]
    fn what_the_microphone_heard_before_ffmpeg_asked_is_left_out() {
        let (tx, rx) = std::sync::mpsc::channel();
        let mut source = Shared {
            tap: cargoframe_voice::Tap::from_channel(rx, 48_000),
            started: false,
        };
        assert_eq!(source.format().channels, 1);
        // a second heard while ffmpeg started
        tx.send(vec![0.25; 48_000]).unwrap();
        // then what is said once it reads
        let sender = tx.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(50));
            let _ = sender.send(vec![0.5; 480]);
        });
        let mut out = Vec::new();
        source.read(&mut out, Duration::from_secs(1)).unwrap();
        assert_eq!(out.len(), 480 * 4, "only what came after, as f32");
        assert_eq!(f32::from_le_bytes(out[..4].try_into().unwrap()), 0.5);
        // from then on nothing is dropped
        tx.send(vec![0.1; 10]).unwrap();
        tx.send(vec![0.2; 10]).unwrap();
        out.clear();
        source.read(&mut out, Duration::from_secs(1)).unwrap();
        assert_eq!(out.len(), 20 * 4);
    }
}

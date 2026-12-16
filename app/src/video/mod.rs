//! Settings, Video: finding ffmpeg, choosing how the screen is captured and compressed, and a
//! short test recording the person can run on their own PC.
//!
//! "Auto" takes what costs the program being recorded the least and works on this PC: on
//! Windows the graphics card's copy of the main screen (Desktop Duplication), GDI for the rest;
//! x11grab on an X11 desktop and the portal's stream on Wayland; a hardware encoder that encoded
//! a test picture, software (x264) otherwise. What ffmpeg refuses at once is swapped for GDI and
//! software as the recording starts, and the test recording tells the person how it went.

use cargoframe_config::{Video, VideoCapture, VideoEncoder};
use cargoframe_i18n::{t, tf};
use cargoframe_layout::{BlockKind, DesktopSound, Layout, VideoAudio, VideoSubject};
use cargoframe_video::pcm::Feed;
use cargoframe_video::recorder::{
    self, Area, AudioBackend, AudioSource, Capture, Config, Encoder, Recorder, X264Preset,
};
use cargoframe_video::{ask, locate_in, plan, probe, run, Crop, Edit, Overlay, Window};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

mod choice;
mod edit;
mod recording;
mod start;

pub use choice::*;
pub use edit::*;
pub use recording::*;
pub use start::*;

/// How long a recording with sound waits to hear that ffmpeg could not open a sound device. With
/// a sound system running, a device that is not there is refused at once; a sound system that is
/// not running is looked for beforehand (see `audio::pulse_running`), because that takes seconds
/// to be refused.
const SOUND_PATIENCE: Duration = Duration::from_millis(600);

/// How long the test recording runs.
pub const TRIAL_SECONDS: u64 = 5;
/// The name of the test clip, kept in `video-test/` until the next test replaces it.
pub const TRIAL_CLIP: &str = "test-clip.mp4";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Os {
    Windows,
    Linux,
    Other,
}

impl Os {
    pub fn current() -> Self {
        if cfg!(windows) {
            Self::Windows
        } else if cfg!(target_os = "linux") {
            Self::Linux
        } else {
            Self::Other
        }
    }

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Windows => "windows",
            Self::Linux => "linux",
            Self::Other => "other",
        }
    }
}

/// What the desktop session looks like, for the Linux capture.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Session {
    pub wayland: bool,
    pub display: Option<String>,
}

impl Session {
    pub fn current() -> Self {
        let var = |k: &str| std::env::var(k).ok().filter(|v| !v.trim().is_empty());
        Self {
            wayland: crate::desktop_keys::wayland(),
            display: var("DISPLAY"),
        }
    }
}

/// What this ffmpeg can do, read from its own lists.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Found {
    pub ffmpeg: PathBuf,
    pub ffprobe: PathBuf,
    pub version: String,
    pub encoders: Vec<VideoEncoder>,
    pub captures: Vec<VideoCapture>,
    /// GStreamer with its PipeWire plugin, which reads a Wayland desktop's screen.
    pub gstreamer: Option<PathBuf>,
    /// The hardware encoders that encoded a test picture on this computer, best first.
    pub fast: Vec<VideoEncoder>,
}

/// Where the settings window is told things stand.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ToolsView {
    pub found: bool,
    pub ffmpeg: Option<String>,
    pub version: Option<String>,
    pub encoders: Vec<VideoEncoder>,
    pub captures: Vec<VideoCapture>,
    /// What "Auto" would use, in the same words as the choices.
    pub auto_capture: Option<VideoCapture>,
    pub auto_encoder: Option<VideoEncoder>,
    pub os: &'static str,
    /// Why nothing can be recorded, in words.
    pub problem: Option<String>,
}

/// The folders to look in: the one the person named (a folder, or the ffmpeg program itself),
/// else the one next to CargoFrame, else the search path.
pub fn search_dirs(setting: Option<&str>, beside_app: Option<&Path>) -> (Vec<PathBuf>, bool) {
    if let Some(s) = setting.map(str::trim).filter(|s| !s.is_empty()) {
        let p = PathBuf::from(s);
        let dir = if p.is_file() {
            p.parent().map(Path::to_path_buf).unwrap_or(p)
        } else {
            p
        };
        // a place the person chose is the only place looked in
        return (vec![dir], true);
    }
    (
        beside_app.map(Path::to_path_buf).into_iter().collect(),
        false,
    )
}

/// Where CargoFrame puts the ffmpeg it downloads (System page): looked in first, unless the
/// person chose a folder under Recording.
static OWN_FFMPEG: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

pub fn set_own_ffmpeg_dir(dir: PathBuf) {
    let _ = OWN_FFMPEG.set(dir);
}

pub fn program_beside_app() -> Option<PathBuf> {
    std::env::current_exe()
        .ok()
        .and_then(|e| e.parent().map(Path::to_path_buf))
}

/// Find ffmpeg and ffprobe and ask ffmpeg what it can do.
pub fn find(setting: &Video, beside_app: Option<&Path>) -> Result<Found, String> {
    let (mut dirs, chosen) = search_dirs(setting.ffmpeg.as_deref(), beside_app);
    if !chosen {
        // the one CargoFrame downloaded, first: it is there because it is the newest
        if let Some(own) = OWN_FFMPEG.get().filter(|d| d.is_dir()) {
            dirs.insert(0, own.clone());
        }
        // where winget leaves ffmpeg: a program that was already running does not have it on its
        // search path yet
        dirs.extend(crate::setup::winget_links());
    }
    let locate = |name: &str| -> Option<PathBuf> {
        if chosen {
            locate_in(name, &dirs)
        } else {
            cargoframe_video::locate(name, &dirs)
        }
    };
    let place = || {
        dirs.first()
            .map(|d| d.display().to_string())
            .unwrap_or_default()
    };
    let Some(ffmpeg) = locate("ffmpeg") else {
        return Err(if chosen {
            tf("ffmpeg was not found in {place}.", &[("place", &place())])
        } else {
            t("ffmpeg was not found. Download it from Settings, System, or choose the folder it is in under Recording.").into()
        });
    };
    let Some(ffprobe) = locate("ffprobe") else {
        return Err(tf(
            "ffprobe was not found next to ffmpeg ({folder}). It comes in the same download.",
            &[(
                "folder",
                &ffmpeg
                    .parent()
                    .map(|p| p.display().to_string())
                    .unwrap_or_default(),
            )],
        ));
    };
    let known = abilities(&ffmpeg)?;
    let mut captures = known.captures;
    let gstreamer = wayland_reader();
    if gstreamer.is_some() {
        captures.push(VideoCapture::Wayland);
    }
    Ok(Found {
        ffmpeg,
        ffprobe,
        version: known.version,
        encoders: known.encoders,
        captures,
        gstreamer,
        fast: known.fast,
    })
}

/// What one ffmpeg can do. Asking takes several runs of it (and a test picture for each
/// hardware encoder), so the answer is kept for as long as the program file is the same.
#[derive(Debug, Clone)]
struct Abilities {
    version: String,
    encoders: Vec<VideoEncoder>,
    captures: Vec<VideoCapture>,
    fast: Vec<VideoEncoder>,
}

type Known = (PathBuf, Option<std::time::SystemTime>, Abilities);
static KNOWN: Mutex<Vec<Known>> = Mutex::new(Vec::new());

fn changed(ffmpeg: &Path) -> Option<std::time::SystemTime> {
    std::fs::metadata(ffmpeg).and_then(|m| m.modified()).ok()
}

fn abilities(ffmpeg: &Path) -> Result<Abilities, String> {
    let stamp = changed(ffmpeg);
    let kept = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, _, a)) = kept.iter().find(|(p, at, _)| p == ffmpeg && *at == stamp) {
        return Ok(a.clone());
    }
    drop(kept);
    let version = ask(ffmpeg, &["-hide_banner", "-version"])
        .map_err(|e| tf("ffmpeg would not start: {e}", &[("e", &e)]))?;
    let encoders = ask(ffmpeg, &["-hide_banner", "-encoders"])
        .map_err(|e| tf("ffmpeg would not list its encoders: {e}", &[("e", &e)]))?;
    // old builds may not know the lists; no devices or filters just means fewer choices
    let devices = ask(ffmpeg, &["-hide_banner", "-devices"]).unwrap_or_default();
    let filters = ask(ffmpeg, &["-hide_banner", "-filters"]).unwrap_or_default();
    let encoders = parse_encoders(&encoders);
    let found = Abilities {
        version: parse_version(&version),
        fast: fast_encoders(ffmpeg, &encoders, Os::current()),
        encoders,
        captures: parse_captures(&devices, &filters),
    };
    let mut kept = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    kept.retain(|(p, _, _)| p != ffmpeg);
    kept.push((ffmpeg.to_path_buf(), stamp, found.clone()));
    Ok(found)
}

/// The hardware encoders of this build that work on this computer, best first. Each is tried
/// on a small test picture: a build lists them whatever graphics card there is.
fn fast_encoders(ffmpeg: &Path, listed: &[VideoEncoder], os: Os) -> Vec<VideoEncoder> {
    let tried: &[VideoEncoder] = match os {
        Os::Windows => &[VideoEncoder::Nvenc, VideoEncoder::Qsv, VideoEncoder::Amf],
        Os::Linux if Path::new(VAAPI_DEVICE).exists() => &[VideoEncoder::Vaapi],
        _ => &[],
    };
    tried
        .iter()
        .copied()
        .filter(|e| listed.contains(e))
        .filter(|e| encoder_of(*e).works(ffmpeg))
        .collect()
}

/// A hardware encoder failed after all: next time, software (until ffmpeg changes, or the
/// next start of CargoFrame).
fn forget_fast(ffmpeg: &Path) {
    let mut kept = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    for (p, _, a) in kept.iter_mut() {
        if p == ffmpeg {
            a.fast.clear();
        }
    }
}

/// Ask ffmpeg what it can do now, so the first recording starts at once. Run in the
/// background after CargoFrame starts.
pub fn learn_in_background(video: Video) {
    let _ = std::thread::Builder::new()
        .name("ffmpeg-abilities".into())
        .spawn(move || {
            std::thread::sleep(Duration::from_secs(20));
            let _ = find(&video, program_beside_app().as_deref());
        });
}

const VAAPI_DEVICE: &str = "/dev/dri/renderD128";

fn encoder_of(e: VideoEncoder) -> Encoder {
    match e {
        VideoEncoder::Nvenc => Encoder::Nvenc,
        VideoEncoder::Qsv => Encoder::Qsv,
        VideoEncoder::Amf => Encoder::Amf,
        VideoEncoder::MediaFoundation => Encoder::MediaFoundation,
        VideoEncoder::Vaapi => Encoder::Vaapi {
            device: PathBuf::from(VAAPI_DEVICE),
        },
        _ => Encoder::X264 {
            preset: X264Preset::Ultrafast,
        },
    }
}

/// `gst-launch-1.0`, when GStreamer can read PipeWire here (`pipewiresrc`).
pub fn wayland_reader() -> Option<PathBuf> {
    // it starts gst-inspect: looked for only on Wayland, the one desktop that records through
    // it, and kept once found (until then, a plugin installed meanwhile is still seen)
    static FOUND: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    if let Some(found) = FOUND.get() {
        return Some(found.clone());
    }
    if !Session::current().wayland {
        return None;
    }
    let found = look_for_wayland_reader()?;
    Some(FOUND.get_or_init(|| found).clone())
}

fn look_for_wayland_reader() -> Option<PathBuf> {
    #[cfg(target_os = "linux")]
    {
        let launch = cargoframe_capture::wayland::find_program("gst-launch-1.0")?;
        let inspect = launch.with_file_name("gst-inspect-1.0");
        let has_plugin = std::process::Command::new(inspect)
            .args(["--exists", "pipewiresrc"])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .is_ok_and(|s| s.success());
        has_plugin.then_some(launch)
    }
    #[cfg(not(target_os = "linux"))]
    {
        None
    }
}

/// What to install to record a Wayland desktop.
pub const WAYLAND_RECORDING_NEEDS: &str = cargoframe_i18n::msg!("Recording a Wayland desktop needs GStreamer with its PipeWire plugin: install gstreamer1.0-tools and gstreamer1.0-pipewire (Ubuntu, Debian), gstreamer1-plugins-base-tools and pipewire-gstreamer (Fedora), or gstreamer and gst-plugin-pipewire (Arch).");

/// "ffmpeg version 7.1-full_build ..." -> "7.1-full_build"
pub fn parse_version(text: &str) -> String {
    text.lines()
        .find_map(|l| l.trim().strip_prefix("ffmpeg version "))
        .map(|v| v.split_whitespace().next().unwrap_or(v).to_string())
        .unwrap_or_else(|| t("unknown version").into())
}

/// Which H.264 encoders `ffmpeg -encoders` lists. Listed does not mean usable on this PC.
pub fn parse_encoders(text: &str) -> Vec<VideoEncoder> {
    let names = [
        ("libx264", VideoEncoder::Software),
        ("h264_nvenc", VideoEncoder::Nvenc),
        ("h264_qsv", VideoEncoder::Qsv),
        ("h264_amf", VideoEncoder::Amf),
        ("h264_mf", VideoEncoder::MediaFoundation),
        ("h264_vaapi", VideoEncoder::Vaapi),
    ];
    let listed: Vec<&str> = text
        .lines()
        // the flags column ("V....D") comes first, then the name
        .filter_map(|l| l.split_whitespace().nth(1))
        .collect();
    names
        .iter()
        .filter(|(n, _)| listed.contains(n))
        .map(|(_, e)| *e)
        .collect()
}

/// Which screen captures this ffmpeg has: devices come from `-devices`, `ddagrab` is a filter.
pub fn parse_captures(devices: &str, filters: &str) -> Vec<VideoCapture> {
    let second = |text: &str, name: &str| {
        text.lines()
            .any(|l| l.split_whitespace().nth(1) == Some(name))
    };
    let mut found = Vec::new();
    if second(devices, "gdigrab") {
        found.push(VideoCapture::Gdigrab);
    }
    if second(filters, "ddagrab") {
        found.push(VideoCapture::Ddagrab);
    }
    if second(devices, "x11grab") {
        found.push(VideoCapture::X11);
    }
    found
}

#[cfg(test)]
#[path = "../video_tests.rs"]
mod tests;

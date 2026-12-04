//! Which capture and encoder a recording uses, and what a layout asks of it.

use super::*;

/// What will actually be used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    pub capture: VideoCapture,
    pub encoder: VideoEncoder,
}

/// Turn the settings ("Auto" included) into a capture and an encoder this ffmpeg has, or say
/// in words why not.
pub fn choose(setting: &Video, found: &Found, os: Os, session: &Session) -> Result<Choice, String> {
    let capture = match setting.capture {
        VideoCapture::Auto => match os {
            // the graphics card's copy of the screen costs little; GDI copies it slowly through
            // the processor, and is what is left when the other is not there
            Os::Windows => [VideoCapture::Ddagrab, VideoCapture::Gdigrab]
                .into_iter()
                .find(|c| found.captures.contains(c))
                .ok_or(t("This ffmpeg cannot capture the Windows screen (it has neither gdigrab nor ddagrab). Download a full build from Settings, System."))?,
            Os::Linux => {
                if session.wayland {
                    if !found.captures.contains(&VideoCapture::Wayland) {
                        return Err(WAYLAND_RECORDING_NEEDS.into());
                    }
                    return Ok(Choice {
                        capture: VideoCapture::Wayland,
                        encoder: choose_encoder(setting, found)?,
                    });
                }
                if !found.captures.contains(&VideoCapture::X11) {
                    return Err(t("This ffmpeg cannot capture an X11 screen (no x11grab).").into());
                }
                VideoCapture::X11
            }
            Os::Other => return Err(t("Recording is not supported on this system yet.").into()),
        },
        explicit => {
            if !found.captures.contains(&explicit) {
                return Err(tf("This ffmpeg does not have the {value} capture.", &[("value", &capture_name(explicit))]));
            }
            if explicit == VideoCapture::X11 && session.wayland {
                return Err(t("This desktop runs Wayland: X11 capture would only see old-style windows. Choose Automatic or Wayland screen sharing in Settings, Recording.").into());
            }
            if explicit == VideoCapture::Wayland && !session.wayland {
                return Err(t("Wayland screen sharing only works in a Wayland session.").into());
            }
            explicit
        }
    };
    Ok(Choice {
        capture,
        encoder: choose_encoder(setting, found)?,
    })
}

fn choose_encoder(setting: &Video, found: &Found) -> Result<VideoEncoder, String> {
    Ok(match setting.encoder {
        // a graphics card that encodes (tried beforehand) leaves the processor to the program
        // being recorded
        VideoEncoder::Auto if !found.fast.is_empty() => found.fast[0],
        VideoEncoder::Auto => {
            // software works everywhere; a build without it falls back to what it has
            [
                VideoEncoder::Software,
                VideoEncoder::Nvenc,
                VideoEncoder::Qsv,
                VideoEncoder::Amf,
                VideoEncoder::MediaFoundation,
                VideoEncoder::Vaapi,
            ]
            .into_iter()
            .find(|e| found.encoders.contains(e))
            .ok_or(t(
                "This ffmpeg has no H.264 encoder. Download a full build from Settings, System.",
            ))?
        }
        explicit => {
            if !found.encoders.contains(&explicit) {
                return Err(tf(
                    "This ffmpeg does not have the {value} encoder.",
                    &[("value", &encoder_name(explicit))],
                ));
            }
            explicit
        }
    })
}

pub fn capture_name(c: VideoCapture) -> &'static str {
    match c {
        VideoCapture::Auto => cargoframe_i18n::t("automatic"),
        VideoCapture::Gdigrab => "GDI",
        VideoCapture::Ddagrab => cargoframe_i18n::t("Desktop Duplication"),
        VideoCapture::X11 => "X11",
        VideoCapture::Wayland => cargoframe_i18n::t("Wayland screen sharing"),
    }
}

pub fn encoder_name(e: VideoEncoder) -> &'static str {
    match e {
        VideoEncoder::Auto => cargoframe_i18n::t("automatic"),
        VideoEncoder::Software => cargoframe_i18n::t("software (x264)"),
        VideoEncoder::Nvenc => "NVIDIA (NVENC)",
        VideoEncoder::Qsv => "Intel (Quick Sync)",
        VideoEncoder::Amf => "AMD (AMF)",
        VideoEncoder::MediaFoundation => cargoframe_i18n::t("Windows built-in"),
        VideoEncoder::Vaapi => "VAAPI",
    }
}

/// The settings must be sensible before they are stored or used.
pub fn validate(video: &Video) -> Result<(), String> {
    if !(Video::MIN_FPS..=Video::MAX_FPS).contains(&video.fps) {
        return Err(tf(
            "Frames per second must be between {MIN_FPS} and {MAX_FPS}",
            &[("MIN_FPS", &Video::MIN_FPS), ("MAX_FPS", &Video::MAX_FPS)],
        ));
    }
    if !(1..=Video::MAX_WINDOW_SECS).contains(&video.window_secs) {
        return Err(tf(
            "The length kept must be between 1 and {MAX_WINDOW_SECS} seconds",
            &[("MAX_WINDOW_SECS", &Video::MAX_WINDOW_SECS)],
        ));
    }
    if video.max_height != 0 && !(240..=4320).contains(&video.max_height) {
        return Err(t("The largest height must be 0 (no limit) or between 240 and 4320").into());
    }
    Ok(())
}

/// Tidy what the person typed.
pub fn normalized(mut video: Video) -> Video {
    video.ffmpeg = video
        .ffmpeg
        .map(|f| f.trim().trim_matches('"').trim().to_string())
        .filter(|f| !f.is_empty());
    video
}

/// What a layout's video block asks of one recording, as it is when the shortcut is pressed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Wish {
    /// Record only this part of the desktop (the window in focus). `None` is the whole screen.
    pub area: Option<Area>,
    /// The sounds, in the layout's words. `None` records no sound (a test recording has none).
    pub audio: Option<VideoAudio>,
    /// The program in focus (its process id), when the layout asks for that program's sound.
    pub program: Option<u32>,
    /// The window recorded (with `area`), to follow it if it is moved.
    pub window: Option<u64>,
    /// Show the keys pressed over the clip.
    pub keys: bool,
}

/// The window that has the focus when a shortcut is pressed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Focus {
    pub area: Area,
    /// The program it belongs to, when the system says.
    pub program: Option<u32>,
    /// The window itself (as `FocusedApp::window` names it), to follow it if it is moved.
    pub window: Option<u64>,
}

/// What the layout a video trigger opens asks the recording to be. `focused` says which window
/// is in focus, and is only asked when the layout needs it (the window to record, or the program
/// whose sound to record). The second part is what the person should be told about anything that
/// could not be done.
pub fn wish_for(
    layout: Option<&Layout>,
    focused: &dyn Fn() -> Option<Focus>,
) -> (Wish, Vec<String>) {
    let block = layout
        .and_then(|l| {
            l.blocks.iter().find_map(|b| match &b.kind {
                BlockKind::Video(v) => Some(v.clone()),
                _ => None,
            })
        })
        .unwrap_or_default();
    let mut notes = Vec::new();
    let wants_program = block.audio.desktop == cargoframe_layout::AudioChoice::Default
        && block.audio.desktop_from == DesktopSound::FocusedProgram;
    let wants_window = block.subject == VideoSubject::FocusedWindow;
    let focus = (wants_window || wants_program).then(focused).flatten();
    let area = match block.subject {
        VideoSubject::Screen => None,
        VideoSubject::FocusedWindow => match focus.map(|f| f.area) {
            Some(a) if a.even().is_some() => Some(a),
            Some(_) => {
                notes.push(t("The window in focus is too small to record, so the whole screen is recorded.").into());
                None
            }
            None => {
                notes.push(t("CargoFrame could not tell which window has the focus, so the whole screen is recorded.").into());
                None
            }
        },
    };
    (
        Wish {
            area,
            audio: Some(block.audio),
            program: focus.and_then(|f| f.program).filter(|_| wants_program),
            window: focus.and_then(|f| f.window).filter(|_| area.is_some()),
            keys: block.keys,
        },
        notes,
    )
}

//! Exporting the clip as the window edited it: trimmed, cropped, with its marks and texts.

use super::*;

/// What the person did to a recording in the CargoFrame window: kept from `start_ms` to `end_ms`
/// (`None` is to the end of the recording), and perhaps cropped to an area. Times are on the
/// recording's own timeline, the crop is in the recording's pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
pub struct ClipEdit {
    pub start_ms: u64,
    pub end_ms: Option<u64>,
    #[serde(default)]
    pub crop: Option<Crop>,
    /// A mark was drawn: lay the picture the window uploaded (see `set_clip_mark`) over the
    /// kept part, on the uncropped picture.
    #[serde(default)]
    pub mark: bool,
    /// The crop follows the recorded window as it was moved (the places the capture noted);
    /// off, it stays where `crop` is.
    #[serde(default)]
    pub follow: bool,
    /// Show the keys pressed, with their top-left corner here on the picture as it is sent
    /// (the pictures the window uploaded, see `set_clip_layer`).
    #[serde(default)]
    pub keys: Option<TextAt>,
    /// Show the time of each moment (the computer's clock), the same way.
    #[serde(default)]
    pub clock: Option<TextAt>,
}

/// Where a text laid over a sent clip goes (its top-left corner), in the clip's pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub struct TextAt {
    pub x: i32,
    pub y: i32,
}

/// What is laid over a clip besides the edit itself.
#[derive(Debug, Clone, Copy, Default)]
pub struct Layers<'a> {
    /// The mark the window drew, the size of the recording.
    pub mark: Option<&'a Path>,
    /// Where the crop goes, when it follows a window that was moved.
    pub follow: &'a [cargoframe_window::view::PlaceView],
    /// The texts laid over the sent picture: the concat list of each one's pictures (see
    /// `cargoframe_video::keys_list`), and where it goes.
    pub texts: &'a [(PathBuf, TextAt)],
}

impl ClipEdit {
    /// Nothing is cut and nothing is cropped: the recording is sent as it was recorded.
    pub fn changes_nothing(&self, duration_ms: u64) -> bool {
        self.crop.is_none()
            && !self.mark
            && self.keys.is_none()
            && self.clock.is_none()
            && self.start_ms == 0
            && match self.end_ms {
                None => true,
                Some(end) => end >= duration_ms,
            }
    }
}

/// Make `input` into what `edit` keeps and write it to `output` (replacing what is there).
/// Returns the new clip's length, size and weight. Used when a video capture is sent or saved.
pub fn edit_clip(
    video: &Video,
    input: &Path,
    output: &Path,
    edit: ClipEdit,
    layers: Layers<'_>,
) -> Result<Trial, String> {
    let found = find(video, program_beside_app().as_deref())?;
    let info = probe(&found.ffprobe, input)
        .map_err(|e| tf("The recording could not be read: {e}", &[("e", &e)]))?;
    // The encoder wants an even picture: round the crop to even numbers, inside the picture.
    let crop = edit.crop.map(|c| {
        let even = |n: u32| n & !1;
        let (x, y) = (even(c.x), even(c.y));
        Crop {
            x,
            y,
            w: even(c.w).min(info.width.saturating_sub(x) & !1),
            h: even(c.h).min(info.height.saturating_sub(y) & !1),
        }
    });
    // the mark is drawn the size of the picture, so it goes on the corner and shows all along
    let overlays = layers
        .mark
        .map(|image| Overlay {
            image: image.to_path_buf(),
            x: 0,
            y: 0,
            from_ms: edit.start_ms,
            to_ms: edit.end_ms.unwrap_or(info.duration_ms),
        })
        .into_iter()
        .collect();
    let follow = if edit.follow && crop.is_some() {
        layers
            .follow
            .iter()
            .map(|p| cargoframe_video::Placed {
                at_ms: p.at_ms,
                x: p.x,
                y: p.y,
            })
            .collect()
    } else {
        Vec::new()
    };
    let texts = layers
        .texts
        .iter()
        .map(|(list, at)| cargoframe_video::TextLayer {
            list: list.clone(),
            x: at.x,
            y: at.y,
        })
        .collect();
    let edit = Edit {
        start_ms: edit.start_ms,
        end_ms: edit.end_ms,
        crop,
        overlays,
        follow,
        layers: texts,
    };
    let planned = plan(input, output, &edit, &info).map_err(|problems| {
        problems
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(". ")
    })?;
    let began = Instant::now();
    let _ = std::fs::remove_file(output);
    run(&found.ffmpeg, &planned, &|| false, Duration::from_secs(120))
        .map_err(|e| tf("The recording could not be edited: {e}", &[("e", &e)]))?;
    let out = probe(&found.ffprobe, output).map_err(|e| {
        tf(
            "The edited recording could not be read back: {e}",
            &[("e", &e)],
        )
    })?;
    let bytes = std::fs::metadata(output).map(|m| m.len()).unwrap_or(0);
    Ok(Trial {
        ok: true,
        message: String::new(),
        capture: None,
        encoder: None,
        width: out.width,
        height: out.height,
        clip_ms: out.duration_ms,
        clip_bytes: bytes,
        clip_audio: out.has_audio,
        took_ms: u64::try_from(began.elapsed().as_millis()).unwrap_or(u64::MAX),
        clip: Some(output.display().to_string()),
        behind_ms: 0,
    })
}

/// The most of a clip the Settings window is sent to play (a 30 s clip is a few MB).
pub const PREVIEW_LIMIT: u64 = 100 * 1024 * 1024;

/// A clip's bytes, to play in the window. Refuses anything big, so a wrong file cannot flood it.
pub fn read_clip(path: &Path, limit: u64) -> Result<Vec<u8>, String> {
    let meta = std::fs::metadata(path)
        .map_err(|_| "There is no test clip yet: run a test recording first".to_string())?;
    if !meta.is_file() {
        return Err(t("There is no test clip yet: run a test recording first").into());
    }
    if meta.len() > limit {
        return Err(format!(
            "The clip is {:.0} MB, too large to play in this window. Open it in your video player instead.",
            meta.len() as f64 / (1024.0 * 1024.0)
        ));
    }
    std::fs::read(path).map_err(|e| tf("The clip could not be read: {e}", &[("e", &e)]))
}

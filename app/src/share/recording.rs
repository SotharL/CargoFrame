//! The recording a share sends: exported as the window edited it, with its marks and texts.

use super::*;

/// The largest recording CargoFrame reads into memory to send (the services have limits of
/// their own, which they report when a file is too big).
pub const MAX_VIDEO_BYTES: u64 = 100 * 1024 * 1024;

/// The file to send for a video capture whose recording the person edited in the window: a new
/// file in the capture's own folder, or `None` when nothing was changed (the whole recording is
/// sent as it is).
pub(super) fn edited_recording(
    svc: &Services,
    session: &Session,
    clip: &crate::session::Clip,
    edit: Option<crate::video::ClipEdit>,
) -> Result<Option<PathBuf>, String> {
    let Some(edit) = edit.filter(|e| !e.changes_nothing(clip.duration_ms)) else {
        return Ok(None);
    };
    let output = session
        .with_dir(svc.workspace, |d| d.path().join("recording-edited.mp4"))
        .map_err(|e| {
            tf(
                "CargoFrame could not make room for the edited recording: {e}",
                &[("e", &e)],
            )
        })?;
    let settings = svc
        .store
        .load_or_default::<cargoframe_config::Video>()
        .map(crate::video::normalized)
        .unwrap_or_default();
    let mark = if edit.mark {
        let png = session
            .clip_mark()
            .ok_or(t("The mark was not drawn: try again"))?;
        let path = session
            .with_dir(svc.workspace, |d| d.path().join("clip-mark.png"))
            .map_err(|e| tf("CargoFrame could not keep the mark: {e}", &[("e", &e)]))?;
        fs::write(&path, png)
            .map_err(|e| tf("CargoFrame could not keep the mark: {e}", &[("e", &e)]))?;
        Some(path)
    } else {
        None
    };
    let mut texts = Vec::new();
    for (name, at) in [("keys", edit.keys), ("clock", edit.clock)] {
        if let Some(at) = at {
            texts.push((layer_list(svc, session, name, clip, &edit)?, at));
        }
    }
    let follow = session
        .view
        .video
        .as_ref()
        .map(|v| v.follow.as_slice())
        .unwrap_or_default();
    let layers = crate::video::Layers {
        mark: mark.as_deref(),
        follow,
        texts: &texts,
    };
    crate::video::edit_clip(&settings, &clip.path, &output, edit, layers)?;
    Ok(Some(output))
}

/// Write the pictures of a text the window drew over the recording (the keys pressed, the time)
/// into the capture's folder, and the list ffmpeg plays them from, each for the time the window
/// gave it (see `set_clip_layer`).
fn layer_list(
    svc: &Services,
    session: &Session,
    name: &str,
    clip: &crate::session::Clip,
    edit: &crate::video::ClipEdit,
) -> Result<PathBuf, String> {
    // whole sentences, so each language can say them its own way
    let clock = name == "clock";
    let layer = session.clip_layer(name).ok_or_else(|| {
        if clock {
            t("The pictures of the time were not drawn: try again")
        } else {
            t("The pictures of the keys pressed were not drawn: try again")
        }
        .to_string()
    })?;
    let keep = |e: std::io::Error| {
        if clock {
            tf("CargoFrame could not keep the time: {e}", &[("e", &e)])
        } else {
            tf(
                "CargoFrame could not keep the keys pressed: {e}",
                &[("e", &e)],
            )
        }
    };
    let dir = session
        .with_dir(svc.workspace, |d| d.path().join(name))
        .map_err(keep)?;
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).map_err(keep)?;
    let blank = dir.join("blank.png");
    fs::write(&blank, &layer.blank).map_err(keep)?;
    let mut shown = Vec::with_capacity(layer.lines.len());
    for (i, ((from, to), png)) in layer.lines.iter().enumerate() {
        let path = dir.join(format!("t{i:04}.png"));
        fs::write(&path, png).map_err(keep)?;
        shown.push((path, *from, *to));
    }
    let end = edit.end_ms.unwrap_or(clip.duration_ms);
    let list = dir.join("list.txt");
    fs::write(
        &list,
        cargoframe_video::keys_list(&blank, &shown, edit.start_ms, end),
    )
    .map_err(keep)?;
    Ok(list)
}

/// The recording of a video capture as the attachment a connector sends, or why it cannot go to
/// this destination.
pub(super) fn video_attachment(
    path: &Path,
    kind: Option<cargoframe_layout::ConnectionKind>,
) -> Result<Attachment, String> {
    if let Some(kind) = kind {
        let caps = cargoframe_layout::Capabilities::for_kind(kind, cfg!(windows));
        if !caps.video.works() {
            return Err(tf(
                "This destination cannot take a video: {note}",
                &[("note", &caps.video.note)],
            ));
        }
    }
    let size = fs::metadata(path).map(|m| m.len()).map_err(|_| {
        cargoframe_i18n::t("The recording is no longer there: record it again").to_string()
    })?;
    if size > MAX_VIDEO_BYTES {
        return Err(tf("The recording is {size} MB and CargoFrame sends up to {max} MB: record a shorter one, or lower the picture size in Settings, Recording", &[("size", &(size / (1024 * 1024))), ("max", &(MAX_VIDEO_BYTES / (1024 * 1024)))]));
    }
    let data =
        fs::read(path).map_err(|e| tf("The recording could not be read: {e}", &[("e", &e)]))?;
    Ok(Attachment {
        name: crate::session::CLIP_NAME.into(),
        mime: "video/mp4".into(),
        data,
    })
}

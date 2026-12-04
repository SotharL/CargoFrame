//! Updates of CargoFrame, and the ffmpeg CargoFrame downloads (Settings, System).

use super::*;

fn updates_dir(state: &AppState) -> std::path::PathBuf {
    state.store.dirs().data().join("updates")
}

/// What the Updates section shows: the version, the last check, and any download in progress.
#[tauri::command]
pub async fn get_update_view(app: AppHandle) -> Result<crate::updates::UpdateView, String> {
    blocking(move || app.state::<AppState>().updates.view()).await
}

/// Ask GitHub for the newest release.
#[tauri::command]
pub async fn check_update(app: AppHandle) -> Result<crate::updates::UpdateView, String> {
    blocking(move || {
        let view = app.state::<AppState>().updates.check();
        let _ = app.emit("update-changed", ());
        view
    })
    .await
}

/// Download the release the last check found, check its fingerprint, and hand it to the
/// installer, which restarts CargoFrame. Returns at once; progress arrives as `update-changed`.
#[tauri::command]
pub async fn install_update(app: AppHandle) -> Result<(), String> {
    let state = app.state::<AppState>();
    let dir = updates_dir(&state);
    let handle = app.clone();
    state.updates.begin_install(dir, move || {
        let _ = handle.emit("update-changed", ());
    })
}

// ----- ffmpeg, downloaded by CargoFrame (Settings, System) -----

/// Where getting ffmpeg is: nothing asked yet, a build offered, a download going, done.
#[tauri::command]
pub async fn ffmpeg_status(app: AppHandle) -> Result<crate::ffmpeg_get::Phase, String> {
    Ok(app.state::<AppState>().ffmpeg.phase())
}

/// Ask for the newest ffmpeg build and compare it with the one in use.
#[tauri::command]
pub async fn ffmpeg_check(app: AppHandle) -> Result<crate::ffmpeg_get::Phase, String> {
    blocking(move || {
        let state = app.state::<AppState>();
        let video = state
            .store
            .load_or_default::<cargoframe_config::Video>()
            .unwrap_or_default();
        let have = crate::video::find(&video, crate::video::program_beside_app().as_deref())
            .ok()
            .map(|f| f.version);
        let phase = state.ffmpeg.check(have.as_deref());
        let _ = app.emit("ffmpeg-changed", ());
        phase
    })
    .await
}

/// Download what the check offered; progress arrives as `ffmpeg-changed`, and Setup is read
/// again when it is done.
#[tauri::command]
pub async fn ffmpeg_download(app: AppHandle) -> Result<(), String> {
    let state = app.state::<AppState>();
    let handle = app.clone();
    state.ffmpeg.begin(move || {
        let _ = handle.emit("ffmpeg-changed", ());
    })
}

/// Keep (or, empty, remove) the read-only GitHub token. It is never read back to the window.
#[tauri::command]
pub async fn set_update_token(app: AppHandle, value: String) -> Result<(), String> {
    blocking(move || app.state::<AppState>().updates.set_token(&value)).await?
}

#[cfg(test)]
mod split_tests {
    use super::{read_layer, split_frames};

    fn body(pieces: &[Vec<u8>]) -> Vec<u8> {
        let mut b = Vec::new();
        for p in pieces {
            b.extend((p.len() as u32).to_be_bytes());
            b.extend(p);
        }
        b
    }

    fn png() -> Vec<u8> {
        cargoframe_capture::Frame::new(4, 2, vec![0; 4 * 2 * 4])
            .unwrap()
            .to_png()
            .unwrap()
    }

    #[test]
    fn a_text_over_a_recording_is_read_with_its_times_and_checked() {
        let times = |t: &str| t.as_bytes().to_vec();
        let ok = body(&[times("[[0,1000],[1000,1800]]"), png(), png(), png()]);
        let layer = read_layer(&ok, 2_000).unwrap();
        assert_eq!(
            layer.lines.iter().map(|l| l.0).collect::<Vec<_>>(),
            [(0, 1000), (1000, 1800)]
        );
        // one picture short, times out of order or past the clip, no times, not a picture
        for (bad, why) in [
            (
                body(&[times("[[0,1000],[1000,1800]]"), png(), png()]),
                "do not match",
            ),
            (
                body(&[times("[[1000,1800],[0,1000]]"), png(), png(), png()]),
                "out of order",
            ),
            (body(&[times("[[0,9000]]"), png(), png()]), "out of order"),
            (body(&[b"nope".to_vec(), png()]), "missing"),
            (body(&[times("[[0,10]]"), png(), b"not a png".to_vec()]), ""),
        ] {
            let e = read_layer(&bad, 2_000).unwrap_err();
            assert!(e.contains(why), "{e}");
        }
    }

    #[test]
    fn pictures_are_read_one_after_the_other_and_a_short_body_is_refused() {
        let mut body = Vec::new();
        for p in [&b"one"[..], b"", b"three"] {
            body.extend((p.len() as u32).to_be_bytes());
            body.extend(p);
        }
        assert_eq!(
            split_frames(&body).unwrap(),
            vec![b"one".to_vec(), Vec::new(), b"three".to_vec()]
        );
        assert!(split_frames(&body[..body.len() - 1]).is_err());
        assert!(split_frames(&[0, 0]).is_err());
        assert!(split_frames(&[]).unwrap().is_empty());
    }
}

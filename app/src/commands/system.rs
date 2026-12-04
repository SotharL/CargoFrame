//! The folder for saved zips, recording settings, the apps CargoFrame uses, sound devices, a test recording.

use super::*;

#[tauri::command]
pub fn get_safe(state: State<'_, AppState>) -> Result<Safe, String> {
    state
        .store
        .load_or_default::<Safe>()
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn set_safe(state: State<'_, AppState>, mut safe: Safe) -> Result<(), String> {
    if !(5..=300).contains(&safe.timeout_secs) {
        return Err(t("The timeout must be between 5 and 300 seconds").into());
    }
    if safe.max_retries > 10 {
        return Err(t("At most 10 retries").into());
    }
    safe.folder = safe
        .folder
        .map(|f| f.trim().to_string())
        .filter(|f| !f.is_empty());
    state.store.save(&safe).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn test_safe_folder(path: String) -> Result<(), String> {
    tools::test_folder(&path)
}

// ----- video settings -----

#[tauri::command]
pub fn get_video(state: State<'_, AppState>) -> Result<Video, String> {
    state
        .store
        .load_or_default::<Video>()
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn set_video(state: State<'_, AppState>, video: Video) -> Result<(), String> {
    let video = video::normalized(video);
    video::validate(&video)?;
    state.store.save(&video).map_err(|e| e.to_string())
}

/// "Test ffmpeg": where it is, what it can do and what Auto would pick. Uses the settings as
/// they are in the form, saved or not.
#[tauri::command]
pub async fn detect_video_tools(video: Video) -> Result<video::ToolsView, String> {
    let video = video::normalized(video);
    blocking(move || video::tools_view(&video, video::Os::current(), &video::Session::current()))
        .await
}

/// Does a Claude connection open the Claude desktop app? Then Setup checks that it is installed.
fn wants_claude_app(state: &AppState, os: video::Os) -> bool {
    state
        .store
        .load_all::<cargoframe_connectors::Connection>(cargoframe_config::Kind::Connections)
        .map(|loaded| {
            loaded.items.iter().any(|(_, c)| {
                c.enabled
                    && matches!(&c.settings,
                        cargoframe_connectors::Settings::Claude(cl)
                            if cl.opens_desktop_app(os == video::Os::Windows))
            })
        })
        .unwrap_or(false)
}

/// What the System page shows: the apps CargoFrame leans on, and what the one button does.
/// What the System page shows of the apps CargoFrame leans on (also *Check this PC*).
pub fn setup_report(app: &AppHandle) -> crate::setup::Report {
    current_setup(app)
}

fn current_setup(app: &AppHandle) -> crate::setup::Report {
    let state = app.state::<AppState>();
    let installer = app.state::<crate::setup::Installer>();
    let video = state
        .store
        .load_or_default::<Video>()
        .map(video::normalized)
        .unwrap_or_default();
    let os = video::Os::current();
    let probes = crate::setup::probe(os, &video, wants_claude_app(&state, os));
    let found_all = probes.ffmpeg.is_ok() && probes.claude_app != Some(false);
    if found_all {
        installer.clear_failure();
    }
    crate::setup::report(
        os,
        &probes,
        installer.running(),
        installer.failure().as_deref(),
    )
}

/// Look at this computer for the apps CargoFrame leans on.
#[tauri::command]
pub async fn get_setup(app: AppHandle) -> Result<crate::setup::Report, String> {
    blocking(move || current_setup(&app)).await
}

/// The one button: install what is missing (ffmpeg, with winget, on Windows). It runs in the
/// background; the page asks `get_setup` how it is going.
#[tauri::command]
pub async fn install_missing(app: AppHandle) -> Result<crate::setup::Report, String> {
    blocking(move || {
        if video::Os::current() != video::Os::Windows {
            return Err(t("CargoFrame installs apps itself on Windows only. Run the command shown instead.").to_string());
        }
        let report = current_setup(&app);
        if !matches!(report.install, crate::setup::Install::Run { .. }) {
            return Ok(report);
        }
        let state = app.state::<AppState>();
        let video = state
            .store
            .load_or_default::<Video>()
            .map(video::normalized)
            .unwrap_or_default();
        let ffmpeg_missing = report
            .items
            .iter()
            .any(|i| i.id == "ffmpeg" && i.status == crate::setup::Status::Missing);
        let claude_missing = report
            .items
            .iter()
            .any(|i| i.id == "claude_app" && i.status == crate::setup::Status::Missing);
        let installer = app.state::<crate::setup::Installer>();
        installer.start(move || {
            // Each app is installed on its own, so one that fails does not stop the other. Whether
            // it worked is decided by looking for it afterwards, not by winget's exit code.
            let mut problems: Vec<String> = Vec::new();
            if ffmpeg_missing {
                let ran = crate::setup::install_with_winget(crate::setup::FFMPEG_PACKAGE);
                if let Err(why) = video::find(&video, video::program_beside_app().as_deref()) {
                    problems.push(match ran {
                        Err(said) => said,
                        Ok(()) => tf(
                            "winget finished, but ffmpeg was not found afterwards. {why} Sign out and in again, or choose its folder under Recording.",
                            &[("why", &why)],
                        ),
                    });
                }
            }
            if claude_missing {
                let ran = crate::setup::install_with_winget(crate::setup::CLAUDE_PACKAGE);
                if crate::setup::claude_app_installed() != Some(true) {
                    problems.push(match ran {
                        Err(said) => said,
                        Ok(()) => t("winget finished, but the Claude app was not found afterwards. Open it once from the Start menu, then check again.").to_string(),
                    });
                }
            }
            if problems.is_empty() { Ok(()) } else { Err(problems.join(" ")) }
        })?;
        Ok(current_setup(&app))
    })
    .await?
}

/// Open the Windows sound settings (the Playback tab).
#[tauri::command]
pub fn open_sound_settings() -> Result<(), String> {
    crate::setup::open_sound_settings()
}

/// The sound devices of this computer, for the sound choices of a layout's video block. It asks
/// the ffmpeg of the saved video settings.
#[tauri::command]
pub async fn list_audio_devices(app: AppHandle) -> Result<crate::audio::Devices, String> {
    blocking(move || {
        let state = app.state::<AppState>();
        let video = state
            .store
            .load_or_default::<Video>()
            .map(video::normalized)
            .unwrap_or_default();
        let os = video::Os::current();
        match video::find(&video, video::program_beside_app().as_deref()) {
            Ok(found) => crate::audio::list(&found.ffmpeg, os),
            Err(problem) => crate::audio::Devices {
                os: os.name().into(),
                note: Some(problem),
                ..Default::default()
            },
        }
    })
    .await
}

/// Record the screen for a few seconds with the settings as they are in the form.
#[tauri::command]
pub async fn try_video_recording(app: AppHandle, video: Video) -> Result<video::Trial, String> {
    let video = video::normalized(video);
    blocking(move || {
        let state = app.state::<AppState>();
        let work = state.store.dirs().data().join("video-test");
        state.recording.trial(
            &video,
            video::Os::current(),
            &video::Session::current(),
            &work,
            video::TRIAL_SECONDS,
        )
    })
    .await
}

/// The last test clip's bytes, to play in the Recording page (sent raw, not as JSON numbers).
#[tauri::command]
pub fn get_video_test_clip(state: State<'_, AppState>) -> Result<Response, String> {
    video::read_clip(&video_test_file(&state), video::PREVIEW_LIMIT).map(Response::new)
}

fn video_test_file(state: &AppState) -> std::path::PathBuf {
    state
        .store
        .dirs()
        .data()
        .join("video-test")
        .join(video::TRIAL_CLIP)
}

#[tauri::command]
pub fn open_video_test(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    let clip = video_test_file(&state);
    if !clip.is_file() {
        return Err(t("There is no test clip yet: run a test recording first").into());
    }
    app.opener()
        .open_path(clip.display().to_string(), None::<&str>)
        .map_err(|e| e.to_string())
}

/// The system folder picker. `None` when the person cancels.
#[tauri::command]
pub async fn pick_folder(app: AppHandle, title: Option<String>) -> Option<String> {
    let mut dialog = app.dialog().file();
    if let Some(t) = title {
        dialog = dialog.set_title(t);
    }
    dialog
        .blocking_pick_folder()
        .and_then(|p| p.into_path().ok())
        .map(|p| p.display().to_string())
}

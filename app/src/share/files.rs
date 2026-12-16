//! The files of a share: what is staged and zipped, the copy kept when a send fails, a share saved locally.

use super::*;

fn manifest_info(svc: &Services, p: &Prepared, notes: Vec<String>) -> ManifestInfo {
    ManifestInfo {
        version: env!("CARGO_PKG_VERSION").to_string(),
        created: created(&svc.now),
        trigger: p.trigger_name.clone(),
        service: p.service.clone(),
        notes,
    }
}

/// Find (or make) this capture's own copy of each ticked file. A zip then holds the files as
/// they were at the moment of the capture, not as they are when the button is pressed. Waits
/// for the copying that started with the capture (see `Session::stage_preselected`). A file
/// that cannot be copied is read from the project as before, so it is skipped or reported
/// the way it always was.
pub(super) fn adopt_staged(svc: &Services, session: &Session, p: &mut Prepared) {
    if p.selected.is_empty() {
        return;
    }
    let found = session.with_dir(svc.workspace, |dir| {
        // with no project folder only files added by hand are ticked: they are copies already
        let root = p
            .files_root
            .as_deref()
            .map(PathBuf::from)
            .unwrap_or_else(|| dir.path().to_path_buf());
        let files_dir = dir.files_dir();
        let mut staged = BTreeMap::new();
        let mut total = 0u64;
        for rel in &p.selected {
            let Ok(copy) = dir.stage(&root, rel, MAX_STAGED_FILE_BYTES) else {
                continue;
            };
            total += fs::metadata(&copy).map(|m| m.len()).unwrap_or(0);
            if total > MAX_STAGED_TOTAL_BYTES {
                break;
            }
            if let Ok(inside) = copy.strip_prefix(&files_dir) {
                staged.insert(rel.clone(), inside.to_string_lossy().replace('\\', "/"));
            }
        }
        (files_dir, staged)
    });
    match found {
        Ok((files_dir, staged)) => {
            p.staged_root = Some(files_dir);
            p.staged = staged;
        }
        Err(e) => tracing::warn!("the capture's folder could not be used for the files: {e}"),
    }
}

/// Where a ticked file is read from when zipped: this capture's copy of it, else the project.
fn file_source(p: &Prepared, rel: &str) -> Source {
    if let (Some(root), Some(inside)) = (&p.staged_root, p.staged.get(rel)) {
        return Source::ProjectFile {
            root: root.clone(),
            relative: inside.clone(),
        };
    }
    Source::ProjectFile {
        root: PathBuf::from(p.files_root.clone().unwrap_or_default()),
        relative: rel.to_string(),
    }
}

/// The ticked files as one zip, named by their path in the project.
pub(super) fn zip_selected(
    svc: &Services,
    p: &Prepared,
) -> Result<(Vec<u8>, Vec<String>), BundleError> {
    let items = p
        .selected
        .iter()
        .map(|rel| Item {
            name: rel.clone(),
            source: file_source(p, rel),
            kind: "file",
        })
        .collect();
    let mut out = Cursor::new(Vec::new());
    let manifest = build_zip(
        &mut out,
        items,
        manifest_info(svc, p, Vec::new()),
        Limits::default(),
    )?;
    Ok((out.into_inner(), manifest.notes))
}

/// A chat takes a limited number of files in one message, and the screenshot is one of them.
pub(super) fn check_file_count(ticked: usize, with_screenshot: bool) -> Result<(), String> {
    let total = ticked + usize::from(with_screenshot);
    if total > MAX_FILES {
        let over = total - MAX_FILES;
        return Err(if with_screenshot {
            tf("Claude takes at most {max} files in one message, including the screenshot: untick {over} of the files", &[("max", &MAX_FILES), ("over", &over)])
        } else {
            tf(
                "Claude takes at most {max} files in one message: untick {over} of the files",
                &[("max", &MAX_FILES), ("over", &over)],
            )
        });
    }
    Ok(())
}

/// A file's bytes as text, if they are text: valid UTF-8 with no NUL byte. A byte-order mark at
/// the start is dropped.
pub(super) fn as_text(bytes: &[u8]) -> Option<String> {
    if bytes.contains(&0) {
        return None;
    }
    let text = std::str::from_utf8(bytes).ok()?;
    Some(text.trim_start_matches('\u{feff}').to_string())
}

/// Take the text files that fit into `limit` bytes (all together) out of the files to attach,
/// in the order they were ticked, to be written into the message. The rest stay as files.
pub(super) fn move_text_inline(local: &mut LocalCopies, limit: usize) -> Vec<InlineFile> {
    let mut inline = Vec::new();
    let mut used = 0usize;
    let mut stay = Vec::new();
    for (name, path) in std::mem::take(&mut local.files) {
        let room = limit.saturating_sub(used);
        let text = fs::metadata(&path)
            .ok()
            .filter(|m| m.len() as usize <= room)
            .and_then(|_| fs::read(&path).ok())
            .and_then(|bytes| as_text(&bytes))
            .filter(|t| t.len() <= room);
        match text {
            Some(text) => {
                used += text.len();
                inline.push(InlineFile { name, text });
            }
            None => stay.push((name, path)),
        }
    }
    local.files = stay;
    inline
}

/// The screenshot as shown and the ticked files, as copies in this capture's folder, for a
/// destination that takes real files. The folder goes when the capture window closes.
pub(super) fn stage_local(
    svc: &Services,
    session: &Session,
    p: &Prepared,
) -> Result<LocalCopies, String> {
    // Files written into the message are not files in the chat: they are counted once the text
    // ones have moved out.
    if p.send.files != FilesHow::Inline {
        check_file_count(p.selected.len(), p.payload.image.is_some())?;
    }
    let screenshot_bytes = p.payload.image.as_ref().map(|a| a.data.as_slice());
    let root = p.files_root.as_deref().map(PathBuf::from);
    let total_limit = Limits::default().max_total_bytes;
    session
        .with_dir(svc.workspace, |dir| {
            let screenshot = screenshot_bytes
                .map(|bytes| {
                    dir.write_screenshot(bytes).map_err(|e| {
                        tf(
                            "The screenshot could not be saved for sending: {e}",
                            &[("e", &e)],
                        )
                    })
                })
                .transpose()?;
            let mut files = Vec::new();
            let mut total = 0u64;
            for rel in &p.selected {
                // a file added by hand is in the capture's folder already, whatever the root
                let root = root
                    .as_deref()
                    .or_else(|| dir.staged(rel).map(|_| dir.path()))
                    .ok_or(t("There is no folder to read the ticked files from"))?;
                let copy = dir.stage(root, rel, MAX_FILE_BYTES).map_err(|e| {
                    tf(
                        "\u{201c}{rel}\u{201d} cannot be sent: {e}",
                        &[("rel", &rel), ("e", &e)],
                    )
                })?;
                total += std::fs::metadata(&copy).map(|m| m.len()).unwrap_or(0);
                if total > total_limit {
                    return Err(tf(
                        "The ticked files are larger than {max} MB together: untick some",
                        &[("max", &(total_limit / (1024 * 1024)))],
                    ));
                }
                files.push((rel.clone(), copy));
            }
            Ok(LocalCopies { screenshot, files })
        })
        .map_err(|e| {
            tf(
                "The temporary folder for this capture could not be made: {e}",
                &[("e", &e)],
            )
        })?
}

/// Walk the safe-settings ladder with a zip of everything the share held.
struct ZipIo<'a> {
    source: PathBuf,
    local: PathBuf,
    picker: &'a mut dyn FnMut(u32) -> Option<PickedFolder>,
}

impl FallbackIo for ZipIo<'_> {
    fn save_zip(&mut self, dir: &str, file_name: &str) -> Result<String, WriteFailure> {
        // Our own folder may not exist yet. Any other folder must: a mistyped path is reported,
        // never silently created.
        if Path::new(dir) == self.local {
            let _ = fs::create_dir_all(dir);
        }
        copy_atomic(&self.source, Path::new(dir), file_name).map(|p| p.display().to_string())
    }

    fn pick_folder(&mut self, attempt: u32) -> Option<PickedFolder> {
        (self.picker)(attempt)
    }

    fn local_data_dir(&self) -> String {
        self.local.display().to_string()
    }
}

/// Why a zip could not be written, in words.
fn describe_write(f: &WriteFailure) -> String {
    match f {
        WriteFailure::NotWritable => {
            cargoframe_i18n::t("the folder is missing or cannot be written to").to_string()
        }
        WriteFailure::DiskFull => cargoframe_i18n::t("the disk is full").to_string(),
        WriteFailure::Other(e) => e.clone(),
    }
}

/// Everything the share held, as a zip in CargoFrame's temporary folder: the picture, what was
/// typed and picked, the ticked files, and why it was kept (`failure`, when a send failed).
/// Returns where the zip is. `None` only if the zip itself could not be built.
fn build_keep_zip(
    svc: &Services,
    p: &Prepared,
    view: &SessionView,
    failure: Option<(&SendError, u32)>,
) -> Option<PathBuf> {
    let tmp_dir = svc.store.dirs().data().join("tmp");
    fs::create_dir_all(&tmp_dir).ok()?;
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let source = tmp_dir.join(format!("keep-{}-{nonce}.zip", std::process::id()));

    let share_json = serde_json::json!({
        "destination": p.service,
        "trigger": p.trigger_name,
        "title": p.payload.title,
        "prompt": p.payload.prompt,
        "fields": p.payload.fields.iter()
            .map(|f| serde_json::json!({"key": f.key, "value": f.value}))
            .collect::<Vec<_>>(),
        "variables": view.variables,
    });
    let mut items = Vec::new();
    // The picture is left out when the button's rules leave it out.
    for image in p.payload.image.iter().chain(p.payload.still.iter()) {
        items.push(Item {
            name: image.name.clone(),
            source: Source::Bytes(image.data.clone()),
            kind: if image.mime.starts_with("video/") {
                "video"
            } else {
                "screenshot"
            },
        });
    }
    items.push(Item {
        name: "share.json".into(),
        source: Source::Bytes(serde_json::to_vec_pretty(&share_json).unwrap_or_default()),
        kind: "text",
    });
    if let Some((failure, attempts)) = failure {
        let error_json = serde_json::json!({
            "failure": failure.kind.label(),
            "message": failure.message,
            "attempts": attempts,
            "when": created(&svc.now).iso(),
        });
        items.push(Item {
            name: "error.json".into(),
            source: Source::Bytes(serde_json::to_vec_pretty(&error_json).unwrap_or_default()),
            kind: "text",
        });
    }
    if !p.selected.is_empty() {
        for rel in &p.selected {
            items.push(Item {
                name: format!("files/{rel}"),
                source: file_source(p, rel),
                kind: "file",
            });
        }
    }
    let built = fs::File::create(&source)
        .map_err(|e| e.to_string())
        .and_then(|f| {
            build_zip(
                f,
                items,
                manifest_info(svc, p, p.notes.clone()),
                Limits::default(),
            )
            .map(|_| ())
            .map_err(|e| e.to_string())
        });
    if let Err(e) = built {
        tracing::error!("could not build the zip to keep: {e}");
        let _ = fs::remove_file(&source);
        return None;
    }
    Some(source)
}

/// The zip's file name: what the person typed in the Zip name block, else one made from the
/// moment the share happened.
fn zip_name(svc: &Services, p: &Prepared) -> String {
    if let Some(name) = &p.zip_name {
        return name.clone();
    }
    let m = &svc.now;
    file_name_for(
        (m.year.clamp(0, 9999) as u16, m.month, m.day),
        (m.hour, m.minute, m.second),
        &p.service,
    )
}

/// Build the fallback zip and put it somewhere safe. `None` only if the zip itself could not be
/// built (then the failure message is all there is).
pub(super) fn keep_a_copy(
    svc: &Services,
    picker: &mut dyn FnMut(u32) -> Option<PickedFolder>,
    p: &Prepared,
    view: &SessionView,
    safe: &Safe,
    failure: &SendError,
    attempts: u32,
) -> Option<SavedCopy> {
    let source = build_keep_zip(svc, p, view, Some((failure, attempts)))?;
    let file_name = zip_name(svc, p);
    let cfg = LadderConfig {
        safe_folder: safe.folder.clone(),
        ..LadderConfig::default()
    };
    let mut io = ZipIo {
        source: source.clone(),
        local: svc.store.dirs().kept_zips(),
        picker,
    };
    let report = run_ladder(&cfg, &mut io, &file_name);
    let saved = match report.saved {
        Saved::SafeFolder { path } => SavedCopy {
            place: "safe_folder",
            path,
            note: None,
        },
        Saved::Picked { path, remember_dir } => {
            if let Some(dir) = remember_dir {
                // a settings file that cannot be read (broken, from a newer copy) is left as it is
                match svc.store.load_or_default::<Safe>() {
                    Ok(mut s) => {
                        s.folder = Some(dir);
                        if let Err(e) = svc.store.save(&s) {
                            tracing::warn!("could not remember the folder: {e}");
                        }
                    }
                    Err(e) => tracing::warn!("did not remember the folder: {e}"),
                }
            }
            SavedCopy {
                place: "picked_folder",
                path,
                note: None,
            }
        }
        Saved::LocalData { path, reason } => SavedCopy {
            place: "kept_locally",
            path,
            note: Some(reason),
        },
        Saved::Unsaved { reason } => {
            // Keep the temporary zip: it is the only copy left.
            return Some(SavedCopy {
                place: "not_saved",
                path: source.display().to_string(),
                note: Some(reason),
            });
        }
    };
    let _ = fs::remove_file(&source);
    Some(saved)
}

/// No active connection: put a zip of the share in the folder for saved zips. That folder must
/// be set. There is no asking, no fallback to another folder: the person chose "Save locally"
/// by having no connection, and the setting says where. If it cannot be written the share is
/// refused with the reason, and everything is still in the window.
pub(super) fn save_locally(svc: &Services, p: &Prepared, view: &SessionView) -> ShareResult {
    let folder = svc
        .store
        .load_or_default::<Safe>()
        .ok()
        .and_then(|s| s.folder)
        .map(|f| f.trim().to_string())
        .filter(|f| !f.is_empty());
    let Some(folder) = folder else {
        return blocked(cargoframe_i18n::t(NEEDS_SAVE_FOLDER));
    };
    if !Path::new(&folder).is_dir() {
        return blocked(tf("The folder for saved zips cannot be used: {folder} is missing. Choose it again in Settings", &[("folder", &folder)]));
    }
    let Some(source) = build_keep_zip(svc, p, view, None) else {
        return blocked(t("The zip could not be built"));
    };
    let saved = copy_atomic(&source, Path::new(&folder), &zip_name(svc, p));
    let _ = fs::remove_file(&source);
    match saved {
        Ok(path) => {
            tracing::info!("share saved locally");
            ShareResult::SavedLocally {
                path: path.display().to_string(),
                notes: p.notes.clone(),
                close: p.close,
            }
        }
        Err(e) => blocked(tf(
            "Could not save in {folder}: {value}",
            &[("folder", &folder), ("value", &describe_write(&e))],
        )),
    }
}

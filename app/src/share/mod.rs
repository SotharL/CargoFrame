//! Sharing: turn the state of the CargoFrame window into a payload, send it through the chosen
//! connection with retries, and when that fails keep everything in a zip (the safe folder, a
//! folder the person picks, or CargoFrame's own data folder) so nothing is lost.
//!
//! Nothing here knows about Tauri: the browser, desktop, folder picker, clock and sleeping are
//! all passed in, so the whole path is tested against a local mock server.
//!
//! What a share trusts, and what it does not. The window sends what the person typed, picked
//! and ticked. The layout (which button, which connection, which fields), the project folder,
//! the file list and the variables all come from the capture held here, never from the window,
//! and a ticked file that the capture did not offer stops the share.

use crate::connections::Connections;
use crate::registry::AppRegistry;
use crate::session::Session;
use cargoframe_bundle::{
    build_zip, copy_atomic, BundleError, Created, Item, Limits, ManifestInfo, Source, Workspace,
};
use cargoframe_config::infotype::{act, holds};
use cargoframe_config::{InfoKind, InfoOptions, InfoType, Kind, Safe, Store};
use cargoframe_connectors::{
    claude::{MAX_FILES, MAX_FILE_BYTES},
    Attachment, Browser, Connection, Deliver, Field, FieldKind, InlineFile, LocalCopies, Payload,
    Progress, Settings,
};
use cargoframe_context::template;
use cargoframe_i18n::{t, tf};
use cargoframe_layout::{
    select, sharing_mode, sharing_state, validate, BlockKind, ConnectionKind, DropdownBlock,
    DropdownSource, FilesHow, Layout, OnSuccess, Registry, SendRules, SharingButton, SharingMode,
    SharingState, TextRole, ValueSource,
};
use cargoframe_safe::ladder::{file_name_for, run_ladder, FallbackIo, LadderConfig, Saved};
use cargoframe_safe::ladder::{PickedFolder, WriteFailure};
use cargoframe_safe::naming::{custom_file_name, custom_zip_file_name};
use cargoframe_safe::retry::{run_with_retry, RetryPolicy, RetryResult};
use cargoframe_safe::SendError;
use cargoframe_window::vars::Moment;
use cargoframe_window::view::{SessionView, NEEDS_SAVE_FOLDER};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::time::Duration;

mod files;
mod prepare;
mod recording;

use files::*;
pub use prepare::*;
pub use recording::*;

/// What the window sends when a sharing button is pressed.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Request {
    pub session_id: u64,
    pub button_id: String,
    /// What the text blocks hold now, by block id.
    pub texts: BTreeMap<String, String>,
    /// The chosen option of each dropdown (its value), by block id.
    pub dropdowns: BTreeMap<String, Option<String>>,
    /// The tags of each Tags block, by block id. Checked again here: at most 25, cleaned.
    #[serde(default)]
    pub tags: BTreeMap<String, Vec<String>>,
    /// For a dropdown that goes deeper (a channel, then a thread in it; a project, its issue
    /// type, then the parent): the choice of each step after the first, in order, by block id.
    /// Empty or missing is "nothing inside it" (a new post, no parent).
    #[serde(default)]
    pub deeper: BTreeMap<String, Vec<String>>,
    /// The ticked files of each files block, relative to the project folder.
    pub files: BTreeMap<String, Vec<String>>,
    /// The picture was edited: send the edited one the window uploaded.
    pub image_edited: bool,
    /// For a video capture whose layout has a screenshot block: that block holds a picture (taken
    /// from the recording, and edited or not, the window uploaded it).
    pub still: bool,
    /// For a video capture: what was done to the recording (cut, cropped). `None` sends it as it is.
    #[serde(default)]
    pub clip_edit: Option<crate::video::ClipEdit>,
    /// The blocks whose boxes were ticked for this button when it was pressed. `None` sends what
    /// the layout says; a list sends exactly those blocks (see `cargoframe_layout::select`).
    #[serde(default)]
    pub send_blocks: Option<Vec<String>>,
    /// The window found nowhere to post (a list the service answered with nothing, such as a
    /// bot in no server): keep a zip here instead of sending, as with no connection.
    pub save_here: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct SavedCopy {
    /// `safe_folder`, `picked_folder`, `kept_locally` or `not_saved`.
    pub place: &'static str,
    pub path: String,
    /// Why the first choices did not work, when it matters.
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum ShareResult {
    Sent {
        summary: String,
        url: Option<String>,
        notes: Vec<String>,
        /// The layout asks to close the window after a successful share.
        close: bool,
        /// A place the share made or used that the service cannot list (a Discord forum post made
        /// through a webhook): the window offers it next time.
        place: Option<cargoframe_connectors::OptionItem>,
    },
    /// There was no active connection: a zip was saved in the folder for saved zips.
    SavedLocally {
        path: String,
        notes: Vec<String>,
        /// The layout asks to close the window after a successful share.
        close: bool,
    },
    /// Nothing was sent; the person can fix these and press the button again.
    Blocked { reasons: Vec<String> },
    /// The service could not be reached or refused. A copy was kept (see `saved`).
    Failed {
        label: String,
        message: String,
        /// Offer "Reconnect": the sign-in is no longer accepted.
        reconnect: bool,
        attempts: u32,
        saved: Option<SavedCopy>,
    },
}

fn blocked(reason: impl Into<String>) -> ShareResult {
    ShareResult::Blocked {
        reasons: vec![reason.into()],
    }
}

/// Everything a share needs from outside.
pub struct Services<'a> {
    pub store: &'a Store,
    pub connections: &'a Connections,
    pub browser: &'a dyn Browser,
    /// Pastes into another program's window (a Claude chat).
    pub deliver: &'a dyn Deliver,
    /// Where this capture's temporary copies go.
    pub workspace: &'a Workspace,
    /// True once the person gave up (closed the window): no more retries.
    pub cancelled: &'a dyn Fn() -> bool,
    /// Local time, for file names.
    pub now: Moment,
}

/// A file larger than this is not copied ahead of time (it is also the most a Claude message
/// takes for one file).
pub const MAX_STAGED_FILE_BYTES: u64 = MAX_FILE_BYTES;
/// Copies made ahead of time stop here: the same total a zip may hold.
pub const MAX_STAGED_TOTAL_BYTES: u64 = 200 * 1024 * 1024;

fn created(m: &Moment) -> Created {
    Created {
        year: m.year.clamp(1980, 2107) as u16,
        month: m.month,
        day: m.day,
        hour: m.hour,
        minute: m.minute,
        second: m.second,
    }
}

/// A sleep that notices the person giving up.
pub fn interruptible_sleep<'a>(cancelled: &'a dyn Fn() -> bool) -> impl FnMut(Duration) + 'a {
    move |total| {
        let step = Duration::from_millis(100);
        let mut left = total;
        while !left.is_zero() && !cancelled() {
            let now = left.min(step);
            std::thread::sleep(now);
            left -= now;
        }
    }
}

/// The connection a share is sent through.
struct Destination {
    id: String,
    connection: Connection,
}

/// Everything worked out before anything is sent.
struct Prepared {
    /// Where the share goes. `None`: there is no active connection, so it is saved locally.
    destination: Option<Destination>,
    service: String,
    trigger_name: String,
    payload: Payload,
    /// The ticked files, as offered by the capture.
    selected: Vec<String>,
    /// The folder the ticked files are read from; their paths are relative to it.
    files_root: Option<String>,
    /// The name typed in the layout's Zip name block, as a file name. `None`: the default name.
    zip_name: Option<String>,
    /// This capture's own copies of ticked files: the folder holding them, and for each file
    /// (by its path in the project) the path of its copy inside that folder.
    staged_root: Option<PathBuf>,
    staged: BTreeMap<String, String>,
    /// What this button sends beyond its text: the picture, and the files (attached or as text).
    send: SendRules,
    close: bool,
    notes: Vec<String>,
}

/// Do the share. Always returns a result the window can show; nothing is lost on failure.
pub fn run(
    svc: &Services,
    picker: &mut dyn FnMut(u32) -> Option<PickedFolder>,
    sleep: &mut dyn FnMut(Duration),
    session: &Session,
    req: &Request,
) -> ShareResult {
    let mut prepared = match prepare(svc, session, req) {
        Ok(p) => p,
        Err(reasons) => return ShareResult::Blocked { reasons },
    };
    // The ticked files go into the saved zip one by one; nothing is sent, so nothing is zipped
    // twice.
    let Some(Destination {
        id: connection_id,
        connection,
    }) = prepared.destination.take()
    else {
        adopt_staged(svc, session, &mut prepared);
        return save_locally(svc, &prepared, &session.view);
    };

    // Claude takes real files pasted into the chat, not a zip: copy them into the capture's own
    // folder, as they are now.
    let takes_files = matches!(connection.settings, Settings::Claude(_));
    if takes_files {
        match stage_local(svc, session, &prepared) {
            Ok(mut local) => {
                if prepared.send.files == FilesHow::Inline {
                    let limit = prepared.send.inline_limit_bytes();
                    prepared.payload.inline_files = move_text_inline(&mut local, limit);
                    let stayed = local.files.len();
                    if stayed > 0 {
                        prepared.notes.push(if stayed == 1 {
                            tf("1 file was not plain text or past the {limit} KB limit, so it was attached instead of written into the message", &[("limit", &(limit / 1024))])
                        } else {
                            tf("{n} files were not plain text or past the {limit} KB limit, so they were attached instead of written into the message", &[("n", &stayed), ("limit", &(limit / 1024))])
                        });
                    }
                    if let Err(reason) =
                        check_file_count(local.files.len(), prepared.payload.image.is_some())
                    {
                        return blocked(reason);
                    }
                }
                prepared.payload.local = Some(local);
                // So a copy kept after a failed send holds the same files.
                adopt_staged(svc, session, &mut prepared);
            }
            Err(reason) => return blocked(reason),
        }
    } else if !prepared.selected.is_empty() {
        adopt_staged(svc, session, &mut prepared);
        match zip_selected(svc, &prepared) {
            Ok((bytes, notes)) => {
                prepared.notes.extend(notes);
                prepared.payload.files_zip = Some(Attachment {
                    name: "files.zip".into(),
                    mime: "application/zip".into(),
                    data: bytes,
                });
            }
            Err(e) => return blocked(tf("The ticked files cannot be zipped: {e}", &[("e", &e)])),
        }
    }

    let safe = svc.store.load_or_default::<Safe>().unwrap_or_default();
    let policy = RetryPolicy {
        max_retries: safe.max_retries,
        ..RetryPolicy::default()
    };
    let timeout = Duration::from_secs(u64::from(safe.timeout_secs));
    let progress = Progress::new();
    let began = std::time::Instant::now();

    let RetryResult { result, attempts } = {
        let mut op = |_attempt: u32| {
            svc.connections.with_ctx(
                &connection_id,
                &connection,
                svc.browser,
                svc.deliver,
                &progress,
                timeout,
                svc.cancelled,
                |connector, ctx| connector.send(ctx, &prepared.payload),
            )
        };
        run_with_retry(&policy, sleep, svc.cancelled, &mut op)
    };

    match result {
        Ok(outcome) => {
            tracing::info!(
                connection = %connection_id,
                attempts,
                ms = began.elapsed().as_millis() as u64,
                "share sent"
            );
            // A share to an existing Claude chat makes it the most recent one.
            if let Some(chat) = prepared.payload.value("chat").filter(|c| *c != "new") {
                crate::chats::touch(svc.store, chat, crate::connections::unix_now());
            }
            let mut notes = prepared.notes.clone();
            notes.extend(outcome.notes);
            ShareResult::Sent {
                summary: outcome.summary,
                url: outcome.url,
                notes,
                close: prepared.close,
                place: outcome.place,
            }
        }
        Err(err) => {
            tracing::warn!(
                connection = %connection_id,
                attempts,
                ms = began.elapsed().as_millis() as u64,
                failure = err.kind.label(),
                "share failed: {}",
                err.message
            );
            let reconnect = err.kind.needs_reconnect();
            if reconnect {
                svc.connections.mark_expired(&connection_id);
            }
            let saved = keep_a_copy(svc, picker, &prepared, &session.view, &safe, &err, attempts);
            ShareResult::Failed {
                label: cargoframe_i18n::t(err.kind.label()).to_string(),
                message: err.message,
                reconnect,
                attempts,
                saved,
            }
        }
    }
}

#[cfg(test)]
#[path = "../share_tests.rs"]
mod tests;

//! Items (shortcuts, layouts, data rules, field fills), layout templates, export and import of settings.

use super::*;

#[tauri::command]
pub fn list_items(state: State<'_, AppState>, kind: ItemKind) -> Result<ItemList, String> {
    items::list(&state.store, kind)
}

#[tauri::command]
pub fn save_item(
    app: AppHandle,
    state: State<'_, AppState>,
    kind: ItemKind,
    id: String,
    item: serde_json::Value,
) -> Result<(), String> {
    items::save(&state.store, kind, &id, item)?;
    match kind {
        ItemKind::Trigger => crate::triggers::reload(&app),
        // Settings (an address, a project) may have changed: forget what was cached.
        ItemKind::Connection => state.connections.invalidate(&id),
        _ => {}
    }
    Ok(())
}

#[tauri::command]
pub async fn delete_item(app: AppHandle, kind: ItemKind, id: String) -> Result<(), String> {
    // off the main thread: the credential store may wait (a locked keyring asks to unlock)
    let worker = app.clone();
    blocking(move || {
        let state = worker.state::<AppState>();
        if kind == ItemKind::Connection {
            // the file first: the organisation's connection is refused there, its sign-in kept
            let kind_of = state.connections.load_saved(&state.store, &id).ok();
            items::delete(&state.store, kind, &id)?;
            // then its passwords and tokens, out of the credential store
            match kind_of {
                Some(c) => state.connections.forget_secrets(&id, c.settings.kind()),
                None => state.connections.forget_all_secrets(&state.store, &id),
            }
            return Ok(());
        }
        items::delete(&state.store, kind, &id)
    })
    .await??;
    if kind == ItemKind::Trigger {
        // the shortcuts are registered on the main thread
        let main = app.clone();
        app.run_on_main_thread(move || crate::triggers::reload(&main))
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
pub fn new_item_id(
    state: State<'_, AppState>,
    kind: ItemKind,
    name: String,
) -> Result<String, String> {
    items::new_id(&state.store, kind, &name)
}

/// The builder's status chips for a layout that may not be saved yet.
#[tauri::command]
pub async fn validate_layout(app: AppHandle, layout: Layout) -> Result<Vec<IssueView>, String> {
    // off the main thread: knowing whether a connection is signed in reads the credential store
    blocking(move || {
        let state = app.state::<AppState>();
        let registry = AppRegistry::from_store(&state.store, &state.connections);
        issue_views(&validate(&layout.with_destinations(), &registry))
    })
    .await
}

/// What each sharing button of a layout does with the other blocks, for the builder: which it
/// sends, which its destination cannot take (and why), and what the destination can take at all.
/// Asked of the same code the share uses, so the builder never keeps a table of its own.
#[tauri::command]
pub async fn button_reach(
    app: AppHandle,
    layout: Layout,
) -> Result<std::collections::BTreeMap<String, cargoframe_layout::Reach>, String> {
    blocking(move || {
        let state = app.state::<AppState>();
        let registry = AppRegistry::from_store(&state.store, &state.connections);
        tools::button_reach(&layout.with_destinations(), &registry)
    })
    .await
}

// ----- layout templates -----

/// A starting point for a layout, as the list shows it.
#[derive(Serialize)]
pub struct TemplateView {
    key: String,
    name: String,
    description: String,
    /// The service (`jira`, `x`, `custom`, `pack:gitlab`...); `None` for the one that saves
    /// locally.
    service: Option<String>,
}

/// The ready-made layouts, one or two for each kind of destination.
#[tauri::command]
pub fn list_layout_templates(state: State<'_, AppState>) -> Vec<TemplateView> {
    let debug = crate::debug::is_on(&state.store);
    templates::TEMPLATES
        .iter()
        // the CargoFrame bug report is for debug mode
        .filter(|t| debug || t.key != "cargoframe-report")
        // a service this build leaves out has no templates either
        .filter(|t| {
            t.service.is_none_or(|k| {
                crate::connections::kind_of_layout(k).is_some_and(cargoframe_connectors::available)
            })
        })
        .map(|t| TemplateView {
            key: t.key.into(),
            name: cargoframe_i18n::t(t.name).into(),
            description: cargoframe_i18n::t(t.description).into(),
            service: t.service.map(|k| ConnectionKind::key(k).to_string()),
        })
        .chain(crate::packs::templates().into_iter().map(|p| TemplateView {
            key: p.key,
            name: p.name,
            description: p.description,
            service: Some(p.service),
        }))
        .collect()
}

/// A template as an unsaved layout for one of the person's connections. Nothing is written:
/// saving it from the builder makes a copy and the template stays as it is.
#[tauri::command]
pub fn layout_from_template(
    state: State<'_, AppState>,
    key: String,
    connection_id: Option<String>,
) -> Result<Layout, String> {
    let connection_id = connection_id.filter(|c| !c.trim().is_empty());
    if key.starts_with("pack:") {
        let c = connection_id.ok_or(t(
            "A connector's template needs a connection to be built for",
        ))?;
        let connection = state.connections.load_saved(&state.store, &c)?;
        return crate::packs::template_layout(&key, &connection, &c)
            .ok_or_else(|| t("That template could not be built").into());
    }
    let info = templates::info(&key).ok_or(t("That template does not exist"))?;
    if let Some(c) = &connection_id {
        let known = cargoframe_config::valid_id(c)
            && state
                .store
                .list_ids(cargoframe_config::Kind::Connections)
                .map_err(|e| e.to_string())?
                .contains(c);
        if !known {
            return Err(t("That connection does not exist").into());
        }
    }
    if info.service.is_some() && connection_id.is_none() {
        return Err(tf(
            "\u{201c}{name}\u{201d} needs a connection to be built for",
            &[("name", &info.name)],
        ));
    }
    templates::build(&key, connection_id.as_deref())
        .ok_or_else(|| t("That template could not be built").into())
}

// ----- export and import of settings -----

/// Ask where to save, then write the chosen layouts, data rules and info types there. `None`
/// when the person cancels the dialog. The file holds no connection, secret or shortcut.
#[tauri::command]
pub async fn export_settings(
    app: AppHandle,
    selection: Vec<transfer::Selection>,
) -> Result<Option<String>, String> {
    blocking(move || {
        let state = app.state::<AppState>();
        let m = session::now();
        let stamp = format!(
            "{:04}-{:02}-{:02} {:02}:{:02}",
            m.year, m.month, m.day, m.hour, m.minute
        );
        let text = transfer::export(&state.store, &selection, &stamp)?;
        let Some(path) = app
            .dialog()
            .file()
            .set_title(t("Export settings"))
            .set_file_name(format!(
                "cargoframe-settings-{:04}-{:02}-{:02}.json",
                m.year, m.month, m.day
            ))
            .add_filter(t("CargoFrame settings"), &["json"])
            .blocking_save_file()
            .and_then(|p| p.into_path().ok())
        else {
            return Ok(None);
        };
        std::fs::write(&path, text)
            .map_err(|e| tf("The file could not be written: {e}", &[("e", &e)]))?;
        Ok(Some(path.display().to_string()))
    })
    .await?
}

/// What the import window shows after a file is opened.
#[derive(Serialize)]
pub struct ImportPreview {
    file_name: String,
    items: Vec<transfer::PreviewItem>,
}

/// Ask for a settings file, read and check it, and say what is in it. Nothing is changed yet.
/// `None` when the person cancels the dialog.
#[tauri::command]
pub async fn open_import(app: AppHandle) -> Result<Option<ImportPreview>, String> {
    blocking(move || {
        let state = app.state::<AppState>();
        let Some(path) = app
            .dialog()
            .file()
            .set_title(t("Import settings"))
            .add_filter(t("CargoFrame settings"), &["json"])
            .blocking_pick_file()
            .and_then(|p| p.into_path().ok())
        else {
            return Ok(None);
        };
        let size = std::fs::metadata(&path)
            .map_err(|e| tf("The file could not be read: {e}", &[("e", &e)]))?
            .len();
        if size > transfer::MAX_FILE_BYTES {
            return Err(t("This file is too large to be a CargoFrame settings file").to_string());
        }
        let text = std::fs::read_to_string(&path)
            .map_err(|_| t("The file could not be read as text").to_string())?;
        let entries = transfer::parse(&text)?;
        let items = transfer::preview(&state.store, &entries);
        state.set_pending_import(Some(entries));
        let file_name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        Ok(Some(ImportPreview { file_name, items }))
    })
    .await?
}

/// Bring in what the person picked from the file opened last, each item skipped, replaced or
/// kept as a copy.
#[tauri::command]
pub async fn apply_import(
    app: AppHandle,
    picks: Vec<transfer::Pick>,
) -> Result<transfer::Report, String> {
    blocking(move || {
        let state = app.state::<AppState>();
        let entries = state
            .take_pending_import()
            .ok_or(t("Open a settings file first"))?;
        let report = transfer::apply(&state.store, &entries, &picks);
        // A connection replaced by one from the file is someone else's settings now (another
        // site, perhaps): the sign-in kept here must not go to it. Add yours, as the file says.
        for done in &report.imported {
            if done.group == transfer::Group::Connections {
                let replaced = picks
                    .iter()
                    .any(|p| p.id == done.id && matches!(p.action, transfer::Action::Replace));
                if replaced {
                    state.connections.forget_all_secrets(&state.store, &done.id);
                }
            }
        }
        Ok(report)
    })
    .await?
}

/// Forget the opened file without importing anything.
#[tauri::command]
pub fn discard_import(state: State<'_, AppState>) {
    state.set_pending_import(None);
}

/// Built-in variables and one per data rule, for the variable picker.
#[tauri::command]
pub fn list_variables(state: State<'_, AppState>) -> Vec<VariableInfo> {
    tools::variables(&state.store)
}

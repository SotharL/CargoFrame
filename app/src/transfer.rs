//! Export and import groups of settings: layouts, data rules, info types and connections, in one
//! file.
//!
//! A connection goes as its settings only (the site, the repository, the channels' names): its
//! tokens, passwords and sign-ins live in the credential store and never reach the file (#93),
//! and neither does who signs in (an e-mail, a handle, an API key a pack marks personal, a header
//! or an address that carries a sign-in, 0.9.4); the import says to add them. Shortcuts are never in it. So a file is safe to hand to a
//! colleague or keep in a repository. A layout or an info type names the connection it uses;
//! the import says when the other computer has no such connection.
//!
//! Importing is two steps so nothing changes until the person has seen what is in the file:
//! [`parse`] reads and checks every item and [`preview`] describes it (new, or already here);
//! [`apply`] then writes what the person picked, each item as `skip`, `replace` or `copy`.
//! Every item goes through the same checks as one typed into Settings.

use crate::items::{self, ItemKind};
use cargoframe_config::{valid_id, InfoType, Kind, Store};
use cargoframe_i18n::{t, tf};
use cargoframe_layout::{BlockKind, DropdownSource, Layout, ValueSource};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

pub const FORMAT: &str = "cargoframe-settings";
pub const VERSION: u32 = 1;
/// A settings file is text a person made; this is far more than any real one.
pub const MAX_FILE_BYTES: u64 = 4 * 1024 * 1024;
const MAX_ITEMS_PER_GROUP: usize = 500;

/// The groups a file can hold, named as they are in the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Group {
    Layouts,
    Rules,
    Infotypes,
    Connections,
}

impl Group {
    pub fn item_kind(self) -> ItemKind {
        match self {
            Group::Layouts => ItemKind::Layout,
            Group::Rules => ItemKind::Rule,
            Group::Infotypes => ItemKind::InfoType,
            Group::Connections => ItemKind::Connection,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Group::Layouts => cargoframe_i18n::t("layout"),
            Group::Rules => cargoframe_i18n::t("data rule"),
            Group::Infotypes => cargoframe_i18n::t("info type"),
            Group::Connections => cargoframe_i18n::t("connection"),
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
struct SettingsFile {
    format: String,
    version: u32,
    /// Which CargoFrame wrote it, for the curious.
    app_version: String,
    /// Local time of the export, as written by the caller.
    exported: String,
    groups: BTreeMap<Group, BTreeMap<String, Value>>,
}

/// What to export: some items of a group, by id.
#[derive(Debug, Clone, Deserialize)]
pub struct Selection {
    pub group: Group,
    pub ids: Vec<String>,
}

/// The text of a settings file holding the selected items. An id that does not exist is
/// reported, not skipped silently.
pub fn export(store: &Store, selection: &[Selection], exported: &str) -> Result<String, String> {
    let mut groups: BTreeMap<Group, BTreeMap<String, Value>> = BTreeMap::new();
    for pick in selection {
        if pick.ids.is_empty() {
            continue;
        }
        let list = items::list(store, pick.group.item_kind())?;
        let have: BTreeMap<&str, &Value> = list
            .items
            .iter()
            .map(|e| (e.id.as_str(), &e.item))
            .collect();
        let out = groups.entry(pick.group).or_default();
        for id in &pick.ids {
            let Some(item) = have.get(id.as_str()) else {
                return Err(tf(
                    "The {group} \u{201c}{id}\u{201d} does not exist any more",
                    &[("group", &pick.group.label()), ("id", &id)],
                ));
            };
            let mut item = (*item).clone();
            if let Some(map) = item.as_object_mut() {
                map.insert(
                    "schema_version".into(),
                    Value::from(pick.group.item_kind().schema()),
                );
            }
            if pick.group == Group::Connections {
                let personal = personal_of_pack(&item);
                shareable(&mut item, &personal);
            }
            out.insert(id.clone(), item);
        }
    }
    groups.retain(|_, items| !items.is_empty());
    if groups.is_empty() {
        return Err(t("Choose something to export").into());
    }
    let file = SettingsFile {
        format: FORMAT.to_string(),
        version: VERSION,
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        exported: exported.to_string(),
        groups,
    };
    serde_json::to_string_pretty(&file).map_err(|e| e.to_string())
}

/// The settings a connection's pack marks personal, by key (lower case).
fn personal_of_pack(item: &Value) -> BTreeSet<String> {
    item.get("pack")
        .and_then(Value::as_str)
        .map(cargoframe_connectors::pack::personal_keys)
        .unwrap_or_default()
        .iter()
        .map(|k| k.to_ascii_lowercase())
        .collect()
}

/// What a connection's settings keep that is not for someone else: its secrets are in the
/// credential store, but a field named like one is taken out all the same, at any depth, with
/// what identifies the person or how they sign in (an e-mail, a handle, an account), a header
/// that carries a sign-in, and the user name, password or key written into an address. `extra`:
/// the settings a connector pack marks personal (Trello's API key). The import asks for them.
fn shareable(v: &mut Value, extra: &BTreeSet<String>) {
    const DROP: [&str; 16] = [
        "token",
        "secret",
        "password",
        "client_secret",
        "api_key",
        "access_token",
        "refresh_token",
        "app_password",
        "email",
        "handle",
        "username",
        "user",
        "login",
        "account",
        "account_id",
        "user_id",
    ];
    match v {
        Value::Object(o) => {
            o.retain(|k, _| {
                let k = k.to_ascii_lowercase();
                !DROP.contains(&k.as_str()) && !extra.contains(&k)
            });
            // a header as {name, value}: Authorization, X-Api-Key, Cookie... keeps its name only
            let signs_in = o.get("name").and_then(Value::as_str).is_some_and(|n| {
                let n = n.to_ascii_lowercase();
                [
                    "auth", "token", "key", "secret", "cookie", "session", "password",
                ]
                .iter()
                .any(|w| n.contains(w))
            });
            if signs_in && o.contains_key("value") {
                o.insert("value".into(), Value::String(String::new()));
            }
            o.values_mut().for_each(|v| shareable(v, extra));
        }
        Value::Array(a) => a.iter_mut().for_each(|v| shareable(v, extra)),
        Value::String(s) => {
            if let Some(clean) = cargoframe_net::without_credentials(s) {
                *s = clean;
            }
        }
        _ => {}
    }
}

/// One item read from a file, already checked.
#[derive(Debug, Clone)]
pub struct Entry {
    pub group: Group,
    pub id: String,
    pub item: Value,
    /// Why it cannot be imported, in words.
    pub error: Option<String>,
}

impl Entry {
    fn name(&self) -> String {
        self.item
            .get("name")
            .and_then(Value::as_str)
            .filter(|n| !n.trim().is_empty())
            .unwrap_or(&self.id)
            .to_string()
    }
}

/// Read and check a settings file. Errors when it is not one of ours; an item that is wrong
/// is kept with its reason so the preview can show it.
pub fn parse(text: &str) -> Result<Vec<Entry>, String> {
    if text.len() as u64 > MAX_FILE_BYTES {
        return Err(t("This file is too large to be a CargoFrame settings file").into());
    }
    let value: Value = serde_json::from_str(text.strip_prefix('\u{feff}').unwrap_or(text))
        .map_err(|_| {
            t("This is not a CargoFrame settings file (it is not valid JSON)").to_string()
        })?;
    match value.get("format").and_then(Value::as_str) {
        Some(FORMAT) => {}
        _ => return Err(t("This is not a CargoFrame settings file").into()),
    }
    match value.get("version").and_then(Value::as_u64) {
        Some(v) if v == u64::from(VERSION) => {}
        Some(v) if v > u64::from(VERSION) => {
            return Err(
                t("This file was made by a newer CargoFrame. Update CargoFrame to read it").into(),
            )
        }
        _ => return Err(t("This settings file has no readable version").into()),
    }
    let groups = value
        .get("groups")
        .and_then(Value::as_object)
        .ok_or(t("This settings file holds no groups"))?;
    let mut out = Vec::new();
    for (name, items) in groups {
        // A group this CargoFrame does not know is left alone, not an error: a newer one may
        // have added more.
        let Ok(group) = serde_json::from_value::<Group>(Value::String(name.clone())) else {
            continue;
        };
        let items = items.as_object().ok_or_else(|| {
            tf(
                "The group \u{201c}{name}\u{201d} is not a list of items",
                &[("name", &name)],
            )
        })?;
        if items.len() > MAX_ITEMS_PER_GROUP {
            return Err(tf(
                "The group \u{201c}{name}\u{201d} holds more than {MAX_ITEMS_PER_GROUP} items",
                &[
                    ("name", &name),
                    ("MAX_ITEMS_PER_GROUP", &MAX_ITEMS_PER_GROUP),
                ],
            ));
        }
        for (id, item) in items {
            let error = items::validate_imported(group.item_kind(), id, item).err();
            out.push(Entry {
                group,
                id: id.clone(),
                item: item.clone(),
                error,
            });
        }
    }
    if out.is_empty() {
        return Err(t(
            "This settings file holds no layouts, data rules, info types or connections",
        )
        .into());
    }
    out.sort_by(|a, b| (a.group, &a.id).cmp(&(b.group, &b.id)));
    Ok(out)
}

/// One line of the import preview.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct PreviewItem {
    pub group: Group,
    pub id: String,
    pub name: String,
    /// An item with this id is already here.
    pub exists: bool,
    /// What the one already here is called.
    pub existing_name: Option<String>,
    /// Set when the item cannot be imported at all.
    pub error: Option<String>,
    /// Things worth knowing that do not stop the import.
    pub notes: Vec<String>,
    /// Whether "import as a copy" is possible (not for data rules: layouts name them by id).
    pub can_copy: bool,
}

/// Describe every entry against what is on this computer.
pub fn preview(store: &Store, entries: &[Entry]) -> Vec<PreviewItem> {
    let local_connections: BTreeSet<String> = store
        .list_ids(Kind::Connections)
        .unwrap_or_default()
        .into_iter()
        .collect();
    let local_rules: BTreeSet<String> = store
        .list_ids(Kind::Rules)
        .unwrap_or_default()
        .into_iter()
        .collect();
    let incoming_rules: BTreeSet<&str> = entries
        .iter()
        .filter(|e| e.group == Group::Rules && e.error.is_none())
        .map(|e| e.id.as_str())
        .collect();
    entries
        .iter()
        .map(|e| {
            let existing = items::list(store, e.group.item_kind())
                .ok()
                .and_then(|l| l.items.into_iter().find(|x| x.id == e.id));
            let mut notes = Vec::new();
            if e.error.is_none() {
                match e.group {
                    Group::Layouts => {
                        if let Ok(layout) = serde_json::from_value::<Layout>(e.item.clone()) {
                            let (connections, rules) = layout_references(&layout);
                            for c in connections.difference(&local_connections) {
                                notes.push(tf("Uses the connection \u{201c}{c}\u{201d}, which is not on this computer: its button reads \u{201c}Save locally\u{201d} until you add one with that name", &[("c", &c)]));
                            }
                            for r in rules {
                                if !local_rules.contains(&r) && !incoming_rules.contains(r.as_str())
                                {
                                    notes.push(tf("Reads the data rule \u{201c}{r}\u{201d}, which does not exist here", &[("r", &r)]));
                                }
                            }
                        }
                    }
                    Group::Infotypes => {
                        if let Ok(t) = serde_json::from_value::<InfoType>(e.item.clone()) {
                            if !local_connections.contains(&t.connection_id) {
                                notes.push(tf("Belongs to the connection \u{201c}{connection_id}\u{201d}, which is not on this computer", &[("connection_id", &t.connection_id)]));
                            }
                        }
                    }
                    Group::Rules => {}
                    // the settings came, not the sign-in
                    Group::Connections => notes.push(t("Its sign-in is not in the file, nor whose it is (e-mail address, handle): add yours in Connections after the import").into()),
                }
            }
            PreviewItem {
                group: e.group,
                id: e.id.clone(),
                name: e.name(),
                exists: existing.is_some(),
                existing_name: existing.as_ref().map(|x| {
                    x.item
                        .get("name")
                        .and_then(Value::as_str)
                        .unwrap_or(&x.id)
                        .to_string()
                }),
                error: e.error.clone(),
                notes,
                // layouts and field fills name data rules and connections by their id
                can_copy: !matches!(e.group, Group::Rules | Group::Connections),
            }
        })
        .collect()
}

/// The connections a layout names and the data rules its sharing buttons read.
fn layout_references(layout: &Layout) -> (BTreeSet<String>, BTreeSet<String>) {
    let mut connections = BTreeSet::new();
    let mut rules = BTreeSet::new();
    for block in &layout.blocks {
        match &block.kind {
            BlockKind::SharingButton(b) => {
                if let Some(c) = &b.connection_id {
                    connections.insert(c.clone());
                }
                for m in &b.mappings {
                    if let ValueSource::Rule(id) = &m.source {
                        rules.insert(id.clone());
                    }
                }
            }
            BlockKind::Dropdown(d) => {
                if let DropdownSource::WebApi { connection_id, .. } = &d.source {
                    connections.insert(connection_id.clone());
                }
            }
            _ => {}
        }
    }
    (connections, rules)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    Skip,
    /// Write it under its own id, replacing the one that is here (if any).
    Replace,
    /// Write it under a new id and leave the one that is here alone.
    Copy,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Pick {
    pub group: Group,
    pub id: String,
    pub action: Action,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Imported {
    pub group: Group,
    /// The id it was written under (a copy gets a new one).
    pub id: String,
    pub name: String,
    pub copy: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq, Default)]
pub struct Report {
    pub imported: Vec<Imported>,
    pub skipped: usize,
    /// Items that could not be written, with the reason.
    pub failed: Vec<String>,
}

/// Write what the person picked. Each item is checked again as it is written; one that fails
/// never stops the rest.
pub fn apply(store: &Store, entries: &[Entry], picks: &[Pick]) -> Report {
    let mut report = Report::default();
    let mut done = BTreeSet::new();
    for pick in picks {
        if !done.insert((pick.group, pick.id.clone())) {
            continue;
        }
        if pick.action == Action::Skip {
            report.skipped += 1;
            continue;
        }
        let Some(entry) = entries
            .iter()
            .find(|e| e.group == pick.group && e.id == pick.id)
        else {
            report.failed.push(tf(
                "\u{201c}{id}\u{201d} is not in the file",
                &[("id", &pick.id)],
            ));
            continue;
        };
        if let Some(why) = &entry.error {
            report
                .failed
                .push(format!("\u{201c}{}\u{201d}: {why}", entry.name()));
            continue;
        }
        let kind = entry.group.item_kind();
        let (id, item, copy) = match pick.action {
            Action::Replace => (entry.id.clone(), entry.item.clone(), false),
            Action::Copy => {
                if matches!(entry.group, Group::Rules | Group::Connections) {
                    report.failed.push(tf("\u{201c}{entry}\u{201d}: a data rule or a connection cannot be imported as a copy, because layouts refer to it by its id", &[("entry", &entry.name())]));
                    continue;
                }
                let id = match items::new_id(store, kind, &entry.name()) {
                    Ok(id) => id,
                    Err(e) => {
                        report
                            .failed
                            .push(format!("\u{201c}{}\u{201d}: {e}", entry.name()));
                        continue;
                    }
                };
                let mut item = entry.item.clone();
                if let Some(o) = item.as_object_mut() {
                    let name = format!("{} (imported)", entry.name());
                    o.insert("name".into(), Value::String(name));
                }
                (id, item, true)
            }
            Action::Skip => unreachable!("handled above"),
        };
        if !valid_id(&id) {
            report.failed.push(tf(
                "\u{201c}{entry}\u{201d}: the id is not usable",
                &[("entry", &entry.name())],
            ));
            continue;
        }
        let name = item
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or(&id)
            .to_string();
        match items::save_imported(store, kind, &id, item) {
            Ok(()) => report.imported.push(Imported {
                group: entry.group,
                id,
                name,
                copy,
            }),
            Err(e) => report
                .failed
                .push(format!("\u{201c}{}\u{201d}: {e}", entry.name())),
        }
    }
    report
}

#[cfg(test)]
mod tests {
    use super::*;
    use cargoframe_config::Dirs;
    use serde_json::json;

    fn store() -> (tempfile::TempDir, Store) {
        let d = tempfile::tempdir().unwrap();
        let s = Store::new(Dirs::under(d.path()));
        (d, s)
    }

    fn rule(name: &str) -> Value {
        json!({"name": name, "file": "about.txt", "values": [{"key": "version", "name": "Version", "find": {"type": "pick", "lines_with": "version:"}}]})
    }

    fn layout(name: &str, connection: &str) -> Value {
        json!({"id": "", "name": name, "blocks": [
            {"id": "s", "rect": {"x":0,"y":0,"w":6,"h":1}, "type": "sharing_button",
             "label": "Send", "connection_id": connection,
             "mappings": [{"field": "build", "source": {"kind": "rule", "value": "version"}}]}
        ]})
    }

    fn info(connection: &str) -> Value {
        json!({"name": "Priority", "connection_id": connection, "field": "priority", "kind": "text"})
    }

    fn seed(s: &Store) {
        items::save(s, ItemKind::Rule, "version", rule("Version")).unwrap();
        items::save(
            s,
            ItemKind::Layout,
            "bug",
            layout("Bug report", "work-jira"),
        )
        .unwrap();
        items::save(s, ItemKind::InfoType, "prio", info("work-jira")).unwrap();
    }

    fn everything() -> Vec<Selection> {
        vec![
            Selection {
                group: Group::Layouts,
                ids: vec!["bug".into()],
            },
            Selection {
                group: Group::Rules,
                ids: vec!["version".into()],
            },
            Selection {
                group: Group::Infotypes,
                ids: vec!["prio".into()],
            },
        ]
    }

    /// A file exported by an older CargoFrame (its items with no version) is brought up to date as
    /// it is imported, like a file read from the folder; one exported now says its items' version,
    /// so an import does not do it twice (#178).
    #[test]
    fn an_older_export_is_imported_in_the_short_writing() {
        let (_d, s) = store();
        let mut old = layout("Old report", "");
        old["blocks"].as_array_mut().unwrap().push(
            json!({"id": "t", "type": "text", "title": "Text", "rect": {"x":0,"y":1,"w":6,"h":2},
                         "default_text": "Build {{rule.version}} of {{app.exe}}"}),
        );
        let file =
            json!({"format": FORMAT, "version": VERSION, "groups": {"layouts": {"old": old}}});
        let entries = parse(&file.to_string()).unwrap();
        let report = apply(
            &s,
            &entries,
            &[Pick {
                group: Group::Layouts,
                id: "old".into(),
                action: Action::Replace,
            }],
        );
        assert!(report.failed.is_empty(), "{:?}", report.failed);
        let saved: cargoframe_layout::Layout = s.load_item(Kind::Layouts, "old").unwrap().unwrap();
        let text = serde_json::to_value(&saved).unwrap()["blocks"][1]["default_text"].clone();
        assert_eq!(text, "Build {version} of {app.exe}");
        // exported again, the item says its version
        let again = export(
            &s,
            &[Selection {
                group: Group::Layouts,
                ids: vec!["old".into()],
            }],
            "now",
        )
        .unwrap();
        let v: Value = serde_json::from_str(&again).unwrap();
        assert_eq!(
            v["groups"]["layouts"]["old"]["schema_version"],
            cargoframe_layout::SCHEMA_VERSION
        );
    }

    #[test]
    fn an_export_holds_the_chosen_items_and_nothing_else() {
        let (_d, s) = store();
        seed(&s);
        items::save(&s, ItemKind::Rule, "other", rule("Other")).unwrap();
        // A connection and a trigger exist, and must not be in the file.
        items::save(
            &s,
            ItemKind::Connection,
            "work-jira",
            json!({"name": "Work", "kind": "jira", "site_url": "https://a.atlassian.net", "email": "me@a.com"}),
        )
        .unwrap();
        items::save(&s, ItemKind::Trigger, "t", json!({"name": "T"})).unwrap();

        let text = export(&s, &everything(), "2026-10-23 12:00").unwrap();
        let v: Value = serde_json::from_str(&text).unwrap();
        // a connection goes only when it is chosen
        assert!(v["groups"].get("connections").is_none());
        assert_eq!(v["format"], FORMAT);
        assert_eq!(v["version"], VERSION);
        assert_eq!(v["groups"].as_object().unwrap().len(), 3);
        assert!(v["groups"]["rules"].get("version").is_some());
        assert!(
            v["groups"]["rules"].get("other").is_none(),
            "only what was chosen"
        );
        assert!(!text.contains("atlassian"), "no connection settings");
        assert!(!text.contains("\"triggers\""));
    }

    #[test]
    fn a_connection_goes_as_its_settings_without_a_secret_and_comes_back_asking_for_one() {
        let (_d, s) = store();
        items::save(
            &s,
            ItemKind::Connection,
            "work-jira",
            json!({"name": "Work", "kind": "jira", "site_url": "https://a.atlassian.net", "email": "me@a.com"}),
        )
        .unwrap();
        // the token is in the credential store, never in the settings file
        let pick = [Selection {
            group: Group::Connections,
            ids: vec!["work-jira".into()],
        }];
        let text = export(&s, &pick, "x").unwrap();
        let v: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(
            v["groups"]["connections"]["work-jira"]["site_url"],
            "https://a.atlassian.net"
        );
        // who signs in never travels either (0.9.4)
        assert!(
            v["groups"]["connections"]["work-jira"]
                .get("email")
                .is_none(),
            "{text}"
        );
        let mut sneaky = json!({
            "name": "x", "nested": [{"Token": "t", "keep": 1}], "client_secret": "s",
            "handle": "me.bsky.social", "values": {"email": "me@a.com", "key": "k", "board": "b"},
            "headers": [{"name": "Authorization", "value": "Bearer x"}, {"name": "Accept", "value": "json"}],
            "base_url": "https://me:pw@api.acme.com/v1?api_key=k&team=7",
        });
        shareable(&mut sneaky, &["key".to_string()].into());
        assert_eq!(
            sneaky,
            json!({
                "name": "x", "nested": [{"keep": 1}], "values": {"board": "b"},
                "headers": [{"name": "Authorization", "value": ""}, {"name": "Accept", "value": "json"}],
                "base_url": "https://api.acme.com/v1?team=7",
            })
        );

        let (_d2, to) = store();
        let entries = parse(&text).unwrap();
        let shown = preview(&to, &entries);
        assert!(!shown[0].can_copy);
        assert!(
            shown[0].notes.iter().any(|n| n.contains("e-mail")),
            "{:?}",
            shown[0].notes
        );
        let report = apply(
            &to,
            &entries,
            &[Pick {
                group: Group::Connections,
                id: "work-jira".into(),
                action: Action::Replace,
            }],
        );
        assert_eq!(report.imported.len(), 1, "{:?}", report.failed);
        // the colleague's own e-mail goes in, never the sender's
        let item = &items::list(&to, ItemKind::Connection).unwrap().items[0].item;
        assert_ne!(item["email"], "me@a.com");
    }

    #[test]
    fn nothing_chosen_or_an_item_that_is_gone_is_an_error() {
        let (_d, s) = store();
        seed(&s);
        assert!(export(&s, &[], "x").unwrap_err().contains("Choose"));
        let none = [Selection {
            group: Group::Rules,
            ids: vec![],
        }];
        assert!(export(&s, &none, "x").unwrap_err().contains("Choose"));
        let gone = [Selection {
            group: Group::Rules,
            ids: vec!["nope".into()],
        }];
        assert!(export(&s, &gone, "x").unwrap_err().contains("nope"));
    }

    #[test]
    fn a_file_goes_from_one_computer_to_another() {
        let (_a, from) = store();
        seed(&from);
        let text = export(&from, &everything(), "now").unwrap();

        let (_b, to) = store();
        let entries = parse(&text).unwrap();
        assert_eq!(entries.len(), 3);
        assert!(entries.iter().all(|e| e.error.is_none()));
        let shown = preview(&to, &entries);
        assert!(shown.iter().all(|p| !p.exists));
        let picks: Vec<Pick> = entries
            .iter()
            .map(|e| Pick {
                group: e.group,
                id: e.id.clone(),
                action: Action::Replace,
            })
            .collect();
        let report = apply(&to, &entries, &picks);
        assert_eq!(report.imported.len(), 3, "{report:?}");
        assert!(report.failed.is_empty());
        assert_eq!(
            items::list(&to, ItemKind::Layout).unwrap().items[0].id,
            "bug"
        );
        assert_eq!(
            items::list(&to, ItemKind::Rule).unwrap().items[0].item["name"],
            "Version"
        );
        assert_eq!(
            items::list(&to, ItemKind::InfoType).unwrap().items[0].item["connection_id"],
            "work-jira"
        );
    }

    #[test]
    fn the_preview_says_what_exists_and_what_is_missing_here() {
        let (_a, from) = store();
        seed(&from);
        let entries = parse(&export(&from, &everything(), "now").unwrap()).unwrap();

        let (_b, to) = store();
        items::save(
            &to,
            ItemKind::Layout,
            "bug",
            layout("My own bug layout", "x"),
        )
        .unwrap();
        let shown = preview(&to, &entries);
        let bug = shown.iter().find(|p| p.group == Group::Layouts).unwrap();
        assert!(bug.exists && bug.can_copy);
        assert_eq!(bug.existing_name.as_deref(), Some("My own bug layout"));
        // The connection and the rule it reads are not here; the rule is in the file, so only
        // the connection is reported.
        assert_eq!(bug.notes.len(), 1, "{:?}", bug.notes);
        assert!(bug.notes[0].contains("work-jira"));
        let prio = shown.iter().find(|p| p.group == Group::Infotypes).unwrap();
        assert!(prio.notes[0].contains("work-jira"));
        let rule = shown.iter().find(|p| p.group == Group::Rules).unwrap();
        assert!(!rule.can_copy);

        // Without the rule in the file, the layout warns about it too.
        let only_layout: Vec<Entry> = entries
            .iter()
            .filter(|e| e.group == Group::Layouts)
            .cloned()
            .collect();
        let shown = preview(&to, &only_layout);
        assert!(
            shown[0].notes.iter().any(|n| n.contains("data rule")),
            "{:?}",
            shown[0].notes
        );
    }

    #[test]
    fn replace_overwrites_copy_keeps_both_and_skip_leaves_it() {
        let (_a, from) = store();
        seed(&from);
        let entries = parse(&export(&from, &everything(), "now").unwrap()).unwrap();

        let (_b, to) = store();
        items::save(&to, ItemKind::Layout, "bug", layout("Mine", "x")).unwrap();
        items::save(&to, ItemKind::Rule, "version", rule("Mine too")).unwrap();
        let pick = |g, a| Pick {
            group: g,
            id: match g {
                Group::Layouts => "bug",
                Group::Rules => "version",
                Group::Infotypes | Group::Connections => "prio",
            }
            .into(),
            action: a,
        };

        let report = apply(
            &to,
            &entries,
            &[
                pick(Group::Layouts, Action::Copy),
                pick(Group::Rules, Action::Skip),
                pick(Group::Infotypes, Action::Replace),
            ],
        );
        assert_eq!(report.skipped, 1);
        assert_eq!(report.imported.len(), 2, "{report:?}");
        let layouts = items::list(&to, ItemKind::Layout).unwrap().items;
        assert_eq!(layouts.len(), 2);
        assert!(
            layouts
                .iter()
                .any(|l| l.id == "bug" && l.item["name"] == "Mine"),
            "the original is untouched"
        );
        let copy = report
            .imported
            .iter()
            .find(|i| i.group == Group::Layouts)
            .unwrap();
        assert!(copy.copy && copy.id != "bug");
        assert_eq!(copy.name, "Bug report (imported)");
        assert_eq!(
            items::list(&to, ItemKind::Rule).unwrap().items[0].item["name"],
            "Mine too"
        );

        let report = apply(&to, &entries, &[pick(Group::Rules, Action::Replace)]);
        assert_eq!(report.imported.len(), 1);
        assert_eq!(
            items::list(&to, ItemKind::Rule).unwrap().items[0].item["name"],
            "Version"
        );
    }

    #[test]
    fn a_data_rule_cannot_become_a_copy() {
        let (_a, from) = store();
        seed(&from);
        let entries = parse(&export(&from, &everything(), "now").unwrap()).unwrap();
        let (_b, to) = store();
        let report = apply(
            &to,
            &entries,
            &[Pick {
                group: Group::Rules,
                id: "version".into(),
                action: Action::Copy,
            }],
        );
        assert!(report.imported.is_empty());
        assert!(report.failed[0].contains("copy"));
        assert!(items::list(&to, ItemKind::Rule).unwrap().items.is_empty());
    }

    #[test]
    fn files_that_are_not_ours_are_refused_with_a_reason() {
        for (text, why) in [
            ("not json", "not valid JSON"),
            ("{}", "not a CargoFrame settings file"),
            (
                r#"{"format":"other","version":1,"groups":{}}"#,
                "not a CargoFrame",
            ),
            (
                r#"{"format":"cargoframe-settings","version":99,"groups":{}}"#,
                "newer",
            ),
            (
                r#"{"format":"cargoframe-settings","version":1}"#,
                "no groups",
            ),
            (
                r#"{"format":"cargoframe-settings","version":1,"groups":{}}"#,
                "holds no",
            ),
            (
                r#"{"format":"cargoframe-settings","version":1,"groups":{"rules":[]}}"#,
                "not a list",
            ),
        ] {
            let e = parse(text).unwrap_err();
            assert!(e.contains(why), "{text:?}: {e}");
        }
        let big = " ".repeat(MAX_FILE_BYTES as usize + 1);
        assert!(parse(&big).unwrap_err().contains("too large"));
    }

    #[test]
    fn a_group_from_a_newer_version_is_ignored_not_fatal() {
        let text = json!({"format": FORMAT, "version": 1, "app_version": "9", "exported": "x",
            "groups": {"futuristic": {"a": {}}, "rules": {"v": rule("V")}}})
        .to_string();
        let entries = parse(&text).unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].group, Group::Rules);
    }

    #[test]
    fn a_bad_item_is_shown_with_its_reason_and_never_written() {
        let text = json!({"format": FORMAT, "version": 1, "app_version": "1", "exported": "x",
        "groups": {"rules": {
            "good": rule("Good"),
            "bad": {"name": "Bad", "file": "../secret.json", "values": [{"key": "x", "name": "X", "find": {"type": "pick", "lines_with": "x"}}]},
            "BAD ID": rule("Odd id")
        }}})
        .to_string();
        let entries = parse(&text).unwrap();
        let (_d, s) = store();
        let shown = preview(&s, &entries);
        assert_eq!(shown.iter().filter(|p| p.error.is_some()).count(), 2);
        let picks: Vec<Pick> = entries
            .iter()
            .map(|e| Pick {
                group: e.group,
                id: e.id.clone(),
                action: Action::Replace,
            })
            .collect();
        let report = apply(&s, &entries, &picks);
        assert_eq!(report.imported.len(), 1);
        assert_eq!(report.failed.len(), 2);
        let ids: Vec<String> = items::list(&s, ItemKind::Rule)
            .unwrap()
            .items
            .into_iter()
            .map(|e| e.id)
            .collect();
        assert_eq!(ids, ["good"]);
    }

    #[test]
    fn a_pick_for_something_not_in_the_file_changes_nothing() {
        let (_a, from) = store();
        seed(&from);
        let entries = parse(&export(&from, &everything(), "now").unwrap()).unwrap();
        let (_b, to) = store();
        let report = apply(
            &to,
            &entries,
            &[Pick {
                group: Group::Layouts,
                id: "../evil".into(),
                action: Action::Replace,
            }],
        );
        assert_eq!(report.imported.len(), 0);
        assert_eq!(report.failed.len(), 1);
    }

    #[test]
    fn the_same_item_picked_twice_is_written_once() {
        let (_a, from) = store();
        seed(&from);
        let entries = parse(&export(&from, &everything(), "now").unwrap()).unwrap();
        let (_b, to) = store();
        let p = Pick {
            group: Group::Infotypes,
            id: "prio".into(),
            action: Action::Replace,
        };
        let report = apply(&to, &entries, &[p.clone(), p]);
        assert_eq!(report.imported.len(), 1);
    }

    #[test]
    fn secrets_have_no_way_into_a_file() {
        // The groups there are: a connection goes as its settings (secrets are in the credential
        // store, and a field named like one is taken out); shortcuts are not among them, and a
        // file naming them is ignored.
        let groups = [
            Group::Layouts,
            Group::Rules,
            Group::Infotypes,
            Group::Connections,
        ];
        for g in groups {
            assert!(!matches!(g.item_kind(), ItemKind::Trigger));
        }
        let names: Vec<String> = groups
            .iter()
            .map(|g| {
                serde_json::to_value(g)
                    .unwrap()
                    .as_str()
                    .unwrap()
                    .to_string()
            })
            .collect();
        assert_eq!(names, ["layouts", "rules", "infotypes", "connections"]);
        let text = json!({"format": FORMAT, "version": 1, "app_version": "1", "exported": "x",
            "groups": {"connections": {"c": {"name": "C", "kind": "claude"}},
                       "triggers": {"t": {"name": "T"}},
                       "rules": {"v": rule("V")}}})
        .to_string();
        let entries = parse(&text).unwrap();
        assert_eq!(
            entries.len(),
            2,
            "the rule and the connection, not the shortcut"
        );
        assert!(entries.iter().all(|e| e.group != Group::Layouts));
    }
}

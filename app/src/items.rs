//! Reading, checking and writing the configuration items the Settings window edits: triggers,
//! layouts, data rules, info types and connections. One generic pair of functions serves all four so the
//! window needs only a handful of commands.

use cargoframe_config::{infotype, shortcut, Document, InfoType, Kind, Store, Trigger};
use cargoframe_connectors::Connection;
use cargoframe_i18n::{t, tf};
use cargoframe_layout::Layout;
use cargoframe_rules::Rule;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ItemKind {
    Trigger,
    Layout,
    Rule,
    InfoType,
    Connection,
}

impl ItemKind {
    /// The version this CargoFrame writes items of this kind in, put on each item exported so an
    /// import knows what to bring up to date (#178).
    pub fn schema(self) -> u32 {
        match self {
            ItemKind::Trigger => Trigger::SCHEMA,
            ItemKind::Layout => Layout::SCHEMA,
            ItemKind::Rule => Rule::SCHEMA,
            ItemKind::InfoType => InfoType::SCHEMA,
            ItemKind::Connection => Connection::SCHEMA,
        }
    }

    pub fn kind(self) -> Kind {
        match self {
            ItemKind::Trigger => Kind::Triggers,
            ItemKind::Layout => Kind::Layouts,
            ItemKind::Rule => Kind::Rules,
            ItemKind::InfoType => Kind::InfoTypes,
            ItemKind::Connection => Kind::Connections,
        }
    }
}

#[derive(Debug, Serialize, PartialEq)]
pub struct ItemEntry {
    pub id: String,
    pub item: Value,
    /// Set by the organisation (its managed folder): shown with a lock, never changed here.
    pub managed: bool,
}

#[derive(Debug, Serialize, Default, PartialEq)]
pub struct ItemList {
    pub items: Vec<ItemEntry>,
    /// Files that could not be read, in words. They are left untouched on disk.
    pub problems: Vec<String>,
}

fn to_entries<T: serde::Serialize>(
    loaded: cargoframe_config::Loaded<T>,
    managed: impl Fn(&str) -> bool,
    fix: impl Fn(&str, &mut Value),
) -> ItemList {
    let mut out = ItemList::default();
    for (id, item) in loaded.items {
        match serde_json::to_value(&item) {
            Ok(mut v) => {
                fix(&id, &mut v);
                let managed = managed(&id);
                out.items.push(ItemEntry {
                    id,
                    item: v,
                    managed,
                });
            }
            Err(e) => out.problems.push(format!("{id}: {e}")),
        }
    }
    out.problems
        .extend(loaded.errors.iter().map(ToString::to_string));
    out
}

pub fn list(store: &Store, kind: ItemKind) -> Result<ItemList, String> {
    let e = |e: cargoframe_config::ConfigError| e.to_string();
    let m = |id: &str| store.is_managed(kind.kind(), id);
    Ok(match kind {
        ItemKind::Trigger => to_entries(
            store.load_all::<Trigger>(Kind::Triggers).map_err(e)?,
            m,
            |_, _| {},
        ),
        ItemKind::Rule => to_entries(
            store.load_all::<Rule>(Kind::Rules).map_err(e)?,
            m,
            |_, _| {},
        ),
        ItemKind::InfoType => to_entries(
            store.load_all::<InfoType>(Kind::InfoTypes).map_err(e)?,
            m,
            |_, _| {},
        ),
        ItemKind::Connection => to_entries(
            store.load_all::<Connection>(Kind::Connections).map_err(e)?,
            m,
            |_, _| {},
        ),
        // A layout's id is its file name, whatever the file says.
        ItemKind::Layout => to_entries(
            store.load_all::<Layout>(Kind::Layouts).map_err(e)?,
            m,
            |id, v| {
                if let Some(o) = v.as_object_mut() {
                    o.insert("id".into(), Value::String(id.to_string()));
                }
            },
        ),
    })
}

fn parse<T: serde::de::DeserializeOwned>(item: Value) -> Result<T, String> {
    serde_json::from_value(item).map_err(|e| tf("This item is not valid: {e}", &[("e", &e)]))
}

/// An item as Settings sends it, or, `imported`, as a settings file holds it: brought up to date
/// the way its file would be when read (an older CargoFrame's file: its values written short).
fn parse_item<T: Document>(item: Value, imported: bool) -> Result<T, String> {
    let item = if imported {
        cargoframe_config::upgrade::<T>(item).map_err(|e| e.to_string())?
    } else {
        item
    };
    parse(item)
}

/// An item that passed its checks, ready to write.
enum Checked {
    Trigger(Trigger),
    Layout(Layout),
    Rule(Rule),
    InfoType(InfoType),
    Connection(Connection),
}

/// Parse and check `item` as a `kind` called `id`, without touching the disk. Triggers get
/// their shortcut rewritten to the canonical form so it looks the same everywhere.
fn check_item(kind: ItemKind, id: &str, item: Value, imported: bool) -> Result<Checked, String> {
    if !cargoframe_config::valid_id(id) {
        return Err(tf("\"{id}\" cannot be used as a file name", &[("id", &id)]));
    }
    Ok(match kind {
        ItemKind::Trigger => {
            let mut t: Trigger = parse_item(item, imported)?;
            if t.name.trim().is_empty() {
                return Err(cargoframe_i18n::t("Give the shortcut a name").into());
            }
            if !t.shortcut.trim().is_empty() {
                t.shortcut = shortcut::normalize(&t.shortcut).map_err(|e| e.to_string())?;
            }
            if let Some(l) = &t.layout_id {
                if !cargoframe_config::valid_id(l) {
                    return Err(cargoframe_i18n::t("The layout id is not valid").into());
                }
            }
            Checked::Trigger(t)
        }
        ItemKind::Layout => {
            let mut l: Layout = parse_item(item, imported)?;
            l.id = id.to_string();
            if l.name.trim().is_empty() {
                return Err(t("Give the layout a name").into());
            }
            Checked::Layout(l)
        }
        ItemKind::Rule => {
            let r: Rule = parse_item(item, imported)?;
            cargoframe_rules::check(&r)?;
            Checked::Rule(r)
        }
        ItemKind::InfoType => {
            let t: InfoType = parse_item(item, imported)?;
            infotype::check(&t)?;
            Checked::InfoType(t)
        }
        ItemKind::Connection => {
            let c: Connection = parse_item(item, imported)?;
            if imported {
                cargoframe_connectors::model::check_imported(&c)?;
            } else {
                cargoframe_connectors::model::check(&c)?;
            }
            Checked::Connection(c)
        }
    })
}

/// Would `item`, from a settings file, be accepted as a `kind` called `id`? Says what to change if
/// not; nothing is written. A connection may come without who signs in (an e-mail, a handle),
/// which such a file never holds.
pub fn validate_imported(kind: ItemKind, id: &str, item: &Value) -> Result<(), String> {
    check_item(kind, id, item.clone(), true).map(|_| ())
}

/// Validate `item` for `kind` and write it as `id`.
/// What the organisation keeps people from changing: its own items, a connection to a service
/// its policy leaves out, and a new connection when people may not add their own.
fn refused_by_organisation(
    store: &Store,
    kind: ItemKind,
    id: &str,
    checked: &Checked,
) -> Option<String> {
    if store.is_managed(kind.kind(), id) {
        return Some(
            t("This is set by your organisation, so it cannot be changed or removed here").into(),
        );
    }
    let Checked::Connection(c) = checked else {
        return None;
    };
    let policy = store.policy();
    let service = c.settings.kind();
    if !policy.allows_service(service.key()) {
        return Some(tf(
            "Your organisation does not allow {kind} in CargoFrame",
            &[("kind", &service.label())],
        ));
    }
    let exists = store
        .list_ids(Kind::Connections)
        .is_ok_and(|ids| ids.iter().any(|i| i == id));
    (!exists && !policy.allows_own_connections()).then(|| {
        t("Your organisation provides the connections: new ones cannot be added").to_string()
    })
}

pub fn save(store: &Store, kind: ItemKind, id: &str, item: Value) -> Result<(), String> {
    write(store, kind, id, check_item(kind, id, item, false)?)
}

/// As [`save`], for an item from a settings file (see [`validate_imported`]).
pub fn save_imported(store: &Store, kind: ItemKind, id: &str, item: Value) -> Result<(), String> {
    write(store, kind, id, check_item(kind, id, item, true)?)
}

fn write(store: &Store, kind: ItemKind, id: &str, checked: Checked) -> Result<(), String> {
    let e = |e: cargoframe_config::ConfigError| e.to_string();
    if let Some(why) = refused_by_organisation(store, kind, id, &checked) {
        return Err(why);
    }
    match checked {
        Checked::Trigger(t) => store.save_item(Kind::Triggers, id, &t).map_err(e),
        Checked::Layout(l) => store.save_item(Kind::Layouts, id, &l).map_err(e),
        Checked::Rule(r) => store.save_item(Kind::Rules, id, &r).map_err(e),
        Checked::InfoType(t) => store.save_item(Kind::InfoTypes, id, &t).map_err(e),
        Checked::Connection(c) => {
            // The stored secrets belong to one kind of service; switching kinds would leave the
            // wrong ones behind, so a different service is a new connection.
            if let Some(old) = store
                .load_item::<Connection>(Kind::Connections, id)
                .map_err(e)?
            {
                if old.settings.kind() != c.settings.kind() {
                    return Err(t(
                        "A connection cannot change service. Add a new connection instead",
                    )
                    .into());
                }
            }
            store.save_item(Kind::Connections, id, &c).map_err(e)
        }
    }
}

pub fn delete(store: &Store, kind: ItemKind, id: &str) -> Result<(), String> {
    if store.is_managed(kind.kind(), id) {
        return Err(
            t("This is set by your organisation, so it cannot be changed or removed here").into(),
        );
    }
    store
        .delete_item(kind.kind(), id)
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// A free file name for a new item called `name`: lowercase, dashes, `-2`, `-3` on a clash.
pub fn new_id(store: &Store, kind: ItemKind, name: &str) -> Result<String, String> {
    let mut slug = String::new();
    let mut dash = true;
    for c in name.chars() {
        if c.is_ascii_alphanumeric() {
            slug.push(c.to_ascii_lowercase());
            dash = false;
        } else if !dash {
            slug.push('-');
            dash = true;
        }
    }
    let slug = slug.trim_matches('-');
    let base: String = if slug.is_empty() {
        match kind {
            ItemKind::Trigger => "trigger",
            ItemKind::Layout => "layout",
            ItemKind::Rule => "rule",
            ItemKind::InfoType => "info",
            ItemKind::Connection => "connection",
        }
        .to_string()
    } else {
        slug.chars()
            .take(48)
            .collect::<String>()
            .trim_matches('-')
            .to_string()
    };
    let taken: std::collections::BTreeSet<String> = store
        .list_ids(kind.kind())
        .map_err(|e| e.to_string())?
        .into_iter()
        .collect();
    if !taken.contains(&base) {
        return Ok(base);
    }
    (2u32..)
        .map(|n| format!("{base}-{n}"))
        .find(|c| !taken.contains(c))
        .ok_or_else(|| t("no free name").to_string())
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

    #[test]
    fn a_trigger_is_checked_normalised_and_listed() {
        let (_d, s) = store();
        save(
            &s,
            ItemKind::Trigger,
            "bug",
            json!({"name": "Bug", "shortcut": "shift+ctrl+f9", "capture": "display", "layout_id": "l"}),
        )
        .unwrap();
        let list = list(&s, ItemKind::Trigger).unwrap();
        assert_eq!(list.items.len(), 1);
        assert_eq!(list.items[0].id, "bug");
        assert_eq!(list.items[0].item["shortcut"], "Ctrl+Shift+F9");
        assert_eq!(list.items[0].item["capture"], "display");
        assert!(list.problems.is_empty());
    }

    #[test]
    fn bad_items_are_refused_with_a_reason_and_nothing_is_written() {
        let (_d, s) = store();
        let cases = [
            (ItemKind::Trigger, "t", json!({"name": " "}), "name"),
            (
                ItemKind::Trigger,
                "t",
                json!({"name": "x", "shortcut": "Ctrl+A+B+C+D"}),
                "",
            ),
            (
                ItemKind::Trigger,
                "BAD ID",
                json!({"name": "x"}),
                "file name",
            ),
            (ItemKind::Layout, "l", json!({"name": ""}), "name"),
            (
                ItemKind::Rule,
                "r",
                json!({"name": "R", "file": "../x", "query": "a"}),
                "inside the project",
            ),
            (ItemKind::InfoType, "i", json!({"name": "N"}), "connection"),
            (ItemKind::Rule, "r", json!({"name": 5}), "not valid"),
        ];
        for (kind, id, item, needle) in cases {
            let err = save(&s, kind, id, item).unwrap_err();
            assert!(err.to_lowercase().contains(needle), "{err}");
        }
        for kind in [
            ItemKind::Trigger,
            ItemKind::Layout,
            ItemKind::Rule,
            ItemKind::InfoType,
        ] {
            assert!(list(&s, kind).unwrap().items.is_empty());
        }
    }

    #[test]
    fn layouts_take_their_id_from_the_file_name() {
        let (_d, s) = store();
        save(
            &s,
            ItemKind::Layout,
            "bug",
            json!({"id": "other", "name": "Bug", "blocks": []}),
        )
        .unwrap();
        let l = list(&s, ItemKind::Layout).unwrap();
        assert_eq!(l.items[0].item["id"], "bug");
    }

    #[test]
    fn rules_and_info_types_round_trip() {
        let (_d, s) = store();
        save(
            &s,
            ItemKind::Rule,
            "version",
            json!({"name": "Version", "file": "about.txt", "values": [{"key": "version", "name": "Version", "find": {"type": "pick", "lines_with": "version:"}}]}),
        )
        .unwrap();
        save(
            &s,
            ItemKind::InfoType,
            "prio",
            json!({"name": "Priority", "connection_id": "jira", "field": "priority"}),
        )
        .unwrap();
        assert_eq!(
            list(&s, ItemKind::Rule).unwrap().items[0].item["values"][0]["key"],
            "version"
        );
        assert_eq!(
            list(&s, ItemKind::InfoType).unwrap().items[0].item["field"],
            "priority"
        );
        delete(&s, ItemKind::Rule, "version").unwrap();
        assert!(list(&s, ItemKind::Rule).unwrap().items.is_empty());
        // Deleting what is not there is not an error.
        delete(&s, ItemKind::Rule, "version").unwrap();
    }

    #[test]
    fn connections_are_checked_and_cannot_change_service() {
        let (_d, s) = store();
        let jira = json!({"name": "Work", "kind": "jira", "site_url": "https://acme.atlassian.net",
                          "auth": "api_token", "email": "me@acme.com", "project": "P"});
        save(&s, ItemKind::Connection, "work", jira.clone()).unwrap();
        let l = list(&s, ItemKind::Connection).unwrap();
        assert_eq!(l.items[0].id, "work");
        assert_eq!(l.items[0].item["kind"], "jira");

        // A bad address is refused with a reason and the saved one stays.
        let mut bad = jira;
        bad["site_url"] = json!("http://acme.atlassian.net");
        let err = save(&s, ItemKind::Connection, "work", bad).unwrap_err();
        assert!(err.contains("https"), "{err}");
        let err = save(
            &s,
            ItemKind::Connection,
            "work",
            json!({"name": "Now Claude", "kind": "claude"}),
        )
        .unwrap_err();
        assert!(err.contains("new connection"), "{err}");
        assert_eq!(
            list(&s, ItemKind::Connection).unwrap().items[0].item["name"],
            "Work"
        );
        assert_eq!(new_id(&s, ItemKind::Connection, "Work").unwrap(), "work-2");
        assert_eq!(
            new_id(&s, ItemKind::Connection, "!!").unwrap(),
            "connection"
        );
    }

    #[test]
    fn a_damaged_file_is_reported_and_left_alone() {
        let (d, s) = store();
        let dir = d.path().join("config").join("rules");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("broken.json"), "{ nope").unwrap();
        let l = list(&s, ItemKind::Rule).unwrap();
        assert!(l.items.is_empty());
        assert_eq!(l.problems.len(), 1);
        assert_eq!(
            std::fs::read_to_string(dir.join("broken.json")).unwrap(),
            "{ nope"
        );
    }

    #[test]
    fn new_ids_are_readable_and_never_clash() {
        let (_d, s) = store();
        assert_eq!(
            new_id(&s, ItemKind::Layout, "Bug report!").unwrap(),
            "bug-report"
        );
        save(&s, ItemKind::Layout, "bug-report", json!({"name": "x"})).unwrap();
        assert_eq!(
            new_id(&s, ItemKind::Layout, "Bug report").unwrap(),
            "bug-report-2"
        );
        assert_eq!(new_id(&s, ItemKind::Rule, "  ").unwrap(), "rule");
        assert_eq!(new_id(&s, ItemKind::Trigger, "ÄÖ").unwrap(), "trigger");
        let long = "x".repeat(200);
        assert!(new_id(&s, ItemKind::Rule, &long).unwrap().len() <= 48);
    }

    /// A person's settings beside an organisation's managed folder holding `files`.
    fn managed(files: &[(&str, &str)]) -> (tempfile::TempDir, Store) {
        let d = tempfile::tempdir().unwrap();
        let m = d.path().join("managed");
        for (path, text) in files {
            let p = m.join(path);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        }
        let s = Store::new(Dirs::under(d.path()).with_managed(&m));
        (d, s)
    }

    #[test]
    fn the_organisations_items_are_listed_locked_and_cannot_be_changed() {
        let (_d, s) = managed(&[(
            "triggers/company-bug.json",
            r#"{"schema_version":1,"name":"Company bug","shortcut":"Ctrl+Alt+B","capture":"active_window"}"#,
        )]);
        save(
            &s,
            ItemKind::Trigger,
            "mine",
            json!({"name": "Mine", "capture": "display"}),
        )
        .unwrap();
        let list = list(&s, ItemKind::Trigger).unwrap();
        let flags: Vec<(&str, bool)> = list
            .items
            .iter()
            .map(|e| (e.id.as_str(), e.managed))
            .collect();
        assert_eq!(flags, vec![("company-bug", true), ("mine", false)]);
        let e = save(
            &s,
            ItemKind::Trigger,
            "company-bug",
            json!({"name": "Mine now", "capture": "display"}),
        )
        .unwrap_err();
        assert!(e.contains("organisation"), "{e}");
        assert!(delete(&s, ItemKind::Trigger, "company-bug")
            .unwrap_err()
            .contains("organisation"));
        assert!(delete(&s, ItemKind::Trigger, "mine").is_ok());
    }

    #[test]
    fn the_policy_decides_which_services_and_whether_people_add_connections() {
        let (_d, s) = managed(&[
            (
                "policy.json",
                r#"{"schema_version":1,"services":["jira","custom"],"own_connections":false}"#,
            ),
            (
                "connections/company-jira.json",
                r#"{"schema_version":1,"name":"Company Jira","kind":"jira","site_url":"https://jira.acme.com","auth":"pat"}"#,
            ),
        ]);
        let slack = json!({"name": "Slack", "kind": "slack"});
        let e = save(&s, ItemKind::Connection, "slack", slack).unwrap_err();
        assert!(e.contains("does not allow"), "{e}");
        let jira = json!({"name": "My Jira", "kind": "jira", "site_url": "https://jira.acme.com", "auth": "pat"});
        let e = save(&s, ItemKind::Connection, "my-jira", jira).unwrap_err();
        assert!(e.contains("cannot be added"), "{e}");
        assert!(list(&s, ItemKind::Connection).unwrap().items[0].managed);
    }
}

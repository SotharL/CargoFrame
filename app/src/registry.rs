//! What the layout checks know about the rest of the configuration.

use crate::connections::Connections;
use cargoframe_config::{InfoType, Kind, Store};
use cargoframe_connectors::{Describe, ListSpec};
use cargoframe_layout::{ConnectionInfo, FieldNeed, Registry};
use cargoframe_window::vars;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

type ConnectionLookup<'a> = Box<dyn Fn(&str) -> Option<ConnectionInfo> + 'a>;
type DescribeLookup<'a> = Box<dyn Fn(&str) -> Option<Describe> + 'a>;

pub struct AppRegistry<'a> {
    pub rules: BTreeSet<String>,
    connection: ConnectionLookup<'a>,
    /// (connection id, field) of every field its service requires.
    required: BTreeSet<(String, String)>,
    /// What each connection's service says about itself (its lists, what it needs), read from
    /// its settings without the network, once per connection however many blocks ask.
    describe: DescribeLookup<'a>,
    described: RefCell<BTreeMap<String, Option<Rc<Describe>>>>,
    /// (connection id, field) of every field a field fill sets.
    filled: BTreeSet<(String, String)>,
}

impl<'a> AppRegistry<'a> {
    /// The rules on disk, and the connections as `connections` reports them. A connection is
    /// looked at only when a layout asks about it, so a layout that uses none never touches the
    /// credential store.
    pub fn from_store(store: &'a Store, connections: &'a Connections) -> Self {
        let rules = store.load_all::<cargoframe_rules::Rule>(Kind::Rules).ok();
        Self::from_store_with(store, connections, rules.as_ref())
    }

    /// [`AppRegistry::from_store`] with the data rules already read (a capture reads them to
    /// run them anyway).
    pub fn from_store_with(
        store: &'a Store,
        connections: &'a Connections,
        loaded_rules: Option<&cargoframe_config::Loaded<cargoframe_rules::Rule>>,
    ) -> Self {
        let infos: Vec<InfoType> = store
            .load_all::<InfoType>(Kind::InfoTypes)
            .map(|l| l.items.into_iter().map(|(_, t)| t).collect())
            .unwrap_or_default();
        let required = infos
            .iter()
            .filter(|t| t.required)
            .map(|t| (t.connection_id.clone(), t.field.clone()))
            .collect();
        let filled = infos
            .iter()
            .filter(|t| t.fills())
            .map(|t| (t.connection_id.clone(), t.field.clone()))
            .collect();
        // a value is named by its key (`{gpu}`)
        let mut rules: BTreeSet<String> = BTreeSet::new();
        if let Some(loaded) = loaded_rules {
            for (_, r) in &loaded.items {
                rules.extend(r.values.iter().map(|s| s.key.clone()));
            }
        }
        let mut reg = Self::with(rules, move |id| connections.info(store, id)).requiring(required);
        reg.filled = filled;
        reg.describe = Box::new(move |id| connections.describe(store, id).ok());
        reg
    }

    /// What connection `id`'s service says about itself, read once.
    fn described(&self, id: &str) -> Option<Rc<Describe>> {
        if let Some(d) = self.described.borrow().get(id) {
            return d.clone();
        }
        let d = (self.describe)(id).map(Rc::new);
        self.described
            .borrow_mut()
            .insert(id.to_string(), d.clone());
        d
    }

    /// The list `list` of connection `id`'s service.
    fn list<T>(&self, id: &str, list: &str, read: impl FnOnce(&ListSpec) -> T) -> Option<T> {
        self.described(id)?
            .lists
            .iter()
            .find(|l| l.id == list)
            .map(read)
    }

    /// The fields the services require, as (connection id, field).
    pub fn requiring(mut self, required: BTreeSet<(String, String)>) -> Self {
        self.required = required;
        self
    }

    pub fn with(
        rules: BTreeSet<String>,
        connection: impl Fn(&str) -> Option<ConnectionInfo> + 'a,
    ) -> Self {
        Self {
            rules,
            connection: Box::new(connection),
            required: BTreeSet::new(),
            describe: Box::new(|_| None),
            described: RefCell::new(BTreeMap::new()),
            filled: BTreeSet::new(),
        }
    }
}

/// The fields a connector marks as required, as the layout checks know them.
pub fn needs_of(d: &cargoframe_connectors::Describe) -> Vec<FieldNeed> {
    d.fields
        .iter()
        .filter(|f| f.required)
        .map(|f| FieldNeed {
            field: f.key.to_string(),
            label: f.label.to_string(),
            unless: f.unless.map(str::to_string),
        })
        .collect()
}

impl Registry for AppRegistry<'_> {
    fn connection(&self, id: &str) -> Option<ConnectionInfo> {
        (self.connection)(id)
    }

    fn rule_exists(&self, id: &str) -> bool {
        self.rules.contains(id)
    }

    fn is_known_variable(&self, name: &str) -> bool {
        vars::NAMES.contains(&name)
            || crate::debug::NAMES.contains(&name)
            || cargoframe_context::template::rule_key(name)
                .is_some_and(|key| self.rules.contains(key))
    }

    fn field_required(&self, connection_id: &str, field: &str) -> bool {
        self.required
            .contains(&(connection_id.to_string(), field.to_string()))
            || self.needs(connection_id).iter().any(|n| n.field == field)
    }

    fn field_of_list(&self, connection_id: &str, list: &str) -> Option<String> {
        let (list, param) = list.split_once(':').unwrap_or((list, ""));
        // a list of a field's own values (Jira's `suggestions:customfield_10050`) fills that field
        if !param.is_empty()
            && self.list(connection_id, list, |l| l.param_from == Some("fields"))?
        {
            return Some(param.to_string());
        }
        let d = self.described(connection_id)?;
        let mut fields = d.fields.iter().filter(|f| f.list == Some(list));
        match (fields.next(), fields.next()) {
            (Some(f), None) => Some(f.key.to_string()),
            _ => None,
        }
    }

    fn list_searches(&self, connection_id: &str, list: &str) -> bool {
        self.list(connection_id, list, |l| l.search)
            .unwrap_or(false)
    }

    fn list_after(&self, connection_id: &str, list: &str) -> Vec<String> {
        self.list(connection_id, list, |l| {
            l.after.iter().map(|f| f.to_string()).collect()
        })
        .unwrap_or_default()
    }

    fn list_filters(&self, connection_id: &str, list: &str) -> Vec<String> {
        self.list(connection_id, list, |l| {
            l.filters.iter().map(|f| f.to_string()).collect()
        })
        .unwrap_or_default()
    }

    fn inside(&self, connection_id: &str, list: &str) -> Option<cargoframe_layout::PathStep> {
        self.list(connection_id, list, |l| {
            l.inside.as_ref().map(|i| cargoframe_layout::PathStep {
                list: i.list.to_string(),
                field: i.field.to_string(),
                label: cargoframe_i18n::t(i.label).to_string(),
            })
        })
        .flatten()
    }

    fn list_info(&self, connection_id: &str, list: &str) -> cargoframe_layout::ListInfo {
        let t = |s: &str| cargoframe_i18n::t(s).to_string();
        self.list(connection_id, list, |l| cargoframe_layout::ListInfo {
            none: l.none.map(t),
            free: l.free,
            scopes: l
                .scopes
                .iter()
                .map(|(id, label)| (id.to_string(), t(label)))
                .collect(),
        })
        .unwrap_or_default()
    }

    fn needs(&self, connection_id: &str) -> Vec<FieldNeed> {
        self.described(connection_id)
            .map(|d| needs_of(&d))
            .unwrap_or_default()
    }

    fn field_filled(&self, connection_id: &str, field: &str) -> bool {
        self.filled
            .contains(&(connection_id.to_string(), field.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cargoframe_layout::{ConnectionKind, ConnectionState};

    #[test]
    fn built_ins_and_known_rules_resolve() {
        let reg = AppRegistry::with(["version".to_string()].into(), |id| {
            (id == "jira").then_some(ConnectionInfo::new(
                ConnectionKind::Jira,
                ConnectionState::Connected,
            ))
        });
        assert!(reg.is_known_variable("app.exe"));
        assert!(reg.is_known_variable("rule.version"));
        assert!(!reg.is_known_variable("rule.other"));
        assert!(!reg.is_known_variable("nope"));
        assert!(reg.rule_exists("version") && !reg.rule_exists("x"));
        assert!(reg.connection("jira").is_some());
        assert!(reg.connection("other").is_none());
    }

    /// A block sends what its list is for: Jira's teams its Team field, a field's own values
    /// that field (#115, #116), components its components; versions fill two fields, so none.
    #[test]
    fn a_list_names_the_field_it_fills() {
        let mut reg = AppRegistry::with(BTreeSet::new(), |_| None);
        let jira: cargoframe_connectors::Connection = serde_json::from_value(
            serde_json::json!({"name": "J", "kind": "jira", "site_url": "https://acme.atlassian.net"}),
        )
        .unwrap();
        reg.describe =
            Box::new(move |_| Some(cargoframe_connectors::build(&jira).unwrap().describe()));
        let of = |list: &str| reg.field_of_list("j", list);
        assert_eq!(of("teams").as_deref(), Some("team"));
        assert_eq!(of("components:CTG").as_deref(), Some("components"));
        assert_eq!(
            of("suggestions:customfield_10060").as_deref(),
            Some("customfield_10060")
        );
        assert_eq!(of("suggestions"), None);
        assert_eq!(of("versions:CTG"), None);
    }

    #[test]
    fn required_fields_are_known_by_connection_and_field() {
        let reg = AppRegistry::with(BTreeSet::new(), |_| None)
            .requiring([("jira".to_string(), "summary".to_string())].into());
        assert!(reg.field_required("jira", "summary"));
        assert!(!reg.field_required("jira", "priority"));
        assert!(!reg.field_required("slack", "summary"));
    }

    #[test]
    fn each_service_says_what_it_refuses_to_share_without() {
        let needs = |settings: serde_json::Value| {
            let mut c = serde_json::json!({"name": "C"});
            for (k, v) in settings.as_object().unwrap() {
                c[k] = v.clone();
            }
            let c: cargoframe_connectors::Connection = serde_json::from_value(c).unwrap();
            let d = cargoframe_connectors::build(&c).unwrap().describe();
            needs_of(&d)
                .into_iter()
                .map(|n| (n.field, n.unless))
                .collect::<Vec<_>>()
        };
        let need = |f: &str, u: Option<&str>| (f.to_string(), u.map(str::to_string));
        assert_eq!(
            needs(serde_json::json!({"kind": "slack"})),
            vec![need("channel", Some("thread"))]
        );
        assert_eq!(
            needs(serde_json::json!({"kind": "teams", "client_id": "x"})),
            vec![need("target", Some("thread"))]
        );
        assert_eq!(
            needs(serde_json::json!({"kind": "reddit", "client_id": "x"})),
            vec![need("subreddit", None)]
        );
        assert_eq!(
            needs(serde_json::json!({"kind": "jira", "site_url": "https://x.atlassian.net"})),
            vec![
                need("project", Some("issue")),
                need("issuetype", Some("issue"))
            ]
        );
        assert_eq!(
            needs(serde_json::json!({"kind": "discord"})),
            vec![need("channel", Some("thread"))]
        );
        // one webhook is where every post goes; two, and the button has to say which
        let hook = |slot: u8| serde_json::json!({"slot": slot, "name": format!("c{slot}")});
        assert!(needs(
            serde_json::json!({"kind": "discord", "mode": "webhook", "hooks": [hook(0)]})
        )
        .is_empty());
        assert_eq!(
            needs(
                serde_json::json!({"kind": "discord", "mode": "webhook", "hooks": [hook(0), hook(1)]})
            ),
            vec![need("channel", Some("thread"))]
        );
        for open in ["github", "bluesky", "x"] {
            assert!(
                needs(serde_json::json!({"kind": open})).is_empty(),
                "{open}"
            );
        }
    }
}

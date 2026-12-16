//! The connections the person has set up, as the rest of the app sees them: whether each is
//! signed in, what it can fill, which lists it offers, and the operations behind the Connections
//! page (set a secret, sign in, sign out, test). Nothing here knows about Tauri, so the whole
//! thing is tested with a fake network and an in-memory credential store.

use cargoframe_config::{Kind as ConfigKind, Store};
use cargoframe_connectors::{
    self as conn, Browser, Connection, Connector, Ctx, Deliver, DeliverError, Delivered, Delivery,
    Describe, Kind, OptionItem, Progress, SecretStore, Status,
};
use cargoframe_i18n::{t, tf};
use cargoframe_layout::{
    Capabilities, ConnectionInfo, ConnectionKind, ConnectionState, CustomShape,
};
use cargoframe_net::Http;
use cargoframe_safe::SendError;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// How long a fetched dropdown list is reused. Lists are small and change rarely; this keeps a
/// capture snappy without showing something stale for long.
const OPTIONS_TTL: Duration = Duration::from_secs(120);

/// A fetched list and when it was fetched.
type CachedList = (Instant, Vec<OptionItem>);

#[derive(Default)]
struct Cache {
    status: BTreeMap<String, Status>,
    /// Connections whose sign-in the service rejected. Cleared by signing in again.
    expired: BTreeSet<String>,
    options: BTreeMap<(String, String), CachedList>,
}

pub struct Connections {
    http: Arc<dyn Http>,
    secrets: Arc<dyn SecretStore>,
    cache: Mutex<Cache>,
    sign_in_cancelled: AtomicBool,
}

struct NoBrowser;
impl Browser for NoBrowser {
    fn open(&self, _url: &str) -> Result<(), String> {
        Err(t("a browser is not available here").into())
    }
}

struct NoDeliver;
impl Deliver for NoDeliver {
    fn deliver(
        &self,
        _: &Delivery,
        _: &dyn Fn(&str) -> Result<(), String>,
        _: &dyn Fn() -> bool,
    ) -> Result<Delivered, DeliverError> {
        Err(DeliverError::Desk(
            t("pasting into another program is not available here").into(),
        ))
    }
}

pub fn layout_kind(kind: Kind) -> ConnectionKind {
    match kind {
        Kind::Jira => ConnectionKind::Jira,
        Kind::Google => ConnectionKind::Google,
        Kind::Reddit => ConnectionKind::Reddit,
        Kind::Claude => ConnectionKind::Claude,
        Kind::Slack => ConnectionKind::Slack,
        Kind::Discord => ConnectionKind::Discord,
        Kind::Teams => ConnectionKind::Teams,
        Kind::Custom => ConnectionKind::CustomApi,
        Kind::X => ConnectionKind::X,
        Kind::Bluesky => ConnectionKind::Bluesky,
        Kind::Instagram => ConnectionKind::Instagram,
        Kind::Github => ConnectionKind::Github,
        Kind::Notion => ConnectionKind::Notion,
        Kind::Pack => ConnectionKind::Pack,
    }
}

/// How the organisation's policy and the templates name a connection's service: its kind
/// (`jira`), or `pack:<id>` for a downloaded connector.
pub fn service_key(connection: &Connection) -> String {
    match &connection.settings {
        conn::model::Settings::Pack(p) => format!("pack:{}", p.pack),
        other => other.kind().key().to_string(),
    }
}

/// What a person calls the service: the kind's name, or the downloaded connector's.
pub fn service_label(connection: &Connection) -> String {
    match &connection.settings {
        conn::model::Settings::Pack(p) => conn::pack::get(&p.pack)
            .map(|i| i.manifest.name.clone())
            .unwrap_or_else(|| p.pack.clone()),
        other => other.kind().label().to_string(),
    }
}

/// A downloaded connector's table, as its pack says (in the language in use).
fn pack_capabilities(id: &str) -> Capabilities {
    use cargoframe_layout::{Capability, Support};
    use conn::pack::manifest::{CapDef, SupportDef};
    let Some(i) = conn::pack::get(id) else {
        return Capabilities::not_installed();
    };
    let m = &i.manifest;
    let lang = cargoframe_i18n::language();
    let cap = |c: &CapDef| Capability {
        support: match c.support {
            SupportDef::Yes => Support::Yes,
            SupportDef::Limited => Support::Limited,
            SupportDef::No => Support::No,
        },
        note: conn::pack::engine::intern(m.tr(lang, &c.note)),
    };
    let c = &m.capabilities;
    Capabilities {
        text: cap(&c.text),
        dropdown: cap(&c.dropdown),
        screenshot: cap(&c.screenshot),
        video: cap(&c.video),
        files: cap(&c.files),
        link: cap(&c.link),
    }
}

/// The connection kind a layout names.
pub fn kind_of_layout(kind: ConnectionKind) -> Option<Kind> {
    Kind::ALL.into_iter().find(|k| layout_kind(*k) == kind)
}

/// What a connection can take. A kind has one table; a Custom API carries only what its request
/// describes, and Claude pastes pictures and files on Windows only.
pub fn capabilities_of(connection: &Connection) -> Capabilities {
    use conn::model::{CustomBody, Settings};
    match &connection.settings {
        Settings::Custom(c) => Capabilities::custom(CustomShape {
            has_body: !matches!(c.send.body, CustomBody::None),
            screenshot_field: matches!(
                &c.send.body,
                CustomBody::Multipart { image_field, .. } if !image_field.trim().is_empty()
            ),
            files_field: matches!(
                &c.send.body,
                CustomBody::Multipart { files_field, .. } if !files_field.trim().is_empty()
            ),
            has_lists: !c.lists.is_empty(),
        }),
        Settings::Github(g) => Capabilities::github(g.files == conn::model::GithubFiles::Branch),
        Settings::Pack(p) => pack_capabilities(&p.pack),
        other => Capabilities::for_kind(layout_kind(other.kind()), cfg!(windows)),
    }
}

pub fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// What the Connections page shows for one connection.
#[derive(Debug, Serialize)]
pub struct ConnectionView {
    pub id: String,
    pub name: String,
    pub kind: Kind,
    pub kind_label: String,
    /// `jira`, or `pack:gitlab` for a downloaded connector: what templates are matched with.
    pub service: String,
    /// The downloaded connector it uses (`gitlab`).
    pub pack: Option<String>,
    /// The connection's own settings, for a downloaded connector's card.
    pub values: BTreeMap<String, String>,
    pub enabled: bool,
    /// `connected`, `disconnected`, `expired`, `disabled`, `not_in_build` (a service this
    /// build of CargoFrame leaves out), `not_allowed` (one the organisation's policy leaves out)
    /// or `not_installed` (a downloaded connector that is not on this computer).
    pub state: &'static str,
    /// Set by the organisation (its managed folder): it cannot be changed or removed here.
    pub managed: bool,
    /// Which of the secrets the person types are stored (never their values).
    pub secrets: Vec<SecretFlag>,
    pub describe: Describe,
    /// What a button to this connection can send.
    pub capabilities: Capabilities,
}

#[derive(Debug, Serialize)]
pub struct SecretFlag {
    pub name: &'static str,
    pub stored: bool,
}

#[derive(Debug, Serialize)]
pub struct ConnectionsView {
    pub items: Vec<ConnectionView>,
    /// Files that could not be read.
    pub problems: Vec<String>,
    /// Set when the operating system's credential store cannot be used.
    pub store_problem: Option<String>,
    /// The downloaded connectors on this computer.
    pub packs: Vec<crate::packs::PackView>,
}

fn state_name(s: ConnectionState, enabled: bool) -> &'static str {
    if !enabled {
        return "disabled";
    }
    match s {
        ConnectionState::Connected => "connected",
        ConnectionState::Disconnected => "disconnected",
        ConnectionState::Expired => "expired",
    }
}

impl Connections {
    pub fn new(http: Arc<dyn Http>, secrets: Arc<dyn SecretStore>) -> Self {
        Self {
            http,
            secrets,
            cache: Mutex::new(Cache::default()),
            sign_in_cancelled: AtomicBool::new(false),
        }
    }

    /// The network, for downloading connectors.
    pub fn http(&self) -> &dyn Http {
        self.http.as_ref()
    }

    fn cache(&self) -> std::sync::MutexGuard<'_, Cache> {
        self.cache.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// A connection that may be used: one the organisation's policy leaves out is refused, so
    /// nothing is ever sent to it (signing in, testing, lists, shares all start here).
    pub fn load(&self, store: &Store, id: &str) -> Result<Connection, String> {
        let c = self.load_saved(store, id)?;
        if !store.policy().allows_service(&service_key(&c)) {
            return Err(tf(
                "Your organisation does not allow {kind} in CargoFrame",
                &[("kind", &service_label(&c))],
            ));
        }
        Ok(c)
    }

    /// A connection as saved, allowed or not (to remove it and its secrets).
    pub fn load_saved(&self, store: &Store, id: &str) -> Result<Connection, String> {
        if !cargoframe_config::valid_id(id) {
            return Err(t("That is not a connection").into());
        }
        store
            .load_item::<Connection>(ConfigKind::Connections, id)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| tf("The connection \"{id}\" no longer exists", &[("id", &id)]))
    }

    /// Run `f` with a connector and the things it needs. `cancelled` ends waits (a sign-in, a
    /// retry pause) early.
    #[allow(clippy::too_many_arguments)]
    pub fn with_ctx<R>(
        &self,
        id: &str,
        connection: &Connection,
        browser: &dyn Browser,
        deliver: &dyn Deliver,
        progress: &Progress,
        timeout: Duration,
        cancelled: &dyn Fn() -> bool,
        f: impl FnOnce(&dyn Connector, &Ctx) -> Result<R, SendError>,
    ) -> Result<R, SendError> {
        let connector = conn::build(connection).ok_or_else(|| {
            let kind = connection.settings.kind();
            cargoframe_safe::SendError::new(
                cargoframe_safe::FailureKind::ConnectorUnavailable,
                if let conn::model::Settings::Pack(p) = &connection.settings {
                    tf(
                        "The connector {name} is not on this computer: download it again in Connections, New connection",
                        &[("name", &p.pack)],
                    )
                } else if conn::available(kind) {
                    t("This connection is turned off").to_string()
                } else {
                    tf(
                        "This copy of CargoFrame is built without {kind}",
                        &[("kind", &kind.label())],
                    )
                },
            )
        })?;
        let now = unix_now;
        let ctx = Ctx {
            connection_id: id,
            http: self.http.as_ref(),
            secrets: self.secrets.as_ref(),
            browser,
            deliver,
            progress,
            timeout,
            now: &now,
            cancelled,
        };
        f(connector.as_ref(), &ctx)
    }

    /// Run `f` for something that needs neither browser nor desktop.
    fn quietly<R>(
        &self,
        id: &str,
        connection: &Connection,
        f: impl FnOnce(&dyn Connector, &Ctx) -> Result<R, SendError>,
    ) -> Result<R, SendError> {
        let progress = Progress::new();
        self.with_ctx(
            id,
            connection,
            &NoBrowser,
            &NoDeliver,
            &progress,
            Duration::from_secs(30),
            &|| false,
            f,
        )
    }

    fn status_of(&self, id: &str, connection: &Connection) -> ConnectionState {
        if !connection.enabled {
            return ConnectionState::Disconnected;
        }
        if self.cache().expired.contains(id) {
            return ConnectionState::Expired;
        }
        if let Some(s) = self.cache().status.get(id).copied() {
            return from_status(s);
        }
        // Not holding the lock while the credential store answers: it can take a moment.
        let status = self
            .quietly(id, connection, |c, ctx| Ok(c.status(ctx)))
            .unwrap_or(Status::Disconnected);
        // Only a sign-in found is kept: one not found is asked again next time, since the
        // credential store can fail to answer for a moment.
        if status == Status::Connected {
            self.cache().status.insert(id.to_string(), status);
        }
        from_status(status)
    }

    /// What the layout checks and the window need to know about a connection.
    pub fn info(&self, store: &Store, id: &str) -> Option<ConnectionInfo> {
        let connection = self.load_saved(store, id).ok()?;
        let kind = connection.settings.kind();
        // a service the organisation leaves out is never signed in: its buttons save a zip here
        let state = if store.policy().allows_service(&service_key(&connection)) {
            self.status_of(id, &connection)
        } else {
            ConnectionState::Disconnected
        };
        Some(ConnectionInfo {
            kind: layout_kind(kind),
            state,
            capabilities: capabilities_of(&connection),
        })
    }

    /// Forget what is known about a connection's sign-in and lists. Call after anything that
    /// changes a secret, the settings, or the sign-in.
    pub fn invalidate(&self, id: &str) {
        let mut c = self.cache();
        c.status.remove(id);
        c.expired.remove(id);
        c.options.retain(|(conn, _), _| conn != id);
    }

    /// Forget everything known about every connection (a connector was installed or removed).
    pub fn invalidate_all(&self) {
        let mut c = self.cache();
        c.status.clear();
        c.expired.clear();
        c.options.clear();
    }

    /// The service rejected the sign-in during a share.
    pub fn mark_expired(&self, id: &str) {
        self.cache().expired.insert(id.to_string());
    }

    /// Probe the credential store. `None` when it works.
    pub fn store_problem(&self) -> Option<String> {
        match self.secrets.get("probe/none") {
            Ok(_) => None,
            Err(e) => Some(e.to_string()),
        }
    }

    pub fn view(&self, store: &Store) -> ConnectionsView {
        let loaded = match store.load_all::<Connection>(ConfigKind::Connections) {
            Ok(l) => l,
            Err(e) => {
                return ConnectionsView {
                    items: vec![],
                    problems: vec![e.to_string()],
                    store_problem: self.store_problem(),
                    packs: crate::packs::installed(store),
                }
            }
        };
        let policy = store.policy();
        let items = loaded
            .items
            .iter()
            .map(|(id, c)| {
                let kind = c.settings.kind();
                let secrets = kind
                    .typed_secrets()
                    .iter()
                    .map(|name| SecretFlag {
                        name,
                        stored: matches!(
                            self.secrets.get(&conn::secrets::key(id, name)),
                            Ok(Some(_))
                        ),
                    })
                    .collect();
                let describe = conn::build(&Connection {
                    enabled: true,
                    ..c.clone()
                })
                .map(|b| b.describe().translated())
                .unwrap_or_default();
                let (pack, values) = match &c.settings {
                    conn::model::Settings::Pack(p) => (Some(p.pack.clone()), p.values.clone()),
                    _ => (None, BTreeMap::new()),
                };
                let installed = pack.as_deref().is_none_or(|p| conn::pack::get(p).is_some());
                ConnectionView {
                    id: id.clone(),
                    name: c.name.clone(),
                    kind,
                    kind_label: service_label(c),
                    service: service_key(c),
                    pack,
                    values,
                    enabled: c.enabled,
                    state: if !conn::available(kind) {
                        "not_in_build"
                    } else if !installed {
                        "not_installed"
                    } else if !policy.allows_service(&service_key(c)) {
                        "not_allowed"
                    } else {
                        state_name(self.status_of(id, c), c.enabled)
                    },
                    managed: store.is_managed(ConfigKind::Connections, id),
                    secrets,
                    describe,
                    capabilities: capabilities_of(c),
                }
            })
            .collect();
        ConnectionsView {
            items,
            problems: loaded.errors.iter().map(ToString::to_string).collect(),
            store_problem: self.store_problem(),
            packs: crate::packs::installed(store),
        }
    }

    /// Store a secret the person typed. Only the names this kind of connection uses are
    /// accepted, and an empty value removes the secret.
    pub fn set_secret(
        &self,
        store: &Store,
        id: &str,
        name: &str,
        value: &str,
    ) -> Result<(), String> {
        let connection = self.load(store, id)?;
        let kind = connection.settings.kind();
        if !kind.typed_secrets().contains(&name) {
            return Err(tf(
                "{kind} has no \"{name}\" to set",
                &[("kind", &service_label(&connection)), ("name", &name)],
            ));
        }
        let key = conn::secrets::key(id, name);
        let result = if value.is_empty() {
            self.secrets.delete(&key)
        } else {
            self.secrets.set(&key, value)
        };
        self.invalidate(id);
        result.map_err(|e| e.to_string())
    }

    /// Delete a connection's secrets (not the connection file).
    pub fn forget_secrets(&self, id: &str, kind: Kind) {
        conn::secrets::delete_all(self.secrets.as_ref(), id, kind.secret_names());
        self.invalidate(id);
    }

    /// Delete every secret a connection of this id may have: those of its kind as saved, or of
    /// every kind when its file cannot be read (left out by policy, broken), so none is left
    /// for a new connection that gets the same id.
    pub fn forget_all_secrets(&self, store: &Store, id: &str) {
        match self.load_saved(store, id) {
            Ok(c) => self.forget_secrets(id, c.settings.kind()),
            Err(_) => {
                for kind in Kind::ALL {
                    conn::secrets::delete_all(self.secrets.as_ref(), id, kind.secret_names());
                }
                self.invalidate(id);
            }
        }
    }

    pub fn begin_sign_in(&self) {
        self.sign_in_cancelled.store(false, Ordering::SeqCst);
    }

    pub fn cancel_sign_in(&self) {
        self.sign_in_cancelled.store(true, Ordering::SeqCst);
    }

    /// Sign in. Opens the browser for OAuth connections and waits for the person.
    pub fn connect(
        &self,
        store: &Store,
        id: &str,
        browser: &dyn Browser,
        deliver: &dyn Deliver,
    ) -> Result<String, String> {
        let connection = self.load(store, id)?;
        self.begin_sign_in();
        let progress = Progress::new();
        let cancelled = || self.sign_in_cancelled.load(Ordering::SeqCst);
        let result = self.with_ctx(
            id,
            &connection,
            browser,
            deliver,
            &progress,
            Duration::from_secs(30),
            &cancelled,
            |c, ctx| c.connect(ctx),
        );
        self.invalidate(id);
        result.map_err(|e| e.message)
    }

    pub fn disconnect(&self, store: &Store, id: &str) -> Result<(), String> {
        let connection = self.load(store, id)?;
        let result = self.quietly(id, &connection, |c, ctx| {
            c.disconnect(ctx);
            Ok(())
        });
        self.invalidate(id);
        result.map_err(|e| e.message)
    }

    /// Ask the service who we are.
    pub fn test(&self, store: &Store, id: &str) -> Result<String, String> {
        let connection = self.load(store, id)?;
        let result = self.quietly(id, &connection, |c, ctx| c.test(ctx));
        match &result {
            Err(e) if e.kind.needs_reconnect() => self.mark_expired(id),
            Ok(_) => {
                self.cache().expired.remove(id);
                self.cache().status.remove(id);
            }
            _ => {}
        }
        result.map_err(|e| e.message)
    }

    /// A dropdown list from the service, reused for a short while.
    pub fn options(
        &self,
        store: &Store,
        id: &str,
        list: &str,
    ) -> Result<Vec<OptionItem>, SendError> {
        let key = (id.to_string(), list.to_string());
        if let Some((at, items)) = self.cache().options.get(&key) {
            if at.elapsed() < OPTIONS_TTL {
                return Ok(items.clone());
            }
        }
        let connection = self.load(store, id).map_err(conn::error::invalid)?;
        let result = self.quietly(id, &connection, |c, ctx| c.options(ctx, list));
        match &result {
            // a search for what is typed is not kept: each keystroke would add one
            Ok(items) if !list.contains('?') => {
                self.cache()
                    .options
                    .insert(key, (Instant::now(), items.clone()));
            }
            Ok(_) => {}
            Err(e) if e.kind.needs_reconnect() => self.mark_expired(id),
            _ => {}
        }
        result
    }

    /// The link a signed-in Teams connection gives for the chat or channel a Teams window
    /// shows (the app does not say it): `shown` is what the window says, its title first, then
    /// what it marks as current. The first connection that knows wins; each may take a few
    /// seconds at most. Why one could not tell is logged, never what the window said.
    pub fn teams_link(&self, store: &Store, shown: &[String]) -> TeamsLink {
        let ids = store.list_ids(ConfigKind::Connections).unwrap_or_default();
        let mut any = false;
        for id in &ids {
            let Ok(connection) = self.load(store, id) else {
                continue;
            };
            if connection.settings.kind() != conn::model::Kind::Teams {
                continue;
            }
            any = true;
            if self.status_of(id, &connection) != ConnectionState::Connected {
                continue;
            }
            let progress = Progress::new();
            match self.with_ctx(
                id,
                &connection,
                &NoBrowser,
                &NoDeliver,
                &progress,
                Duration::from_secs(3),
                &|| false,
                |c, ctx| c.link_to(ctx, shown),
            ) {
                Ok(Some(url)) => return TeamsLink::Found(url),
                Ok(None) => {}
                Err(e) => {
                    tracing::warn!(kind = ?e.kind, "teams link: the connection could not tell")
                }
            }
        }
        if any {
            TeamsLink::NotFound
        } else {
            TeamsLink::NoConnection
        }
    }

    /// What a connection can fill and which lists it offers.
    pub fn describe(&self, store: &Store, id: &str) -> Result<Describe, String> {
        let connection = self.load(store, id)?;
        conn::build(&Connection {
            enabled: true,
            ..connection
        })
        .map(|b| b.describe().translated())
        .ok_or_else(|| t("This connection cannot be described").to_string())
    }
}

/// What asking the Teams connections for the link of a Teams window gave.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TeamsLink {
    Found(String),
    /// None of them could tell which chat or channel it is.
    NotFound,
    /// There is no Teams connection: the window's link cannot be known.
    NoConnection,
}

fn from_status(s: Status) -> ConnectionState {
    match s {
        Status::Connected => ConnectionState::Connected,
        Status::Disconnected => ConnectionState::Disconnected,
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use cargoframe_config::Dirs;
    use cargoframe_connectors::MemorySecrets;
    use cargoframe_net::mock::{MockResponse, MockServer};
    use cargoframe_net::UreqHttp;
    use serde_json::json;

    pub struct Fixture {
        pub _dir: tempfile::TempDir,
        pub store: Store,
        pub connections: Connections,
        pub secrets: Arc<MemorySecrets>,
    }

    pub fn fixture() -> Fixture {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(Dirs::under(dir.path()));
        let secrets = Arc::new(MemorySecrets::new());
        let connections = Connections::new(Arc::new(UreqHttp::new()), secrets.clone());
        Fixture {
            _dir: dir,
            store,
            connections,
            secrets,
        }
    }

    pub fn save(store: &Store, id: &str, value: serde_json::Value) {
        let c: Connection = serde_json::from_value(value).unwrap();
        store.save_item(ConfigKind::Connections, id, &c).unwrap();
    }

    fn custom(base: &str, auth: serde_json::Value) -> serde_json::Value {
        json!({
            "name": "Mine", "kind": "custom", "base_url": base, "auth": auth,
            "send": {"method": "POST", "path": "/hook", "body": {"type": "none"}}
        })
    }

    /// Every file under `dir`, with its text (lossy), so a secret can be searched for.
    fn all_files_text(dir: &std::path::Path) -> Vec<(std::path::PathBuf, String)> {
        let mut out = Vec::new();
        let mut stack = vec![dir.to_path_buf()];
        while let Some(d) = stack.pop() {
            for entry in std::fs::read_dir(&d).unwrap().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    stack.push(path);
                } else {
                    let text = String::from_utf8_lossy(&std::fs::read(&path).unwrap()).into_owned();
                    out.push((path, text));
                }
            }
        }
        out
    }

    #[test]
    fn a_stored_secret_is_in_the_secret_store_and_in_no_file() {
        let f = fixture();
        save(
            &f.store,
            "jira",
            json!({"name": "Work", "kind": "jira", "site_url": "https://acme.atlassian.net",
                   "auth": "api_token", "email": "a@b.c"}),
        );
        f.connections
            .set_secret(&f.store, "jira", "token", "TOP-SECRET-TOKEN-123")
            .unwrap();
        assert_eq!(
            f.secrets.get("jira/token").unwrap().as_deref(),
            Some("TOP-SECRET-TOKEN-123")
        );
        // Settings, connection files, caches, logs: nothing on disk may hold it.
        let files = all_files_text(f._dir.path());
        assert!(!files.is_empty());
        for (path, text) in files {
            assert!(
                !text.contains("TOP-SECRET-TOKEN-123"),
                "{} contains the secret",
                path.display()
            );
        }
        // And the window-facing view only says whether one is stored.
        let view = serde_json::to_string(&f.connections.view(&f.store)).unwrap();
        assert!(!view.contains("TOP-SECRET-TOKEN-123"));
        assert!(view.contains("\"stored\":true"));
    }

    #[test]
    fn status_follows_secrets_and_a_sign_in_is_cached_until_invalidated() {
        let f = fixture();
        save(
            &f.store,
            "jira",
            json!({"name": "Work", "kind": "jira", "site_url": "https://acme.atlassian.net",
                   "auth": "api_token", "email": "a@b.c", "project": "P"}),
        );
        let info = f.connections.info(&f.store, "jira").unwrap();
        assert_eq!(info.kind, ConnectionKind::Jira);
        assert_eq!(info.state, ConnectionState::Disconnected);
        // a sign-in not found is asked again: the credential store answering late, or not at
        // all for a moment, no longer leaves the buttons saving locally (#130)
        use cargoframe_connectors::SecretStore;
        f.secrets
            .set(&conn::secrets::key("jira", "token"), "s3cret")
            .unwrap();
        assert_eq!(
            f.connections.info(&f.store, "jira").unwrap().state,
            ConnectionState::Connected
        );
        f.secrets
            .delete(&conn::secrets::key("jira", "token"))
            .unwrap();
        f.connections.invalidate("jira");

        f.connections
            .set_secret(&f.store, "jira", "token", "s3cret")
            .unwrap();
        // set_secret drops the cached answer, so the new state shows at once.
        assert_eq!(
            f.connections.info(&f.store, "jira").unwrap().state,
            ConnectionState::Connected
        );

        f.connections.mark_expired("jira");
        assert_eq!(
            f.connections.info(&f.store, "jira").unwrap().state,
            ConnectionState::Expired
        );
        f.connections.invalidate("jira");
        assert_eq!(
            f.connections.info(&f.store, "jira").unwrap().state,
            ConnectionState::Connected
        );
        assert!(f.connections.info(&f.store, "gone").is_none());
        assert!(f.connections.info(&f.store, "../x").is_none());
    }

    #[test]
    fn only_the_secrets_of_the_kind_can_be_set_and_empty_removes() {
        let f = fixture();
        save(
            &f.store,
            "claude",
            json!({"name": "Claude", "kind": "claude"}),
        );
        let err = f
            .connections
            .set_secret(&f.store, "claude", "token", "x")
            .unwrap_err();
        assert!(err.contains("no \"token\""), "{err}");

        save(
            &f.store,
            "jira",
            json!({"name": "Work", "kind": "jira", "site_url": "https://acme.atlassian.net",
                   "auth": "api_token", "email": "a@b.c", "project": "P"}),
        );
        let err = f
            .connections
            .set_secret(&f.store, "jira", "oauth", "x")
            .unwrap_err();
        assert!(err.contains("no \"oauth\""), "{err}");
        f.connections
            .set_secret(&f.store, "jira", "token", "t")
            .unwrap();
        assert_eq!(f.secrets.keys(), vec!["jira/token".to_string()]);
        f.connections
            .set_secret(&f.store, "jira", "token", "")
            .unwrap();
        assert!(f.secrets.keys().is_empty());
    }

    #[test]
    fn a_service_the_organisation_leaves_out_is_never_used() {
        let dir = tempfile::tempdir().unwrap();
        let managed = dir.path().join("managed");
        std::fs::create_dir_all(&managed).unwrap();
        std::fs::write(
            managed.join("policy.json"),
            r#"{"schema_version":1,"services":["jira"]}"#,
        )
        .unwrap();
        let store = Store::new(Dirs::under(dir.path()).with_managed(&managed));
        let connections =
            Connections::new(Arc::new(UreqHttp::new()), Arc::new(MemorySecrets::new()));
        save(&store, "slack", json!({"name": "Slack", "kind": "slack"}));
        // no token can even be kept for it
        assert!(connections
            .set_secret(&store, "slack", "token", "xoxb-1")
            .is_err());
        // refused before anything could be sent, its buttons save a zip, the list says why
        let e = connections.load(&store, "slack").unwrap_err();
        assert!(e.contains("does not allow Slack"), "{e}");
        assert_eq!(
            connections.info(&store, "slack").unwrap().state,
            ConnectionState::Disconnected
        );
        let view = connections.view(&store);
        assert_eq!(view.items[0].state, "not_allowed");
        assert!(!view.items[0].managed);
    }

    #[test]
    fn the_view_lists_state_and_whether_secrets_are_stored_but_never_their_values() {
        let f = fixture();
        save(
            &f.store,
            "jira",
            json!({"name": "Work", "kind": "jira", "site_url": "https://acme.atlassian.net",
                   "auth": "api_token", "email": "a@b.c", "project": "P"}),
        );
        save(&f.store, "off", {
            let mut v = custom("https://example.com", json!({"type": "none"}));
            v["enabled"] = json!(false);
            v
        });
        f.connections
            .set_secret(&f.store, "jira", "token", "TOPSECRET")
            .unwrap();
        let view = f.connections.view(&f.store);
        assert!(view.store_problem.is_none());
        let jira = view.items.iter().find(|c| c.id == "jira").unwrap();
        assert_eq!(jira.state, "connected");
        // the token, and the incoming link's secret for Data Center's OAuth (0.8.0); the window
        // shows the one the sign-in chosen uses
        assert_eq!(
            jira.secrets
                .iter()
                .map(|s| (s.name, s.stored))
                .collect::<Vec<_>>(),
            vec![("token", true), ("client_secret", false)]
        );
        assert!(!jira.describe.fields.is_empty());
        let off = view.items.iter().find(|c| c.id == "off").unwrap();
        assert_eq!(off.state, "disabled");
        let json = serde_json::to_string(&view).unwrap();
        assert!(!json.contains("TOPSECRET"));
    }

    #[test]
    fn options_are_fetched_once_and_reused_then_dropped_on_invalidate() {
        let f = fixture();
        let server = MockServer::start(|req| {
            if req.path() == "/projects" {
                MockResponse::json(200, json!([{"id": "1", "name": "One"}]))
            } else {
                MockResponse::json(404, json!({}))
            }
        });
        let mut v = custom(&server.base(), json!({"type": "none"}));
        v["lists"] = json!([{
            "id": "projects", "label": "Projects", "path": "/projects",
            "items_path": "", "value_path": "id", "label_path": "name"
        }]);
        save(&f.store, "api", v);
        let first = f.connections.options(&f.store, "api", "projects");
        assert!(first.is_ok(), "{first:?}");
        assert_eq!(first.unwrap()[0].label, "One");
        f.connections.options(&f.store, "api", "projects").unwrap();
        assert_eq!(server.requests().len(), 1, "the second call was cached");
        f.connections.invalidate("api");
        f.connections.options(&f.store, "api", "projects").unwrap();
        assert_eq!(server.requests().len(), 2);
    }
}

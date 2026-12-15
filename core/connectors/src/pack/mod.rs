//! Connector packs: connectors described as data, kept in the repository's `connectors/`
//! folder, published in a signed catalog and downloaded when the person picks one.
//!
//! - [`manifest`]: what a pack says.
//! - [`expr`]: the template language its requests are written in.
//! - [`validate`]: what a pack must be to be used.
//! - [`engine`]: the connector that runs any pack, under rules a pack cannot change.
//! - [`catalog`]: the signed catalog, and checking a download against it.
//!
//! The packs installed on this computer are kept here once read ([`install`]), so a saved
//! connection of a pack is built like any other.

pub mod catalog;
pub mod engine;
pub mod expr;
pub mod manifest;
pub mod validate;

#[cfg(test)]
mod fixtures;
#[cfg(any(test, feature = "pack-folders"))]
pub mod folder;

pub use engine::{Borrowed, PackConnector};
pub use manifest::Manifest;

use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock, RwLock};

/// An installed pack: what it says, and whether a trusted key signed it (a pack loaded by hand
/// in debug mode is not).
#[derive(Debug, Clone)]
pub struct Installed {
    pub manifest: Arc<Manifest>,
    pub signed: bool,
}

fn registry() -> &'static RwLock<BTreeMap<String, Installed>> {
    static R: OnceLock<RwLock<BTreeMap<String, Installed>>> = OnceLock::new();
    R.get_or_init(Default::default)
}

/// Make a pack usable (replacing an older version of it).
pub fn install(manifest: Manifest, signed: bool) {
    registry()
        .write()
        .unwrap_or_else(|e| e.into_inner())
        .insert(
            manifest.id.clone(),
            Installed {
                manifest: Arc::new(manifest),
                signed,
            },
        );
}

/// Forget a pack (its connections show as "not installed").
pub fn uninstall(id: &str) {
    registry()
        .write()
        .unwrap_or_else(|e| e.into_inner())
        .remove(id);
}

pub fn get(id: &str) -> Option<Installed> {
    registry()
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .get(id)
        .cloned()
}

/// The settings of a pack that say who the person is or how they sign in (`personal`), never
/// written in an exported settings file. None for a pack that is not installed.
pub fn personal_keys(id: &str) -> Vec<String> {
    get(id)
        .map(|p| {
            p.manifest
                .settings
                .iter()
                .filter(|s| s.personal)
                .map(|s| s.key.clone())
                .collect()
        })
        .unwrap_or_default()
}

/// Every installed pack, by name.
pub fn all() -> Vec<Installed> {
    let mut v: Vec<Installed> = registry()
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .values()
        .cloned()
        .collect();
    v.sort_by(|a, b| {
        a.manifest
            .name
            .to_lowercase()
            .cmp(&b.manifest.name.to_lowercase())
    });
    v
}

/// How a saved connection is found by its id, for a pack that borrows another's sign-in. The
/// app sets it once it has read the connections.
pub type Lookup = dyn Fn(&str) -> Option<crate::Connection> + Send + Sync;

fn lookup_slot() -> &'static RwLock<Option<Box<Lookup>>> {
    static L: OnceLock<RwLock<Option<Box<Lookup>>>> = OnceLock::new();
    L.get_or_init(Default::default)
}

pub fn set_lookup(f: Box<Lookup>) {
    *lookup_slot().write().unwrap_or_else(|e| e.into_inner()) = Some(f);
}

/// The connection a pack borrows its sign-in from, if its settings name one that may lend it: a
/// Jira connection signed in with an e-mail address and an API token.
pub fn lend(m: &Manifest, values: &BTreeMap<String, String>) -> Option<Borrowed> {
    use manifest::AuthKind;
    let auth = m.auth_for(values);
    if auth.kind != AuthKind::Borrow {
        return None;
    }
    let setting = m.settings.iter().find(|s| s.key == auth.from_setting)?;
    let id = values.get(&setting.key)?.trim().to_string();
    let slot = lookup_slot().read().unwrap_or_else(|e| e.into_inner());
    let c = (slot.as_ref()?)(&id)?;
    match (&c.settings, setting.of.as_str()) {
        (crate::Settings::Jira(j), "jira") if j.auth == crate::model::JiraAuth::ApiToken => {
            let site = j.site_url.trim().trim_end_matches('/').to_string();
            Some(Borrowed {
                connection_id: id,
                kind: "jira".into(),
                site: site.clone(),
                values: [
                    ("site".to_string(), site),
                    ("email".to_string(), j.email.trim().to_string()),
                ]
                .into(),
            })
        }
        _ => None,
    }
}

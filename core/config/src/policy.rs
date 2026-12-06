//! `policy.json` in the organisation's managed folder: the few things an organisation decides for
//! everyone, which nobody can change in Settings. Every rule is optional; a missing file, or one
//! that cannot be read, decides nothing.
//!
//! ```json
//! { "schema_version": 1,
//!   "services": ["jira", "teams", "custom"],
//!   "check_updates": false,
//!   "debug_mode": false,
//!   "own_connections": false,
//!   "connector_catalog": "https://intranet.example/cargoframe/connectors/",
//!   "catalog_keys": ["<base64 Ed25519 public key>"] }
//! ```
//!
//! A downloaded connector is named `pack:<id>` in `services` (`pack:gitlab`); `pack` allows them all.

use crate::store::Document;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(default)]
pub struct Policy {
    /// The services people may use, by kind (`jira`, `teams`, `custom`…). Empty: every service
    /// this copy of CargoFrame has. A saved connection to another one cannot send.
    pub services: Vec<String>,
    /// Look for new versions: always (`true`) or never (`false`). Absent: each person chooses.
    pub check_updates: Option<bool>,
    /// `false`: debug mode cannot be turned on (it attaches settings and logs to reports).
    pub debug_mode: Option<bool>,
    /// `false`: people use the organisation's connections only and cannot add their own.
    pub own_connections: Option<bool>,
    /// Where connectors are downloaded from: the organisation's copy of the catalog (a folder
    /// address ending in `/`). Empty: the CargoFrame project's catalog. `"none"`: no downloads.
    pub connector_catalog: String,
    /// Public keys (Ed25519, base64) that may sign the organisation's own catalog.
    pub catalog_keys: Vec<String>,
}

impl Document for Policy {
    const SCHEMA: u32 = 1;
    const NAME: &'static str = "policy";
}

impl Policy {
    /// May people use the service `kind` (its key, `jira`)?
    pub fn allows_service(&self, kind: &str) -> bool {
        let pack = kind.starts_with("pack:");
        self.services.is_empty()
            || self
                .services
                .iter()
                .any(|s| s.eq_ignore_ascii_case(kind) || (pack && s.eq_ignore_ascii_case("pack")))
    }

    /// May connectors be downloaded at all?
    pub fn allows_connector_downloads(&self) -> bool {
        !self.connector_catalog.trim().eq_ignore_ascii_case("none")
    }

    /// May people add connections of their own?
    pub fn allows_own_connections(&self) -> bool {
        self.own_connections != Some(false)
    }

    /// May debug mode be turned on?
    pub fn allows_debug_mode(&self) -> bool {
        self.debug_mode != Some(false)
    }

    /// Does the organisation decide anything at all?
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_decided_until_the_organisation_says() {
        let p = Policy::default();
        assert!(p.is_empty());
        assert!(p.allows_service("jira") && p.allows_own_connections() && p.allows_debug_mode());
        let p: Policy = serde_json::from_str(
            r#"{"schema_version":1,"services":["Jira","teams"],"own_connections":false,"debug_mode":false,"check_updates":false}"#,
        )
        .unwrap();
        assert!(p.allows_service("jira") && p.allows_service("teams"));
        assert!(!p.allows_service("x"));
        assert!(!p.allows_own_connections() && !p.allows_debug_mode());
        assert_eq!(p.check_updates, Some(false));
    }

    #[test]
    fn downloaded_connectors_are_named_one_by_one_or_all_together() {
        let p: Policy = serde_json::from_str(r#"{"services":["pack:gitlab"]}"#).unwrap();
        assert!(p.allows_service("pack:gitlab") && !p.allows_service("pack:linear"));
        let p: Policy = serde_json::from_str(r#"{"services":["pack"]}"#).unwrap();
        assert!(p.allows_service("pack:linear") && !p.allows_service("jira"));
        assert!(p.allows_connector_downloads());
        let p: Policy = serde_json::from_str(r#"{"connector_catalog":"none"}"#).unwrap();
        assert!(!p.allows_connector_downloads());
    }
}

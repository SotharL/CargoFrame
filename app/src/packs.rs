//! Downloaded connectors (connector packs) on this computer.
//!
//! `<data>/packs/` holds the catalog last downloaded (`catalog.json`, `catalog.sig`) and one
//! folder per installed pack: its file (`pack.json`) and the catalog and signature it was checked
//! against, so it is checked again at every start and never trusted for having been on disk.
//! A pack loaded by hand in debug mode is marked `dev` and used only while debug mode is on.
//!
//! Nothing here goes to the network on its own: the catalog is downloaded when the person asks
//! for the list, a pack when they press its Download button.

use cargoframe_config::{Policy, Store};
use cargoframe_connectors::pack::catalog::{
    self, read_pack, verify_catalog, verify_pack, Catalog, Entry, TrustedKey, CATALOG_FILE,
    SIGNATURE_FILE,
};
use cargoframe_connectors::pack::manifest::{AuthKind, Manifest, SettingKind};
use cargoframe_connectors::pack::{self, Installed};
use cargoframe_i18n::{t, tf};
use cargoframe_net::{Http, Request};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::time::Duration;

fn root(store: &Store) -> PathBuf {
    store.dirs().data().join("packs")
}

/// The keys a catalog may be signed with: the project's, and the organisation's own.
fn keys(policy: &Policy) -> Vec<TrustedKey> {
    use base64::Engine;
    let extra: Vec<TrustedKey> = policy
        .catalog_keys
        .iter()
        .filter_map(|k| {
            let raw = base64::engine::general_purpose::STANDARD
                .decode(k.trim())
                .ok()
                .filter(|r| r.len() == 32)?;
            Some(TrustedKey {
                id: catalog::key_id(&raw),
                public: k.trim().to_string(),
            })
        })
        .collect();
    catalog::trusted(&extra)
}

/// Where the catalog is downloaded from.
fn source(policy: &Policy) -> String {
    let own = policy.connector_catalog.trim();
    if own.is_empty() {
        catalog::CATALOG_BASE.to_string()
    } else if own.ends_with('/') {
        own.to_string()
    } else {
        format!("{own}/")
    }
}

fn read(path: &Path) -> Option<Vec<u8>> {
    std::fs::read(path).ok()
}

// `BUNDLED` and `COMMON_I18N`: the packs `CF_PACKS` put into this build (app/build.rs).
include!(concat!(env!("OUT_DIR"), "/bundled_packs.rs"));

/// Is `id` one of the packs this build was made with?
pub fn is_bundled(id: &str) -> bool {
    BUNDLED.iter().any(|(b, ..)| *b == id)
}

/// The packs put into this build, checked as the pack tool checks them. They are part of the
/// program, so trusted like it; one downloaded since (a newer version) is loaded over it.
fn bundled(problems: &mut Vec<String>) -> Vec<Manifest> {
    use cargoframe_connectors::pack::validate::{check, complete_translations};
    let mut out = Vec::new();
    for (id, toml, icon, i18n) in BUNDLED {
        match cargoframe_connectors::pack::folder::read_sources(
            id,
            toml,
            *icon,
            &[*i18n, COMMON_I18N],
        ) {
            Ok(mut m) => {
                complete_translations(&mut m);
                let wrong = check(&m);
                if m.id != *id || !wrong.is_empty() {
                    problems.push(format!("{id}: {}", wrong.join("; ")));
                } else {
                    out.push(m);
                }
            }
            Err(e) => problems.push(e),
        }
    }
    out
}

/// Read every installed pack and make it usable. Returns what could not be used, in words.
pub fn startup(store: &Store, debug: bool) -> Vec<String> {
    let keys = keys(&store.policy());
    let mut problems = Vec::new();
    let policy = store.policy();
    for m in bundled(&mut problems) {
        if policy.allows_service(&format!("pack:{}", m.id)) {
            pack::install(m, true);
        }
    }
    let Ok(entries) = std::fs::read_dir(root(store)) else {
        return problems;
    };
    for e in entries.flatten() {
        let dir = e.path();
        if !dir.is_dir() {
            continue;
        }
        match load_one(&dir, &keys, debug) {
            Ok(Some((m, signed))) => pack::install(m, signed),
            Ok(None) => {}
            Err(p) => problems.push(p),
        }
    }
    problems
}

fn load_one(
    dir: &Path,
    keys: &[TrustedKey],
    debug: bool,
) -> Result<Option<(Manifest, bool)>, String> {
    let Some(bytes) = read(&dir.join("pack.json")) else {
        return Ok(None);
    };
    if dir.join("dev").exists() {
        return if debug {
            read_pack(&bytes, None).map(|m| Some((m, false)))
        } else {
            Ok(None)
        };
    }
    let (Some(c), Some(s)) = (
        read(&dir.join(CATALOG_FILE)),
        read(&dir.join(SIGNATURE_FILE)),
    ) else {
        return Err(tf(
            "{dir}: not checked, left out",
            &[("dir", &dir.display())],
        ));
    };
    let catalog = verify_catalog(&c, &s, keys)?;
    let id = dir.file_name().and_then(|n| n.to_str()).unwrap_or("");
    let entry = catalog
        .packs
        .iter()
        .find(|p| p.id == id)
        .ok_or_else(|| tf("{id}: not in its catalog", &[("id", &id)]))?;
    verify_pack(&bytes, entry).map(|m| Some((m, true)))
}

/// One connector of the catalog, as the New connection tab lists it.
#[derive(Debug, Clone, Serialize)]
pub struct CatalogItem {
    pub id: String,
    pub name: String,
    pub version: String,
    pub category: String,
    pub summary: String,
    /// An SVG picture, shown as an image (never as markup).
    pub icon: String,
    pub website: String,
    /// `available`, `installed`, `update` (a newer version is listed), `needs_newer` (for a newer
    /// CargoFrame) or `not_allowed` (the organisation leaves it out).
    pub state: &'static str,
    pub installed_version: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CatalogView {
    pub items: Vec<CatalogItem>,
    /// A catalog was downloaded (now or before).
    pub fetched: bool,
    /// Why the list could not be had.
    pub problem: Option<String>,
    /// The organisation turned downloads off.
    pub disabled: bool,
}

fn view_of(store: &Store, c: Option<&Catalog>, problem: Option<String>) -> CatalogView {
    let policy = store.policy();
    let lang = cargoframe_i18n::language();
    let app = env!("CARGO_PKG_VERSION");
    let items = c
        .map(|c| {
            c.packs
                .iter()
                .map(|e| {
                    let installed = pack::get(&e.id).map(|i| i.manifest.version.clone());
                    let state = if !policy.allows_service(&format!("pack:{}", e.id)) {
                        "not_allowed"
                    } else if !e.fits(app) {
                        "needs_newer"
                    } else {
                        match &installed {
                            Some(v) if catalog_newer(&e.version, v) => "update",
                            Some(_) => "installed",
                            None => "available",
                        }
                    };
                    CatalogItem {
                        id: e.id.clone(),
                        name: e.name.clone(),
                        version: e.version.clone(),
                        category: e.tr(lang, &e.category).to_string(),
                        summary: e.tr(lang, &e.summary).to_string(),
                        icon: e.icon.clone(),
                        website: e.website.clone(),
                        state,
                        installed_version: installed,
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    CatalogView {
        items,
        fetched: c.is_some(),
        problem,
        disabled: !policy.allows_connector_downloads(),
    }
}

fn catalog_newer(listed: &str, installed: &str) -> bool {
    use cargoframe_connectors::pack::validate::version_key;
    version_key(listed) > version_key(installed)
}

/// The catalog last downloaded, if it is still trusted.
fn stored_catalog(store: &Store) -> Option<Catalog> {
    let dir = root(store);
    let (c, s) = (
        read(&dir.join(CATALOG_FILE))?,
        read(&dir.join(SIGNATURE_FILE))?,
    );
    verify_catalog(&c, &s, &keys(&store.policy())).ok()
}

/// The list as last downloaded; nothing is asked of the network.
pub fn view(store: &Store) -> CatalogView {
    let c = stored_catalog(store);
    view_of(store, c.as_ref(), None)
}

fn fetch(http: &dyn Http, url: &str, limit: usize) -> Result<Vec<u8>, String> {
    let resp = http
        .send(&Request::get(url).timeout(Duration::from_secs(30)))
        .map_err(|e| e.to_string())?;
    if resp.status == 404 {
        // the address answers but holds no list: nothing was published there (#100)
        return Err(tf(
            "no list of connectors is published at {url} yet",
            &[("url", &url)],
        ));
    }
    if !resp.is_success() {
        return Err(tf(
            "{url} answered {status}",
            &[("url", &url), ("status", &resp.status)],
        ));
    }
    if resp.body.len() > limit {
        return Err(tf("{url} is too large", &[("url", &url)]));
    }
    Ok(resp.body)
}

/// Download the catalog (the person asked for the list), check it and keep it.
pub fn refresh(store: &Store, http: &dyn Http) -> CatalogView {
    let policy = store.policy();
    if !policy.allows_connector_downloads() {
        return view_of(store, None, None);
    }
    let base = source(&policy);
    let got = (|| -> Result<Catalog, String> {
        let c = fetch(
            http,
            &format!("{base}{CATALOG_FILE}"),
            catalog::MAX_CATALOG_BYTES,
        )?;
        let s = fetch(http, &format!("{base}{SIGNATURE_FILE}"), 4096)?;
        let parsed = verify_catalog(&c, &s, &keys(&policy))?;
        let dir = root(store);
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        cargoframe_config::write_atomic(&dir.join(CATALOG_FILE), &c).map_err(|e| e.to_string())?;
        cargoframe_config::write_atomic(&dir.join(SIGNATURE_FILE), &s)
            .map_err(|e| e.to_string())?;
        Ok(parsed)
    })();
    match got {
        Ok(c) => view_of(store, Some(&c), None),
        Err(e) => {
            tracing::warn!(error = %e, "connector catalog");
            let kept = stored_catalog(store);
            view_of(
                store,
                kept.as_ref(),
                Some(tf(
                    "The list of connectors could not be downloaded: {e}",
                    &[("e", &e)],
                )),
            )
        }
    }
}

/// Download, check and install the pack `id` of the stored catalog (or its newer version).
pub fn install(store: &Store, http: &dyn Http, id: &str) -> Result<String, String> {
    let policy = store.policy();
    if !policy.allows_connector_downloads() {
        return Err(t("Your organisation does not allow downloading connectors").into());
    }
    if !policy.allows_service(&format!("pack:{id}")) {
        return Err(t("Your organisation does not allow this connector").into());
    }
    let dir = root(store);
    let (c, s) = (
        read(&dir.join(CATALOG_FILE)).ok_or(t("Show the list of connectors first"))?,
        read(&dir.join(SIGNATURE_FILE)).ok_or(t("Show the list of connectors first"))?,
    );
    let catalog = verify_catalog(&c, &s, &keys(&policy))?;
    let entry: &Entry = catalog
        .packs
        .iter()
        .find(|p| p.id == id)
        .ok_or(t("That connector is not in the list"))?;
    if !entry.fits(env!("CARGO_PKG_VERSION")) {
        return Err(tf(
            "{name} needs CargoFrame {version} or newer",
            &[("name", &entry.name), ("version", &entry.min_app)],
        ));
    }
    let bytes = fetch(
        http,
        &format!("{}{}", source(&policy), entry.file),
        cargoframe_connectors::pack::validate::MAX_PACK_BYTES,
    )?;
    let m = verify_pack(&bytes, entry)?;
    // never back: an old catalog (from a mirror, or kept) cannot put back an older pack
    if let Some(now) = pack::get(id) {
        use cargoframe_connectors::pack::validate::version_key;
        if version_key(&m.version) < version_key(&now.manifest.version) {
            return Err(tf(
                "{name} {version} is already here, newer than the list offers",
                &[
                    ("name", &now.manifest.name),
                    ("version", &now.manifest.version),
                ],
            ));
        }
    }
    let own = dir.join(id);
    std::fs::create_dir_all(&own).map_err(|e| e.to_string())?;
    for (name, data) in [
        ("pack.json", &bytes),
        (CATALOG_FILE, &c),
        (SIGNATURE_FILE, &s),
    ] {
        cargoframe_config::write_atomic(&own.join(name), data).map_err(|e| e.to_string())?;
    }
    let _ = std::fs::remove_file(own.join("dev"));
    let name = m.name.clone();
    pack::install(m, true);
    Ok(tf("{name} is ready", &[("name", &name)]))
}

/// Remove an installed pack (its connections stay, waiting for it).
pub fn remove(store: &Store, id: &str) -> Result<(), String> {
    if pack::get(id).is_none() {
        return Err(t("That connector is not installed").into());
    }
    if is_bundled(id) {
        return Err(t("This connector comes with this copy of CargoFrame").into());
    }
    crate::cleanup::remove_pack(store.dirs().data(), id);
    pack::uninstall(id);
    Ok(())
}

/// Debug mode: use the pack in `folder` (a `connector.toml` and what goes with it) as it is,
/// unsigned, to try one being written.
pub fn load_folder(store: &Store, folder: &Path) -> Result<String, String> {
    if !crate::debug::is_on(store) {
        return Err(t("Turn on debug mode to load a connector from a folder").into());
    }
    let mut m = cargoframe_connectors::pack::folder::read_folder(folder)?;
    cargoframe_connectors::pack::validate::complete_translations(&mut m);
    let problems = cargoframe_connectors::pack::validate::check(&m);
    if !problems.is_empty() {
        return Err(problems.join("\n"));
    }
    if pack::get(&m.id).is_some_and(|i| i.signed) {
        return Err(tf(
            "{name} is already installed from the catalog; remove it first",
            &[("name", &m.name)],
        ));
    }
    let bytes = serde_json::to_vec(&m).map_err(|e| e.to_string())?;
    let own = root(store).join(&m.id);
    std::fs::create_dir_all(&own).map_err(|e| e.to_string())?;
    cargoframe_config::write_atomic(&own.join("pack.json"), &bytes).map_err(|e| e.to_string())?;
    cargoframe_config::write_atomic(&own.join("dev"), b"loaded by hand in debug mode")
        .map_err(|e| e.to_string())?;
    let name = m.name.clone();
    pack::install(m, false);
    Ok(tf(
        "{name} is loaded (not signed: debug mode only)",
        &[("name", &name)],
    ))
}

// ----- what the Connections page shows of an installed pack -----

#[derive(Debug, Clone, Serialize)]
pub struct ChoiceView {
    pub value: String,
    pub label: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct SettingView {
    pub key: String,
    pub label: String,
    pub hint: String,
    /// `text`, `url`, `number`, `choice`, `connection`.
    pub kind: &'static str,
    pub default: String,
    pub placeholder: String,
    pub required: bool,
    pub options: Vec<ChoiceView>,
    /// For `connection`: the kind of connection to pick (`jira`).
    pub of: String,
    pub with_auth: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AuthView {
    pub id: String,
    pub label: String,
    pub hint: String,
    /// `token`, `oauth2`, `borrow`, `none`.
    pub kind: &'static str,
    pub help_url: String,
    /// The secret the person types (`token`, `host_key`), for a token.
    pub secret: String,
    pub secret_label: String,
    /// OAuth without registration may need a client secret typed.
    pub client_secret: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct GuideView {
    pub title: String,
    pub text: String,
    pub link: String,
    pub target: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct PackView {
    pub id: String,
    pub name: String,
    pub version: String,
    pub category: String,
    pub summary: String,
    pub icon: String,
    pub website: String,
    /// False for one loaded by hand in debug mode.
    pub signed: bool,
    /// Put into this build (`CF_PACKS`): it comes with this copy and is not uninstalled.
    pub bundled: bool,
    pub settings: Vec<SettingView>,
    pub auth: Vec<AuthView>,
    pub guide: Vec<GuideView>,
    pub allowed: bool,
}

pub fn pack_view(i: &Installed, policy: &Policy) -> PackView {
    let m = &i.manifest;
    let lang = cargoframe_i18n::language();
    let tr = |s: &str| m.tr(lang, s).to_string();
    PackView {
        id: m.id.clone(),
        name: m.name.clone(),
        version: m.version.clone(),
        category: tr(&m.category),
        summary: tr(&m.summary),
        icon: m.icon.clone(),
        website: m.website.clone(),
        signed: i.signed,
        bundled: is_bundled(&m.id),
        settings: m
            .settings
            .iter()
            .map(|s| SettingView {
                key: s.key.clone(),
                label: tr(&s.label),
                hint: tr(&s.hint),
                kind: match s.kind {
                    SettingKind::Text => "text",
                    SettingKind::Url => "url",
                    SettingKind::Number => "number",
                    SettingKind::Choice => "choice",
                    SettingKind::Connection => "connection",
                },
                default: s.default.clone(),
                placeholder: s.placeholder.clone(),
                required: s.required,
                options: s
                    .options
                    .iter()
                    .map(|o| ChoiceView {
                        value: o.value.clone(),
                        label: tr(&o.label),
                    })
                    .collect(),
                of: s.of.clone(),
                with_auth: s.with_auth.clone(),
            })
            .collect(),
        auth: m
            .auth
            .iter()
            .map(|a| AuthView {
                id: a.id.clone(),
                label: tr(&a.label),
                hint: tr(&a.hint),
                kind: match a.kind {
                    AuthKind::Token => "token",
                    AuthKind::Oauth2 => "oauth2",
                    AuthKind::Borrow => "borrow",
                    AuthKind::None => "none",
                },
                help_url: a.help_url.clone(),
                secret: a.secret.clone(),
                secret_label: tr(if a.secret_label.is_empty() {
                    &a.label
                } else {
                    &a.secret_label
                }),
                client_secret: a.kind == AuthKind::Oauth2
                    && a.oauth
                        .as_ref()
                        .is_some_and(|o| o.register.is_none() && o.client_id.contains("settings.")),
            })
            .collect(),
        guide: m
            .guide
            .iter()
            .map(|g| GuideView {
                title: tr(&g.title),
                text: tr(&g.text),
                link: g.link.clone(),
                target: g.target.clone(),
            })
            .collect(),
        allowed: policy.allows_service(&format!("pack:{}", m.id)),
    }
}

/// A downloaded connector's template, as the template list shows it.
pub struct PackTemplateView {
    pub key: String,
    pub name: String,
    pub description: String,
    /// `pack:<id>`
    pub service: String,
}

/// The templates of every installed pack (a recording's after each one that offers it).
pub fn templates() -> Vec<PackTemplateView> {
    let lang = cargoframe_i18n::language();
    let mut out = Vec::new();
    for i in pack::all() {
        let m = &i.manifest;
        for tpl in &m.templates {
            let name = m.tr(lang, &tpl.name).to_string();
            let description = m.tr(lang, &tpl.description).to_string();
            out.push(PackTemplateView {
                key: format!("pack:{}:{}", m.id, tpl.key),
                name: name.clone(),
                description: description.clone(),
                service: format!("pack:{}", m.id),
            });
            if tpl.recording {
                out.push(PackTemplateView {
                    key: format!("pack:{}:{}:video", m.id, tpl.key),
                    name: tf("{name} with recording", &[("name", &name)]),
                    description,
                    service: format!("pack:{}", m.id),
                });
            }
        }
    }
    out
}

/// Build the template `pack:<id>:<key>[:video]` for the connection `id`.
pub fn template_layout(
    key: &str,
    connection: &cargoframe_connectors::Connection,
    id: &str,
) -> Option<cargoframe_layout::Layout> {
    use cargoframe_layout::templates::{from_pack, PackBlock, PackTemplate};
    let mut parts = key.split(':').skip(1);
    let (pack_id, tpl_key) = (parts.next()?, parts.next()?);
    let video = parts.next() == Some("video");
    let cargoframe_connectors::model::Settings::Pack(p) = &connection.settings else {
        return None;
    };
    if p.pack != pack_id {
        return None;
    }
    let i = pack::get(pack_id)?;
    let m = &i.manifest;
    let lang = cargoframe_i18n::language();
    let tpl = m.templates.iter().find(|t| t.key == tpl_key)?;
    let mode = |s: &str| -> Option<cargoframe_layout::UpdateMode> {
        use cargoframe_layout::UpdateMode as U;
        Some(match s {
            "replace" => U::Replace,
            "append" => U::Append,
            "append_line" => U::AppendLine,
            "add" => U::Add,
            "increment" => U::Increment,
            "skip" => U::Skip,
            "if_empty" => U::IfEmpty,
            _ => return None,
        })
    };
    let name = m.tr(lang, &tpl.name).to_string();
    Some(from_pack(
        &PackTemplate {
            name: if video {
                tf("{name} with recording", &[("name", &name)])
            } else {
                name
            },
            button: m.tr(lang, &tpl.button).to_string(),
            blocks: tpl
                .blocks
                .iter()
                .map(|b| PackBlock {
                    field: b.field.clone(),
                    kind: b.kind.clone(),
                    label: m.tr(lang, &b.label).to_string(),
                    list: if b.list.is_empty() {
                        m.fields
                            .iter()
                            .find(|f| f.key == b.field)
                            .map(|f| f.list.clone())
                            .unwrap_or_default()
                    } else {
                        b.list.clone()
                    },
                    default_text: b.default.clone(),
                    mode: mode(&b.mode),
                    rows: b.rows,
                    required: b.required,
                })
                .collect(),
        },
        id,
        video,
    ))
}

/// Every installed pack, for the Connections page.
pub fn installed(store: &Store) -> Vec<PackView> {
    let policy = store.policy();
    pack::all().iter().map(|i| pack_view(i, &policy)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use cargoframe_config::Dirs;

    #[test]
    fn a_pack_on_disk_without_its_signed_catalog_is_not_used() {
        let home = tempfile::tempdir().unwrap();
        let store = Store::new(Dirs::under(home.path()));
        let dir = root(&store).join("mini");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("pack.json"), b"{}").unwrap();
        let problems = startup(&store, false);
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(pack::get("mini").is_none());
        // marked as loaded by hand: used only in debug mode, and only if it is a pack
        std::fs::write(dir.join("dev"), b"").unwrap();
        assert!(startup(&store, false).is_empty());
        assert_eq!(
            startup(&store, true).len(),
            1,
            "an empty object is not a pack"
        );
        assert!(pack::get("mini").is_none());
    }

    #[test]
    fn nothing_is_downloaded_when_the_organisation_says_none() {
        let home = tempfile::tempdir().unwrap();
        let store = Store::new(Dirs::under(home.path()));
        let v = view(&store);
        assert!(!v.fetched && v.items.is_empty() && !v.disabled);
        assert!(install(&store, &cargoframe_net::UreqHttp::new(), "gitlab").is_err());
    }

    struct NotPublished;
    impl Http for NotPublished {
        fn send(&self, _: &Request) -> Result<cargoframe_net::Response, cargoframe_net::NetError> {
            Ok(cargoframe_net::Response {
                status: 404,
                headers: vec![],
                body: b"Not Found".to_vec(),
            })
        }
    }

    #[test]
    fn a_list_never_published_is_said_in_words() {
        // #100: the release that holds the list did not exist yet
        let home = tempfile::tempdir().unwrap();
        let store = Store::new(Dirs::under(home.path()));
        let v = refresh(&store, &NotPublished);
        let e = v.problem.expect("a problem");
        assert!(e.contains("no list of connectors is published at"), "{e}");
        assert!(!e.contains("answered 404"), "{e}");
    }

    #[test]
    fn a_pack_put_into_the_build_is_read_and_checked_like_a_downloaded_one() {
        // what `CF_PACKS=gitlab` writes into bundled_packs.rs
        let mut problems = vec![];
        let m = cargoframe_connectors::pack::folder::read_sources(
            "gitlab",
            include_str!("../../connectors/gitlab/connector.toml"),
            Some(include_str!("../../connectors/gitlab/icon.svg")),
            &[
                Some(include_str!("../../connectors/gitlab/i18n.toml")),
                Some(include_str!("../../connectors/_common/i18n.toml")),
            ],
        )
        .unwrap();
        assert_eq!(m.id, "gitlab");
        assert!(cargoframe_connectors::pack::validate::check(&m).is_empty());
        // whatever this build was made with (none by default) is read without a problem
        let got = bundled(&mut problems);
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(got.len(), BUNDLED.len());
        assert_eq!(
            is_bundled("gitlab"),
            BUNDLED.iter().any(|(id, ..)| *id == "gitlab")
        );
    }
}

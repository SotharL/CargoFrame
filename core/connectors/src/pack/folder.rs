//! A pack as it is kept in the repository: `connector.toml`, with `icon.svg` and `i18n.toml`
//! beside it. The pack tool builds the published JSON from it; debug mode can load one as it is.

use super::manifest::Manifest;
use std::collections::BTreeMap;
use std::path::Path;

/// Read a pack's folder: `connector.toml`, with `icon.svg` and `i18n.toml` put in.
pub fn read_folder(dir: &Path) -> Result<Manifest, String> {
    let src = std::fs::read_to_string(dir.join("connector.toml"))
        .map_err(|e| format!("{}: {e}", dir.display()))?;
    let icon = std::fs::read_to_string(dir.join("icon.svg")).ok();
    let own = std::fs::read_to_string(dir.join("i18n.toml")).ok();
    // the translations every pack shares (connectors/_common)
    let common = dir
        .parent()
        .and_then(|p| std::fs::read_to_string(p.join("_common").join("i18n.toml")).ok());
    read_sources(
        &dir.display().to_string(),
        &src,
        icon.as_deref(),
        &[own.as_deref(), common.as_deref()],
    )
}

/// A pack from the text of its files: `connector.toml`, `icon.svg`, then its translation files,
/// the first that has a text winning. `name` says where it came from, in messages. Also used for
/// the packs put into a build with `CF_PACKS` (app/build.rs).
pub fn read_sources(
    name: &str,
    connector: &str,
    icon: Option<&str>,
    i18n: &[Option<&str>],
) -> Result<Manifest, String> {
    let mut m: Manifest = toml::from_str(connector).map_err(|e| format!("{name}: {e}"))?;
    if let Some(icon) = icon {
        m.icon = icon.to_string();
    }
    for src in i18n.iter().flatten() {
        let more: BTreeMap<String, BTreeMap<String, String>> =
            toml::from_str(src).map_err(|e| format!("{name} (i18n.toml): {e}"))?;
        for (lang, table) in more {
            let have = m.i18n.entry(lang).or_default();
            for (k, v) in table {
                have.entry(k).or_insert(v);
            }
        }
    }
    // only what the pack shows
    let used: std::collections::BTreeSet<String> =
        m.texts().into_iter().map(String::from).collect();
    for table in m.i18n.values_mut() {
        table.retain(|k, _| used.contains(k));
    }
    Ok(m)
}

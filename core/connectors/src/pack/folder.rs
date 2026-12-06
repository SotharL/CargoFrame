//! A pack as it is kept in the repository: `connector.toml`, with `icon.svg` and `i18n.toml`
//! beside it. The pack tool builds the published JSON from it; debug mode can load one as it is.

use super::manifest::Manifest;
use std::collections::BTreeMap;
use std::path::Path;

/// Read a pack's folder: `connector.toml`, with `icon.svg` and `i18n.toml` put in.
pub fn read_folder(dir: &Path) -> Result<Manifest, String> {
    let src = std::fs::read_to_string(dir.join("connector.toml"))
        .map_err(|e| format!("{}: {e}", dir.display()))?;
    let mut m: Manifest = toml::from_str(&src).map_err(|e| format!("{}: {e}", dir.display()))?;
    if let Ok(icon) = std::fs::read_to_string(dir.join("icon.svg")) {
        m.icon = icon;
    }
    // the pack's own translations, then the ones every pack shares (connectors/_common)
    let common = dir.parent().map(|p| p.join("_common").join("i18n.toml"));
    for file in [Some(dir.join("i18n.toml")), common].into_iter().flatten() {
        let Ok(src) = std::fs::read_to_string(&file) else {
            continue;
        };
        let more: BTreeMap<String, BTreeMap<String, String>> =
            toml::from_str(&src).map_err(|e| format!("{}: {e}", file.display()))?;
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

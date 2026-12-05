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
    if let Ok(src) = std::fs::read_to_string(dir.join("i18n.toml")) {
        let more: BTreeMap<String, BTreeMap<String, String>> =
            toml::from_str(&src).map_err(|e| format!("{}/i18n.toml: {e}", dir.display()))?;
        for (lang, table) in more {
            m.i18n.entry(lang).or_default().extend(table);
        }
    }
    Ok(m)
}

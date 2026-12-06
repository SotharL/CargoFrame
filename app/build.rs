fn main() {
    bundle_packs();
    let commands = commands();
    // Only the commands the windows are given exist for the web view, and each window is granted
    // just the ones it needs (capabilities/): those files are the one list of commands.
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(
        tauri_build::AppManifest::new().commands(Box::leak(commands.into_boxed_slice())),
    ))
    .expect("failed to run tauri-build");
}

/// The commands given to a window (`allow-get-session` in `capabilities/*.json`: `get_session`),
/// each once, and the invoke handler that registers them (`OUT_DIR/handler.rs`, included by
/// lib.rs). A command no window is given does not exist; one given but not written does not build.
fn commands() -> Vec<&'static str> {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("capabilities");
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut names = std::collections::BTreeSet::new();
    for entry in std::fs::read_dir(&dir).expect("capabilities/").flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        println!("cargo:rerun-if-changed={}", path.display());
        let text = std::fs::read_to_string(&path).expect("a capability");
        // the strings `"allow-name"`: the app's own commands (a plugin's are `core:…:allow-…`)
        for (i, s) in text.split('"').enumerate() {
            if let Some(name) = s.strip_prefix("allow-").filter(|_| i % 2 == 1) {
                names.insert(name.replace('-', "_"));
            }
        }
    }
    let handler = format!(
        "tauri::generate_handler![{}]\n",
        names
            .iter()
            .map(|n| format!("commands::{n}"))
            .collect::<Vec<_>>()
            .join(", ")
    );
    let out = std::path::Path::new(&std::env::var("OUT_DIR").expect("OUT_DIR")).join("handler.rs");
    std::fs::write(out, handler).expect("handler.rs");
    names
        .into_iter()
        .map(|n| &*Box::leak(n.into_boxed_str()))
        .collect()
}

/// `CF_PACKS=gitlab,linear` (or `all`) puts those folders of `connectors/` into this build, installed
/// from the first start, as a company's build ready to use (docs/connector-packs.md). Nothing by
/// default: the official builds download every connector.
fn bundle_packs() {
    use std::fmt::Write as _;
    println!("cargo:rerun-if-env-changed=CF_PACKS");
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../connectors");
    let wanted = std::env::var("CF_PACKS").unwrap_or_default();
    let mut ids: Vec<String> = if wanted.trim().eq_ignore_ascii_case("all") {
        std::fs::read_dir(&root)
            .map(|d| {
                d.flatten()
                    .filter(|e| e.path().join("connector.toml").is_file())
                    .filter_map(|e| e.file_name().to_str().map(String::from))
                    .collect()
            })
            .unwrap_or_default()
    } else {
        wanted
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect()
    };
    ids.sort();
    ids.dedup();
    let text = |p: &std::path::Path| -> String {
        if p.is_file() {
            println!("cargo:rerun-if-changed={}", p.display());
            format!("Some(include_str!({:?}))", p.display().to_string())
        } else {
            "None".into()
        }
    };
    let mut out = String::from(
        "/// The connector packs put into this build by `CF_PACKS`: id, connector.toml, icon.svg, i18n.toml.\n\
         pub const BUNDLED: &[(&str, &str, Option<&str>, Option<&str>)] = &[\n",
    );
    for id in &ids {
        let dir = root.join(id);
        let toml = dir.join("connector.toml");
        assert!(
            id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') && toml.is_file(),
            "CF_PACKS: no connector named {id:?} in connectors/"
        );
        println!("cargo:rerun-if-changed={}", toml.display());
        let _ = writeln!(
            out,
            "    ({id:?}, include_str!({:?}), {}, {}),",
            toml.display().to_string(),
            text(&dir.join("icon.svg")),
            text(&dir.join("i18n.toml")),
        );
    }
    out.push_str("];\n/// connectors/_common/i18n.toml, when packs are put in.\npub const COMMON_I18N: Option<&str> = ");
    out.push_str(&if ids.is_empty() {
        "None".to_string()
    } else {
        text(&root.join("_common/i18n.toml"))
    });
    out.push_str(";\n");
    let dest =
        std::path::Path::new(&std::env::var("OUT_DIR").expect("OUT_DIR")).join("bundled_packs.rs");
    std::fs::write(dest, out).expect("bundled_packs.rs");
}

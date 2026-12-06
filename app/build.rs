fn main() {
    bundle_packs();
    // Only the commands listed here exist for the web view, and each window is granted just
    // the ones it needs (see capabilities/).
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(
        tauri_build::AppManifest::new().commands(&[
            "app_info",
            "get_general",
            "get_language",
            "get_data_report",
            "clean_data",
            "reset_everything",
            "set_general",
            "get_autostart",
            "set_autostart",
            "autostart_others",
            "remove_autostart_others",
            "open_config_folder",
            "get_session",
            "get_session_image",
            "get_session_clip",
            "close_capture",
            "edit_layout",
            "open_settings",
            "report_painted",
            "report_view",
            "debug_setup_status",
            "setup_debug_report",
            "check_this_pc",
            "get_timings",
            "get_memory_status",
            "get_shortcut_status",
            "list_items",
            "save_item",
            "delete_item",
            "new_item_id",
            "validate_layout",
            "list_layout_templates",
            "layout_from_template",
            "export_settings",
            "open_import",
            "apply_import",
            "discard_import",
            "list_variables",
            "test_rule",
            "preview_values",
            "list_sample_files",
            "read_sample_file",
            "preview_files",
            "button_reach",
            "get_update_view",
            "check_update",
            "install_update",
            "set_update_token",
            "get_safe",
            "set_safe",
            "test_safe_folder",
            "get_video",
            "set_video",
            "detect_video_tools",
            "list_audio_devices",
            "get_setup",
            "install_missing",
            "ffmpeg_status",
            "ffmpeg_check",
            "ffmpeg_download",
            "open_sound_settings",
            "try_video_recording",
            "get_video_test_clip",
            "open_video_test",
            "pick_folder",
            "list_connections",
            "set_connection_secret",
            "connect_connection",
            "cancel_sign_in",
            "disconnect_connection",
            "connector_catalog",
            "refresh_connector_catalog",
            "install_connector",
            "remove_connector",
            "load_connector_folder",
            "test_connection",
            "describe_connection",
            "preview_options",
            "list_chats",
            "pin_chat",
            "set_chat_pinned",
            "remove_chat",
            "fetch_options",
            "set_edited_image",
            "read_text",
            "add_files",
            "read_offered_file",
            "set_clip_mark",
            "set_clip_layer",
            "share",
            "open_link",
        ]),
    ))
    .expect("failed to run tauri-build");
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

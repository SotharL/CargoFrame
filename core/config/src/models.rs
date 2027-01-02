use crate::store::Document;
use crate::ConfigError;
use cargoframe_context::template;
use cargoframe_handoff::ChatList;
use cargoframe_layout::Layout;
use cargoframe_rules::Rule;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub enum Theme {
    /// Follow the operating system.
    #[default]
    System,
    Light,
    Dark,
}

/// How long the window's web view stays alive after it closes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub enum MemoryMode {
    /// Keep the view for 5 minutes, then free it.
    #[default]
    Balanced,
    /// Free it as soon as the window closes.
    LowMemory,
    /// Never free it: fastest to reopen, uses more memory.
    AlwaysWarm,
}

fn is_zero(v: &i8) -> bool {
    *v == 0
}

fn is_true(v: &bool) -> bool {
    *v
}

/// `general.json`. Whether CargoFrame runs at sign-in is not stored here: the operating
/// system's own startup entry is the single source of truth.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct General {
    pub schema_version: u32,
    pub theme: Theme,
    pub memory_mode: MemoryMode,
    /// Off unless the person turns it on: a daily request to GitHub's releases.
    pub check_updates: bool,
    /// The accent colour as `#rrggbb`: buttons, focus rings, links and the arrow of the logo.
    /// A value that is not a colour counts as the default wherever it is used.
    pub accent: String,
    /// How far the backgrounds sit from the text and the accent (0.9.5): -2 (softer) to 2
    /// (deeper), 0 as designed. Any other number counts as the nearest of those.
    #[serde(skip_serializing_if = "is_zero")]
    #[cfg_attr(test, ts(as = "Option<i8>", optional))]
    pub background_depth: i8,
    /// Small animations in the windows (0.9.5, #194): a button pressed, a switch, a block picked.
    /// On by default; the system's *reduce motion* turns them off whatever this says.
    #[serde(skip_serializing_if = "is_true")]
    #[cfg_attr(test, ts(as = "Option<bool>", optional))]
    pub animations: bool,
    /// Which notices CargoFrame may show (a Windows toast, a Linux notification).
    pub notifications: Notifications,
    /// The language of the windows and of what CargoFrame says: `system` (the computer's, when
    /// CargoFrame speaks it, else English) or a code (`fr`). See `cargoframe_i18n::LANGUAGES`.
    pub language: String,
    /// Debug mode (0.7.2, System page, off): a capture of CargoFrame's own windows says what was
    /// on screen (`{cargoframe.page}`…) and adds its layout, rules, settings and log.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(test, ts(as = "Option<bool>", optional))]
    pub debug: bool,
    /// The connectors starred in *New connection* (0.8.3, #99): a service's key, `jira` or
    /// `pack:gitlab`. Only how that list is sorted; nothing else reads it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(test, ts(as = "Option<Vec<String>>", optional))]
    pub favourite_connectors: Vec<String>,
    /// The services of the program itself installed from *New connection* (0.8.3, #99): `jira`,
    /// `slack`. A new copy has none, like the downloaded connectors; a service with a connection
    /// counts as installed whatever this says.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(test, ts(as = "Option<Vec<String>>", optional))]
    pub installed_services: Vec<String>,
    /// Typing by voice (0.9.5, #182): off until the person turns it on and downloads a model.
    #[serde(skip_serializing_if = "Voice::is_default")]
    #[cfg_attr(test, ts(as = "Option<Voice>", optional))]
    pub voice: Voice,
}

/// Typing by voice (0.9.5, #182). The sound is heard on this computer only, by a model the
/// person downloads from Preferences; nothing of it is sent or kept.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct Voice {
    /// The microphone button in the window, and the shortcut in a text field.
    pub enabled: bool,
    /// The model that listens: `tiny`, `base` or `small` (see `cargoframe_voice::MODELS`).
    pub model: String,
    /// The language spoken: `ui` (the windows' language), `auto` (the model guesses), or a code.
    pub language: String,
    /// Write what is said in English whatever the language spoken.
    pub translate: bool,
    /// The microphone, by the name the system gives it; empty: the system's default (#188).
    pub microphone: String,
    /// Take the background noise (a fan, a hum) out before listening (#196). On by default.
    pub denoise: bool,
}

impl Default for Voice {
    fn default() -> Self {
        Self {
            enabled: false,
            model: "base".to_string(),
            language: "ui".to_string(),
            translate: false,
            microphone: String::new(),
            denoise: true,
        }
    }
}

impl Voice {
    fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// What CargoFrame may say in a notification. A notice can show up inside a recording of the
/// screen, so each kind can be switched off.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct Notifications {
    /// "CargoFrame is running", "CargoFrame is recording…", "Shared", "Saved locally".
    pub routine: bool,
    /// Something went wrong: a capture or a recording that failed, a share that did not go.
    pub problems: bool,
}

impl Default for Notifications {
    fn default() -> Self {
        Self {
            routine: true,
            problems: true,
        }
    }
}

/// The accent colour a new install starts with (the plan's design system).
pub const DEFAULT_ACCENT: &str = "#4f8ee0";

/// `#rrggbb` in lower case, from `#rrggbb` or `#rgb` in any case; `None` when it is not a colour.
pub fn normalize_accent(value: &str) -> Option<String> {
    let hex = value.trim().strip_prefix('#')?;
    if !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    match hex.len() {
        6 => Some(format!("#{}", hex.to_ascii_lowercase())),
        3 => Some(format!(
            "#{}",
            hex.chars()
                .flat_map(|c| [c, c])
                .collect::<String>()
                .to_ascii_lowercase()
        )),
        _ => None,
    }
}

impl General {
    /// The accent as red, green and blue; the default when the stored text is not a colour.
    pub fn accent_rgb(&self) -> [u8; 3] {
        let hex = normalize_accent(&self.accent).unwrap_or_else(|| DEFAULT_ACCENT.to_string());
        let n = u32::from_str_radix(&hex[1..], 16).unwrap_or(0x4f8ee0);
        [(n >> 16) as u8, (n >> 8) as u8, n as u8]
    }
}

impl Default for General {
    fn default() -> Self {
        Self {
            schema_version: Self::SCHEMA,
            theme: Theme::default(),
            memory_mode: MemoryMode::default(),
            check_updates: false,
            accent: DEFAULT_ACCENT.to_string(),
            background_depth: 0,
            animations: true,
            notifications: Notifications::default(),
            language: "system".to_string(),
            debug: false,
            favourite_connectors: Vec::new(),
            installed_services: Vec::new(),
            voice: Voice::default(),
        }
    }
}

impl Document for General {
    const SCHEMA: u32 = 1;
    const NAME: &'static str = "general";

    /// Updates as the organisation decided, and debug mode off when it forbids it.
    fn under(mut self, policy: &crate::Policy) -> Self {
        if let Some(on) = policy.check_updates {
            self.check_updates = on;
        }
        if !policy.allows_debug_mode() {
            self.debug = false;
        }
        self
    }
}

/// `safe.json`: what happens when sharing fails.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct Safe {
    pub schema_version: u32,
    /// Folder for the fallback zip. Empty means "ask me".
    pub folder: Option<String>,
    /// Seconds before a send counts as timed out.
    pub timeout_secs: u32,
    /// Retries after the first attempt.
    pub max_retries: u32,
}

impl Default for Safe {
    fn default() -> Self {
        Self {
            schema_version: Self::SCHEMA,
            folder: None,
            timeout_secs: 30,
            max_retries: 3,
        }
    }
}

impl Document for Safe {
    const SCHEMA: u32 = 1;
    const NAME: &'static str = "safe";
}

/// How the screen is captured for a video.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub enum VideoCapture {
    /// CargoFrame picks what suits this system.
    #[default]
    Auto,
    /// Windows, the old way (GDI): works almost everywhere, costs more CPU.
    Gdigrab,
    /// Windows, Desktop Duplication: the picture stays on the graphics card.
    Ddagrab,
    /// Linux with an X11 session.
    X11,
    /// Linux with a Wayland session: the desktop's screen sharing (portal and PipeWire), read
    /// by GStreamer.
    Wayland,
}

/// How a video is compressed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub enum VideoEncoder {
    /// CargoFrame picks what suits this system.
    #[default]
    Auto,
    /// On the processor: works everywhere.
    Software,
    Nvenc,
    Qsv,
    Amf,
    /// Windows' own encoder.
    MediaFoundation,
    Vaapi,
}

/// The corner of the recorded area the blinking dot is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub enum SignCorner {
    TopLeft,
    #[default]
    TopRight,
    BottomLeft,
    BottomRight,
}

/// What shows on screen while a trigger records, besides the notification and the tray.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct RecordingSign {
    /// A red outline around what is recorded.
    pub outline: bool,
    /// A red dot that blinks once a second.
    pub dot: bool,
    pub corner: SignCorner,
}

impl Default for RecordingSign {
    fn default() -> Self {
        Self {
            outline: true,
            dot: true,
            corner: SignCorner::TopRight,
        }
    }
}

/// `video.json`: how videos are recorded. Nothing here records by itself; a recording starts
/// from a trigger.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct Video {
    pub schema_version: u32,
    /// Folder that holds ffmpeg and ffprobe, or the ffmpeg program itself. Empty means "look
    /// next to CargoFrame, then on the search path".
    pub ffmpeg: Option<String>,
    pub capture: VideoCapture,
    pub encoder: VideoEncoder,
    pub fps: u32,
    /// How many seconds before the stop shortcut the clip starts, at most.
    pub window_secs: u32,
    /// Larger pictures are scaled down to this height. 0 keeps the screen's own size.
    pub max_height: u32,
    /// What shows on screen while recording.
    pub sign: RecordingSign,
    /// Holding a shortcut for two seconds starts (and stops) a recording that goes on: each
    /// short press then opens the window with the last seconds, and recording carries on.
    pub continuous: bool,
    /// A recording of the window in focus follows it when it is moved: the whole screen is
    /// recorded and the clip is cropped to where the window is, moment by moment. It costs more
    /// (a larger picture to encode), so it is off unless asked for.
    pub follow_window: bool,
}

impl Video {
    pub const MIN_FPS: u32 = 5;
    pub const MAX_FPS: u32 = 60;
    pub const MAX_WINDOW_SECS: u32 = 30;
    /// How long a shortcut is held to start or stop a continuous recording.
    pub const HOLD_MS: u64 = 2000;
    /// A continuous recording stops by itself after this long (ffmpeg is told so).
    pub const MAX_CONTINUOUS_SECS: u32 = 12 * 3600;
}

impl Default for Video {
    fn default() -> Self {
        Self {
            schema_version: Self::SCHEMA,
            ffmpeg: None,
            capture: VideoCapture::Auto,
            encoder: VideoEncoder::Auto,
            fps: 30,
            // a new install keeps 15 s at the screen's own height (0); a saved video.json keeps its values
            window_secs: 15,
            max_height: 0,
            sign: RecordingSign::default(),
            continuous: false,
            follow_window: false,
        }
    }
}

impl Document for Video {
    const SCHEMA: u32 = 1;
    const NAME: &'static str = "video";
}

/// What a trigger captures.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CaptureMode {
    /// The window in focus; the display it is on when there is none (or it cannot be read).
    #[default]
    ActiveWindow,
    /// The display under the mouse pointer.
    Display,
    /// Every display as one picture.
    AllDisplays,
}

/// `triggers/<id>.json`: a shortcut that captures and opens one layout.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Trigger {
    pub schema_version: u32,
    pub name: String,
    pub enabled: bool,
    /// Canonical form, e.g. `Ctrl+Shift+F9`. Empty means "tray menu only".
    pub shortcut: String,
    pub capture: CaptureMode,
    /// `layouts/<id>.json`. Each trigger has its own layout in V1.
    pub layout_id: Option<String>,
}

impl Default for Trigger {
    fn default() -> Self {
        Self {
            schema_version: Self::SCHEMA,
            name: String::new(),
            enabled: true,
            shortcut: String::new(),
            capture: CaptureMode::default(),
            layout_id: None,
        }
    }
}

impl Document for Trigger {
    const SCHEMA: u32 = 1;
    const NAME: &'static str = "trigger";
}

/// Every text in `value` with its values written the short way (#178): `{{rule.gpu}}` → `{gpu}`.
/// `double` keeps double braces (a custom API's body). What each text gives does not change.
fn modernize(value: &mut Value, double: bool) {
    match value {
        Value::String(s) if s.contains('{') => *s = template::modernize(s, double),
        Value::Array(list) => list.iter_mut().for_each(|v| modernize(v, double)),
        Value::Object(map) => map.values_mut().for_each(|v| modernize(v, double)),
        _ => {}
    }
}

/// `layouts/<id>.json` is the layout model itself. 1 → 2: values written the short way.
impl Document for Layout {
    const SCHEMA: u32 = cargoframe_layout::SCHEMA_VERSION;
    const NAME: &'static str = "layout";
    fn migrate(from: u32, mut value: Value) -> Result<Value, ConfigError> {
        if from == 1 {
            modernize(&mut value, false);
        }
        Ok(value)
    }
}

/// `rules/<id>.json` is the data rule itself. 1 → 2: the values a value is made from written the
/// short way; nothing else, since what a rule looks for in a file is the file's own text.
impl Document for Rule {
    const SCHEMA: u32 = 2;
    const NAME: &'static str = "rule";
    fn migrate(from: u32, mut value: Value) -> Result<Value, ConfigError> {
        fn choices(v: &mut Value) {
            match v {
                Value::Object(map) => {
                    for (key, inner) in map.iter_mut() {
                        if key == "choices" {
                            modernize(inner, false);
                        } else {
                            choices(inner);
                        }
                    }
                }
                Value::Array(list) => list.iter_mut().for_each(choices),
                _ => {}
            }
        }
        if from == 1 {
            choices(&mut value);
        }
        Ok(value)
    }
    fn named(self, id: &str) -> Self {
        Rule::named(self, id)
    }
}

/// `infotypes/<id>.json`. 1 → 2: values written the short way.
impl Document for crate::infotype::InfoType {
    const SCHEMA: u32 = 2;
    const NAME: &'static str = "infotype";
    fn migrate(from: u32, mut value: Value) -> Result<Value, ConfigError> {
        if from == 1 {
            modernize(&mut value, false);
        }
        Ok(value)
    }
}

/// `chats.json`: pinned and recent Claude chats. Stored beside `general.json`.
impl Document for ChatList {
    const SCHEMA: u32 = 1;
    const NAME: &'static str = "chats";
}

/// `connections/<id>.json`: how to reach one service. Secrets are not in it.
/// 1 → 2: `{{rule.x}}` written `{{x}}` (a custom API's body keeps its double braces).
impl Document for cargoframe_connectors::Connection {
    const SCHEMA: u32 = 2;
    const NAME: &'static str = "connection";
    fn migrate(from: u32, mut value: Value) -> Result<Value, ConfigError> {
        if from == 1 {
            modernize(&mut value, true);
        }
        Ok(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Dirs, Kind, Store};
    use serde_json::json;

    /// A layout, a data rule, a field fill and a connection from before 0.9.4 are brought to the
    /// short writing when read, each once, with its file kept as it was beside it, and give the
    /// same texts as before (#178).
    #[test]
    fn the_older_writing_of_values_is_brought_up_to_date() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(Dirs::under(dir.path()));
        let layouts = dir.path().join("config/layouts");
        std::fs::create_dir_all(&layouts).unwrap();
        let old = json!({
            "schema_version": 1, "name": "Bug",
            "blocks": [
                {"id": "d", "type": "text", "title": "Description", "rect": {"x": 0, "y": 0, "w": 6, "h": 2},
                 "default_text": "{{rule.gpu}} in {{ app.exe }} {code}x{code} \\{{rule.kept}}"},
                {"id": "tags", "type": "tags", "title": "Labels", "rect": {"x": 0, "y": 2, "w": 6, "h": 1},
                 "tags": ["gpu-{{rule.gpu}}", "{platforms}"]}
            ]
        });
        let path = layouts.join("bug.json");
        std::fs::write(&path, old.to_string()).unwrap();
        let layout: Layout = store.load_item(Kind::Layouts, "bug").unwrap().unwrap();
        let now = serde_json::to_value(&layout).unwrap();
        assert_eq!(
            now["blocks"][0]["default_text"],
            "{gpu} in {app.exe} {code}x{code} \\{{rule.kept}}"
        );
        assert_eq!(
            now["blocks"][1]["tags"],
            json!(["gpu-{gpu}", "{platforms}"])
        );
        // the file is the new one, the old one kept beside it
        let on_disk: Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(on_disk["schema_version"], cargoframe_layout::SCHEMA_VERSION);
        assert!(on_disk.to_string().contains("gpu-{gpu}"));
        assert!(layouts.join("bug.json.bak-v1").exists());
        // read again: nothing more changes
        let again: Layout = store.load_item(Kind::Layouts, "bug").unwrap().unwrap();
        assert_eq!(serde_json::to_value(&again).unwrap(), now);

        // a value made from others: its choices only, never what the rule looks for in a file
        let rule = json!({"values": [
            {"key": "full", "find": {"type": "combine", "choices": [
                {"value": "{{rule.stream}}_{{rule.change}}", "when": [{"value": "{{rule.shelf}}", "test": "found"}]}]}},
            {"key": "odd", "find": {"type": "pick", "lines_with": "{{rule.x}}:"}}
        ]});
        let rule = <Rule as Document>::migrate(1, rule).unwrap();
        assert_eq!(
            rule["values"][0]["find"]["choices"][0]["value"],
            "{stream}_{change}"
        );
        assert_eq!(
            rule["values"][0]["find"]["choices"][0]["when"][0]["value"],
            "{shelf}"
        );
        assert_eq!(rule["values"][1]["find"]["lines_with"], "{{rule.x}}:");

        // a field fill's steps
        let fill = json!({"steps": [{"then": [{"do": "add", "text": "gpu-{{rule.gpu}}"}]}]});
        let fill = <crate::infotype::InfoType as Document>::migrate(1, fill).unwrap();
        assert_eq!(fill["steps"][0]["then"][0]["text"], "gpu-{gpu}");

        // a custom API's body keeps its double braces, and JSON's own
        let conn = json!({"settings": {"body": {"template": "{\"v\": \"{{rule.v}}\", \"p\": \"{{prompt}}\"}"}}});
        let conn = <cargoframe_connectors::Connection as Document>::migrate(1, conn).unwrap();
        assert_eq!(
            conn["settings"]["body"]["template"],
            "{\"v\": \"{{v}}\", \"p\": \"{{prompt}}\"}"
        );
    }

    /// The settings a new install starts with, for the window (`ui/src/lib/generated`, beside
    /// the types ts-rs writes): its pages show them until the real ones arrive, and the in-memory
    /// backend starts from them. Written by `cargo test`, compared by check.sh and CI.
    #[test]
    fn the_window_gets_the_default_settings() {
        let dir = std::env::var("TS_RS_EXPORT_DIR")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|_| {
                std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ui/src/lib/generated")
            });
        let defaults = serde_json::json!({
            "general": super::General::default(),
            "video": super::Video::default(),
            "safe": super::Safe::default(),
        });
        std::fs::create_dir_all(&dir).unwrap();
        let text = serde_json::to_string_pretty(&defaults).unwrap() + "\n";
        std::fs::write(dir.join("defaults.json"), text).unwrap();
        // the one list of keys (cargoframe-keys), for the shortcut box: how a press is written,
        // what its keycap shows, and whether CargoFrame watches it itself
        let keys: Vec<_> = cargoframe_keys::CODES
            .iter()
            .filter(|c| !c.modifier)
            .map(|c| {
                serde_json::json!({
                    "code": c.name, "name": c.short(), "label": c.label,
                    "alone": c.alone, "system": c.system,
                })
            })
            .collect();
        let text = serde_json::to_string_pretty(&keys).unwrap() + "\n";
        std::fs::write(dir.join("keys.json"), text).unwrap();
        // the limits and value names the window checks as the program does
        use cargoframe_layout::model as m;
        let limits = serde_json::json!({
            "max_tags": m::MAX_TAGS, "max_tag_chars": m::MAX_TAG_CHARS,
            "min_tabs": m::MIN_TABS, "max_tabs": m::MAX_TABS, "min_tabs_size": m::MIN_TABS_SIZE,
            "max_sharing_buttons": cargoframe_layout::MAX_SHARING_BUTTONS,
            "value_groups": cargoframe_context::template::GROUPS,
            "reserved_names": cargoframe_context::template::RESERVED,
        });
        let text = serde_json::to_string(&limits).unwrap() + "\n";
        std::fs::write(dir.join("limits.json"), text).unwrap();
    }

    #[test]
    fn an_accent_is_a_hash_and_three_or_six_hex_digits() {
        assert_eq!(normalize_accent("#4F8EE0").as_deref(), Some("#4f8ee0"));
        assert_eq!(normalize_accent("  #abc ").as_deref(), Some("#aabbcc"));
        for bad in ["", "4f8ee0", "#4f8ee", "#4f8ee0ff", "#gggggg", "blue", "#"] {
            assert_eq!(normalize_accent(bad), None, "{bad}");
        }
    }

    #[test]
    fn the_accent_starts_as_the_plans_blue_and_a_bad_value_counts_as_that() {
        let mut g = General::default();
        assert_eq!(g.accent, "#4f8ee0");
        assert_eq!(g.accent_rgb(), [0x4f, 0x8e, 0xe0]);
        g.accent = "#102030".into();
        assert_eq!(g.accent_rgb(), [0x10, 0x20, 0x30]);
        g.accent = "not a colour".into();
        assert_eq!(g.accent_rgb(), [0x4f, 0x8e, 0xe0]);
    }

    #[test]
    fn an_older_general_file_without_an_accent_gets_the_default() {
        let g: General = serde_json::from_str(
            r#"{"schema_version":1,"theme":"dark","memory_mode":"balanced","check_updates":false}"#,
        )
        .unwrap();
        assert_eq!(g.accent, DEFAULT_ACCENT);
        assert_eq!(g.theme, Theme::Dark);
    }
}

//! Built-in `{{variables}}` available to text blocks, prompts and info types.
//!
//! | name             | value                                               |
//! |------------------|-----------------------------------------------------|
//! | `app.exe`        | file name of the program in focus (`Code.exe`)      |
//! | `app.path`       | full path of that program                           |
//! | `app.title`      | the title of its window                             |
//! | `project.folder` | the project folder found by climbing from the path  |
//! | `project.name`   | that folder's name                                  |
//! | `capture.date`   | `YYYY-MM-DD`, local time                            |
//! | `capture.time`   | `HH:MM:SS`, local time                              |
//! | `system.os`      | the system and its version (`Windows 11 Pro 24H2 (26100)`) |
//! | `system.cpu`     | the processor, with its threads                     |
//! | `system.ram`     | the memory (`32 GB`)                                |
//! | `system.gpu`     | the graphics cards                                  |
//! | `system.gpu_driver` | their drivers' versions                          |
//! | `system.screens` | the screens and their sizes, the main one first     |
//! | `system.computer`| the computer's name                                 |
//!
//! The `system.*` values are filled in by the program (they are read from the computer once,
//! the screens at each capture).
//!
//! Values that cannot be known (no program in focus, no folder found) are left out, so a
//! `{{name}}` that depends on them shows as unresolved instead of as an empty string.

use cargoframe_context::climb::{resolve_project_folder, Match, Resolution};
use cargoframe_context::template;
use cargoframe_i18n::{t, tf};
use cargoframe_layout::{BlockKind, Layout, ValueSource};
use std::collections::{BTreeMap, BTreeSet};

/// Every built-in name, for the builder's variable picker and for validation.
pub const NAMES: [&str; 18] = [
    "app.exe",
    "app.path",
    "app.title",
    "app.url",
    "app.link",
    "project.folder",
    "project.name",
    "capture.date",
    "capture.time",
    "capture.screenshot",
    "capture.recording",
    "system.os",
    "system.cpu",
    "system.ram",
    "system.gpu",
    "system.gpu_driver",
    "system.screens",
    "system.computer",
];

/// A short description of each built-in variable, for the builder's variable picker.
pub fn describe_name(name: &str) -> &'static str {
    match name {
        "app.exe" => cargoframe_i18n::t("File name of the program in focus"),
        "app.path" => cargoframe_i18n::t("Full path of that program"),
        "app.title" => cargoframe_i18n::t("The title of its window"),
        "app.url" => cargoframe_i18n::t(
            "The address of the page a browser or an app shows (Windows); a Teams chat's through a Teams connection",
        ),
        "app.link" => cargoframe_i18n::t(
            "The window's title as a link to that page (its title alone without one)",
        ),
        "project.folder" => cargoframe_i18n::t("The project folder found from the program's path"),
        "project.name" => cargoframe_i18n::t("That folder's name"),
        "capture.date" => cargoframe_i18n::t("Date of the capture (YYYY-MM-DD)"),
        "capture.time" => cargoframe_i18n::t("Time of the capture (HH:MM:SS)"),
        "capture.screenshot" => {
            cargoframe_i18n::t("The screenshot, shown here in the text (Jira, GitHub, Teams)")
        }
        "capture.recording" => {
            cargoframe_i18n::t("The recording, shown here in the text (Jira, GitHub)")
        }
        "system.os" => cargoframe_i18n::t("The system and its version"),
        "system.cpu" => cargoframe_i18n::t("The processor"),
        "system.ram" => cargoframe_i18n::t("The memory"),
        "system.gpu" => cargoframe_i18n::t("The graphics cards"),
        "system.gpu_driver" => cargoframe_i18n::t("The versions of their drivers"),
        "system.screens" => cargoframe_i18n::t("The screens and their sizes, the main one first"),
        "system.computer" => cargoframe_i18n::t("The computer's name"),
        _ => "",
    }
}

/// Local date and time, supplied by the caller so this crate stays free of clock code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Moment {
    pub year: i32,
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
}

impl Moment {
    pub fn date(&self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }

    pub fn time(&self) -> String {
        format!("{:02}:{:02}:{:02}", self.hour, self.minute, self.second)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Builtins {
    pub values: BTreeMap<String, String>,
    pub project: Option<Resolution>,
}

/// Last component of a path written with `/` or `\`.
fn last_part(path: &str) -> &str {
    path.trim_end_matches(['/', '\\'])
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("")
}

pub fn builtins(exe_path: Option<&str>, title: Option<&str>, now: Moment) -> Builtins {
    let mut values = BTreeMap::new();
    let mut project = None;
    if let Some(path) = exe_path.filter(|p| !p.is_empty()) {
        values.insert("app.path".to_string(), path.to_string());
        let exe = last_part(path);
        if !exe.is_empty() {
            values.insert("app.exe".to_string(), exe.to_string());
        }
        if let Some(found) = resolve_project_folder(path) {
            values.insert("project.folder".to_string(), found.folder.clone());
            let name = last_part(&found.folder);
            if !name.is_empty() {
                values.insert("project.name".to_string(), name.to_string());
            }
            project = Some(found);
        }
    }
    if let Some(t) = title.filter(|t| !t.is_empty()) {
        values.insert("app.title".to_string(), t.to_string());
    }
    values.insert("capture.date".to_string(), now.date());
    values.insert("capture.time".to_string(), now.time());
    // their places stay in the text as they are: the share puts the files there
    values.insert(
        "capture.screenshot".to_string(),
        "{{capture.screenshot}}".to_string(),
    );
    values.insert(
        "capture.recording".to_string(),
        "{{capture.recording}}".to_string(),
    );
    Builtins { values, project }
}

/// `{app.url}` and `{app.link}` (#84): the page's address, and the window's title as a link to it
/// written `[title](address)`, which each service then writes its own way. Without an address,
/// the link is the title alone.
pub fn address(title: Option<&str>, url: Option<&str>) -> Vec<(String, String)> {
    // a bracket in the title would end the link's words early
    let words = title
        .map(|t| t.trim().replace('[', "(").replace(']', ")"))
        .filter(|t| !t.is_empty());
    let mut out = Vec::new();
    if let Some(url) = url {
        out.push(("app.url".to_string(), url.to_string()));
    }
    match (words, url) {
        (Some(w), Some(u)) => out.push(("app.link".to_string(), format!("[{w}]({u})"))),
        (None, Some(u)) => out.push(("app.link".to_string(), u.to_string())),
        (Some(w), None) => out.push(("app.link".to_string(), w)),
        (None, None) => {}
    }
    out
}

/// The data rules a layout actually uses: `{<key>}` or `{{rule.<key>}}` in text blocks and tags, and rule sources in
/// sharing mappings. Rules nothing refers to are never reported on.
pub fn referenced_rules(layout: &Layout) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for block in &layout.blocks {
        match &block.kind {
            BlockKind::Text(t) => {
                for name in template::variables(&t.default_text) {
                    if let Some(key) = template::rule_key(&name) {
                        out.insert(key.to_string());
                    }
                }
            }
            BlockKind::Tags(t) => {
                for name in t.tags.iter().flat_map(|tag| template::variables(tag)) {
                    if let Some(key) = template::rule_key(&name) {
                        out.insert(key.to_string());
                    }
                }
            }
            BlockKind::SharingButton(b) => {
                for m in &b.mappings {
                    if let ValueSource::Rule(id) = &m.source {
                        out.insert(id.clone());
                    }
                }
            }
            _ => {}
        }
    }
    out
}

/// A short phrase for how the folder was found, for a tooltip.
pub fn describe(how: &Match) -> String {
    match how {
        Match::SameName { levels_up: 0 } => {
            cargoframe_i18n::t("the folder holding the program has its name").into()
        }
        Match::SameName { levels_up } => tf(
            "{levels_up} folder(s) above the program has its name",
            &[("levels_up", &levels_up)],
        ),
        Match::ParentFallback => {
            t("no folder has the program's name, so its own folder is used").into()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: Moment = Moment {
        year: 2026,
        month: 10,
        day: 3,
        hour: 9,
        minute: 5,
        second: 7,
    };

    #[test]
    fn the_link_is_the_title_to_the_page_or_the_title_alone() {
        let v: BTreeMap<_, _> = address(
            Some("Chat [1] | Teams"),
            Some("https://teams.microsoft.com/x"),
        )
        .into_iter()
        .collect();
        assert_eq!(v["app.url"], "https://teams.microsoft.com/x");
        assert_eq!(
            v["app.link"],
            "[Chat (1) | Teams](https://teams.microsoft.com/x)"
        );
        let v: BTreeMap<_, _> = address(Some("Notes"), None).into_iter().collect();
        assert!(!v.contains_key("app.url"));
        assert_eq!(v["app.link"], "Notes");
        assert!(address(None, None).is_empty());
    }

    #[test]
    fn windows_program_in_a_same_named_folder() {
        let b = builtins(
            Some(r"C:\Dev\Foo\bin\Release\Foo.exe"),
            Some("Foo - Editor"),
            NOW,
        );
        assert_eq!(b.values["app.exe"], "Foo.exe");
        assert_eq!(b.values["project.folder"], r"C:\Dev\Foo");
        assert_eq!(b.values["project.name"], "Foo");
        assert_eq!(b.values["app.title"], "Foo - Editor");
        assert_eq!(b.values["capture.date"], "2026-10-03");
        assert_eq!(b.values["capture.time"], "09:05:07");
        assert!(matches!(b.project.unwrap().how, Match::SameName { .. }));
    }

    #[test]
    fn linux_program_without_a_same_named_folder_uses_its_own_folder() {
        let b = builtins(Some("/usr/bin/firefox"), None, NOW);
        assert_eq!(b.values["project.folder"], "/usr/bin");
        assert_eq!(b.values["project.name"], "bin");
        assert!(!b.values.contains_key("app.title"));
        assert_eq!(b.project.unwrap().how, Match::ParentFallback);
    }

    #[test]
    fn nothing_known_about_the_program_leaves_only_the_clock_and_the_media_places() {
        let b = builtins(None, None, NOW);
        assert_eq!(b.values.len(), 4);
        // the places for the screenshot and the recording stay as they are, for the share
        assert_eq!(b.values["capture.screenshot"], "{{capture.screenshot}}");
        assert!(b.project.is_none());
        let b = builtins(Some(""), Some(""), NOW);
        assert_eq!(b.values.len(), 4);
    }

    #[test]
    fn every_documented_name_can_be_produced() {
        let mut b = builtins(Some("/opt/App/bin/App"), Some("t"), NOW);
        // the page's address is read by the app for a layout that uses it (`address`)
        b.values.extend(address(Some("t"), Some("https://x.io")));
        // the computer's values are added by the app, from what it read at start
        for name in NAMES.iter().filter(|n| !n.starts_with("system.")) {
            assert!(b.values.contains_key(*name), "{name} missing");
        }
    }

    #[test]
    fn describing_the_match() {
        assert!(describe(&Match::ParentFallback).contains("own folder"));
        assert!(describe(&Match::SameName { levels_up: 2 }).contains('2'));
    }
    #[test]
    fn only_rules_the_layout_uses_are_referenced() {
        use cargoframe_layout::{
            Block, InfoMapping, OnSuccess, Rect, SharingButton, TextBlock, ValueSource,
        };
        let r = |x| Rect {
            x,
            y: 0,
            w: 2,
            h: 1,
        };
        let layout = Layout {
            accepts_input: false,
            columns: cargoframe_layout::GRID_COLUMNS,
            id: String::new(),
            name: String::new(),
            blocks: vec![
                Block {
                    id: "t".into(),
                    rect: r(0),
                    shown_when: None,
                    kind: BlockKind::Text(TextBlock {
                        title: String::new(),
                        placement: Default::default(),
                        role: Default::default(),
                        default_text: "{{rule.build}} {{project.name}} {{rule.build}}".into(),
                        formatting: true,
                        one_line: false,
                    }),
                },
                Block {
                    id: "s".into(),
                    rect: r(2),
                    shown_when: None,
                    kind: BlockKind::SharingButton(SharingButton {
                        label: String::new(),
                        connection_id: None,
                        prompt_block_id: None,
                        mappings: vec![
                            InfoMapping {
                                field: "f".into(),
                                source: ValueSource::Rule("owner".into()),
                                update: None,
                            },
                            InfoMapping {
                                field: "g".into(),
                                source: ValueSource::Fixed("rule.nope".into()),
                                update: None,
                            },
                        ],
                        on_success: OnSuccess::KeepOpen,
                        send: Default::default(),
                        required: Vec::new(),
                        react: false,
                        ..Default::default()
                    }),
                },
            ],
        };
        let got: Vec<_> = referenced_rules(&layout).into_iter().collect();
        assert_eq!(got, ["build", "owner"]);
    }
}

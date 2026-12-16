//! The JSON the CargoFrame window receives when it opens.

use crate::files::{FileEntry, PlaceFound, Scan};
use cargoframe_context::template;
use cargoframe_handoff::ChatList;
use cargoframe_i18n::{msg, t, tf};
use cargoframe_layout::{
    reach, sharing_mode, sharing_state, validate, Block, BlockKind, Code, DropdownBlock,
    DropdownSource, FieldNeed, Layout, Reach, Registry, Severity, SharingMode, SharingState,
};
use serde::Serialize;
use std::collections::BTreeMap;

/// Why the window has no layout to draw.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LayoutProblem {
    /// The trigger has no layout yet: an empty window with an "Edit layout" hint.
    NotSet,
    /// The trigger names a layout whose file is gone.
    Missing(String),
    /// The layout file could not be read.
    Unreadable(String),
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct AppView {
    pub title: String,
    pub exe_path: Option<String>,
    pub exe_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ProjectView {
    pub folder: String,
    pub name: String,
    /// Plain-language note on how the folder was found.
    pub how: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ImageView {
    pub width: u32,
    pub height: u32,
}

/// The recording a video trigger made, as the window needs to know it.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct VideoView {
    pub width: u32,
    pub height: u32,
    pub duration_ms: u64,
    pub bytes: u64,
    /// The recording has a sound track (the player shows its volume only then).
    pub audio: bool,
    /// The part the window starts cropped to (the window in focus, in a continuous recording of
    /// the whole screen), in the recording's pixels. The person can change it or take it away.
    pub crop: Option<CropView>,
    /// With `crop`: where its corner goes as the recorded window was moved, on the clip's
    /// timeline (it slides from one place to the next). Empty when the window stayed put.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub follow: Vec<PlaceView>,
    /// The keys pressed, each line with when it shows (the layout's Video block asks for them).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub keys: Vec<KeyLine>,
    /// When the clip starts, on the computer's clock (milliseconds since 1970, UTC): the window
    /// shows the time of each moment over it, and a log viewer can keep the lines written then.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub started_at_ms: Option<u64>,
}

/// Where a following crop's corner is at a moment, in the recording's pixels.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
pub struct PlaceView {
    pub at_ms: u64,
    pub x: u32,
    pub y: u32,
}

/// A line of keys shown over a recording, on its timeline.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct KeyLine {
    pub from_ms: u64,
    pub to_ms: u64,
    pub text: String,
}

/// A part of a recording, in its pixels.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
pub struct CropView {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct TextState {
    pub value: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct DropdownOption {
    pub value: String,
    pub label: String,
    /// Group heading ("Pinned", "Recent"), if any.
    pub group: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DropdownStatus {
    Ready,
    /// The options come from a web service and are fetched by the window.
    Loading,
    /// The connection is missing or signed out.
    NeedsConnection,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct DropdownState {
    pub status: DropdownStatus,
    pub options: Vec<DropdownOption>,
    pub selected: Option<String>,
    pub message: Option<String>,
    /// The service searches the list for what is typed (people, teams): the window asks again
    /// as the person types instead of narrowing what it has.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub search: bool,
    /// The blocks to fill first, in order (#82): Jira's issue types wait for the block that
    /// gives the project. The window asks for the list with the first one's choice, and again
    /// when it changes.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub after: Vec<String>,
    /// The blocks whose values narrow the list without making it wait, with the field each
    /// fills (Jira's tickets to update: the open ones with the labels and components picked).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub filters: Vec<ListFilter>,
    /// The steps of the path after the first choice, as the service names them (#136).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub steps: Vec<StepView>,
    /// It may be left empty, this entry first ("No parent", or "None" for a block the layout
    /// makes optional): the window starts on it unless the builder set a choice (#140).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub none: Option<String>,
    /// What is typed or pasted is kept when it is not in the list (a thread's link, a key).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub free: bool,
}

/// A step of a dropdown's path, as the window shows it.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct StepView {
    /// What it is called ("Issue type", "Thread or post").
    pub label: String,
    /// The entry that chooses nothing ("No parent"); `None`: one must be chosen.
    pub none: Option<String>,
    /// Something not listed may be typed or pasted (a thread's link, an issue key).
    pub free: bool,
}

/// A block whose value is asked along with a list: `field` is what the service calls it.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ListFilter {
    pub field: String,
    pub block: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct FilesState {
    pub entries: Vec<FileEntry>,
    pub truncated: bool,
    pub problem: Option<String>,
    /// What each folder looked in held. One entry (or none) for the default; the window says
    /// where the files came from when there are several.
    pub places: Vec<PlaceFound>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct IssueView {
    pub block_id: Option<String>,
    /// `error`, `warning` or `debug`.
    pub severity: &'static str,
    pub code: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct SharingView {
    pub enabled: bool,
    /// Why the button is disabled, in words.
    pub reasons: Vec<String>,
    /// `send`, or `save_locally` when the button has no active connection (it then reads
    /// "Save locally" whatever label the layout gives it).
    pub mode: &'static str,
    /// What pressing the button does, when it is not obvious.
    pub note: Option<String>,
    /// The kind of destination (`jira`, `claude`...) the button sends to, which gives it its
    /// colour. `None` when the button saves a zip on this computer.
    pub kind: Option<&'static str>,
    /// What this button does with each other block of the layout, and what its destination can
    /// take at all.
    pub reach: Option<Reach>,
    /// The fields its service refuses to share without: the window names a block that sends one
    /// and is still empty, and keeps the button grey.
    pub needs: Vec<FieldNeed>,
}

/// Why "Save locally" is disabled. The same words are used when the share is refused.
pub const NEEDS_SAVE_FOLDER: &str = cargoframe_i18n::msg!(
    "Set a \u{201c}Folder for saved zips\u{201d} in Settings, Files & backup, When a share fails to save locally"
);

#[derive(Debug, Clone, Serialize)]
pub struct SessionView {
    pub session_id: u64,
    pub trigger_id: String,
    pub trigger_name: String,
    /// `None` when there is nothing to draw; see `layout_problem`.
    pub layout: Option<Layout>,
    pub layout_problem: Option<String>,
    /// `window`, `display` or `all_displays`.
    pub subject: &'static str,
    pub notes: Vec<String>,
    pub app: Option<AppView>,
    pub project: Option<ProjectView>,
    pub image: ImageView,
    /// The recording, for a capture made by a video trigger; `None` for a screenshot.
    pub video: Option<VideoView>,
    pub variables: BTreeMap<String, String>,
    pub texts: BTreeMap<String, TextState>,
    /// The tags each Tags block starts with.
    pub tags: BTreeMap<String, TagsState>,
    pub files: BTreeMap<String, FilesState>,
    pub dropdowns: BTreeMap<String, DropdownState>,
    pub issues: Vec<IssueView>,
    pub sharing: BTreeMap<String, SharingView>,
    /// When the capture was made (milliseconds since 1970, UTC); a log viewer can show the lines
    /// written around then.
    pub captured_at_ms: u64,
    /// How the lines of the files the data rules found write their time, so a log viewer showing
    /// one of them searches by time with it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub log_times: Vec<LogTimeView>,
}

/// A file a data rule found, and how its lines write their time.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct LogTimeView {
    /// Relative to the project folder, with `/`.
    pub file: String,
    pub format: String,
    /// The rule that says it.
    pub rule: String,
}

/// The tags a Tags block starts with, from its own list and the capture's values.
#[derive(Debug, Clone, Default, Serialize, PartialEq, Eq)]
pub struct TagsState {
    pub tags: Vec<String>,
    /// How many were left out over the limit.
    pub over: usize,
    /// The service searches its list for what is typed (Jira's labels and components).
    pub search: bool,
    /// The blocks whose choice the list is asked with (Jira's components: the project's).
    pub after: Vec<String>,
}

/// The tags of a block: each of its entries with the values filled in; one whose values are not
/// all found is left out ("if the GPU is found, tag it").
pub fn starting_tags(
    block: &cargoframe_layout::TagsBlock,
    variables: &BTreeMap<String, String>,
) -> TagsState {
    let lookup = |name: &str| {
        variables
            .get(name)
            .filter(|v| !v.trim().is_empty())
            .cloned()
    };
    let rendered: Vec<String> = block
        .tags
        .iter()
        .map(|t| template::render(t, lookup))
        .filter(|r| r.unresolved.is_empty())
        .map(|r| r.text)
        .collect();
    let (tags, over) = cargoframe_layout::split_tags(rendered.iter().map(String::as_str));
    TagsState {
        tags,
        over,
        ..TagsState::default()
    }
}

pub struct Inputs<'a> {
    pub session_id: u64,
    pub trigger_id: &'a str,
    pub trigger_name: &'a str,
    pub layout: Result<&'a Layout, LayoutProblem>,
    pub subject: &'static str,
    pub notes: Vec<String>,
    pub app: Option<AppView>,
    pub project: Option<ProjectView>,
    pub image: ImageView,
    pub variables: &'a BTreeMap<String, String>,
    pub chats: &'a ChatList,
    pub registry: &'a dyn Registry,
    /// The "Folder for saved zips" setting. A button with no active connection saves there.
    pub local_folder: Option<&'a str>,
    /// Lists the files of a Files block. Called once per block.
    pub scan: &'a dyn Fn(&cargoframe_layout::FilesBlock) -> Scan,
}

fn severity_name(s: Severity) -> &'static str {
    match s {
        Severity::Error => "error",
        Severity::Warning => "warning",
        Severity::Debug => "debug",
    }
}

fn code_name(c: Code) -> String {
    let debug = format!("{c:?}");
    let mut out = String::new();
    for (i, ch) in debug.chars().enumerate() {
        if ch.is_ascii_uppercase() && i > 0 {
            out.push('_');
        }
        out.push(ch.to_ascii_lowercase());
    }
    out
}

fn problem_text(p: &LayoutProblem) -> String {
    match p {
        LayoutProblem::NotSet => cargoframe_i18n::t("This shortcut has no layout yet.").into(),
        LayoutProblem::Missing(id) => cargoframe_i18n::tf(
            "The layout \u{201c}{id}\u{201d} no longer exists.",
            &[("id", id)],
        ),
        LayoutProblem::Unreadable(why) => {
            cargoframe_i18n::tf("The layout could not be read: {why}", &[("why", why)])
        }
    }
}

fn claude_options(chats: &ChatList) -> Vec<DropdownOption> {
    let mut out: Vec<DropdownOption> = chats
        .ordered()
        .into_iter()
        .map(|e| DropdownOption {
            value: e.id.as_str().to_string(),
            label: e.title.clone(),
            group: Some(
                t(if e.pinned {
                    msg!("Pinned")
                } else {
                    msg!("Recent")
                })
                .to_string(),
            ),
        })
        .collect();
    out.push(DropdownOption {
        value: "new".into(),
        label: t("New chat").into(),
        group: None,
    });
    out
}

fn dropdown_state(block: &Block, layout: &Layout, inputs: &Inputs<'_>) -> Option<DropdownState> {
    let BlockKind::Dropdown(d) = &block.kind else {
        return None;
    };
    Some(match &d.source {
        DropdownSource::ClaudeChats => {
            let options = claude_options(inputs.chats);
            // Re-use the most recently used chat; the first option otherwise.
            let selected = options.first().map(|o| o.value.clone());
            DropdownState {
                status: DropdownStatus::Ready,
                options,
                selected,
                message: None,
                search: false,
                after: Vec::new(),
                filters: Vec::new(),
                steps: Vec::new(),
                none: None,
                free: false,
            }
        }
        DropdownSource::WebApi {
            connection_id,
            options_id,
        } => match inputs.registry.connection(connection_id) {
            Some(c) if c.state == cargoframe_layout::ConnectionState::Connected => DropdownState {
                status: DropdownStatus::Loading,
                options: Vec::new(),
                selected: None,
                message: None,
                search: inputs.registry.list_searches(
                    connection_id,
                    options_id.split(':').next().unwrap_or_default(),
                ),
                after: after(layout, connection_id, options_id, inputs.registry),
                filters: filters(layout, connection_id, options_id, inputs.registry),
                steps: steps(d, connection_id, options_id, inputs.registry),
                ..emptiness(
                    d,
                    inputs.registry.list_info(
                        connection_id,
                        options_id.split(':').next().unwrap_or_default(),
                    ),
                )
            },
            _ => DropdownState {
                status: DropdownStatus::NeedsConnection,
                options: Vec::new(),
                selected: None,
                message: Some(tf(
                    "Connect \"{connection_id}\" in Settings to load these options",
                    &[("connection_id", &connection_id)],
                )),
                search: false,
                after: Vec::new(),
                filters: Vec::new(),
                steps: Vec::new(),
                ..emptiness(d, cargoframe_layout::ListInfo::default())
            },
        },
    })
}

/// Whether a dropdown may be left empty and typed in: as its list says (Jira's parents: "No
/// parent", a key typed), or as the layout makes the block optional ("None", a link pasted).
/// Only `none` and `free` of the state are filled; the rest is to be given.
fn emptiness(d: &DropdownBlock, list: cargoframe_layout::ListInfo) -> DropdownState {
    DropdownState {
        status: DropdownStatus::Loading,
        options: Vec::new(),
        selected: None,
        message: None,
        search: false,
        after: Vec::new(),
        filters: Vec::new(),
        steps: Vec::new(),
        none: list
            .none
            .or_else(|| d.optional.then(|| t("None").to_string())),
        free: list.free || d.optional,
    }
}

/// The steps of `d`'s path, each as the list before it says it goes on (#136). A step the service
/// does not name (its connector is missing) is called by its field, and may be left empty.
fn steps(
    d: &DropdownBlock,
    connection_id: &str,
    options_id: &str,
    registry: &dyn cargoframe_layout::Registry,
) -> Vec<StepView> {
    let mut before = options_id.split(':').next().unwrap_or_default();
    d.deeper
        .iter()
        .map(|s| {
            let named = registry
                .inside(connection_id, before)
                .filter(|p| p.list == s.list);
            before = &s.list;
            // whether it may be left empty is the list's own, as for a dropdown of its own
            let list = registry.list_info(connection_id, &s.list);
            match named {
                Some(p) => StepView {
                    label: p.label,
                    none: list.none,
                    free: list.free,
                },
                None => StepView {
                    label: s.field.clone(),
                    none: Some(t("None").to_string()),
                    free: true,
                },
            }
        })
        .collect()
}

/// The blocks that give what list `options_id` of `connection_id` comes after: for each field the
/// service names, the block a sharing button to that connection sends in it. None when the
/// layout says the list's value itself (`components:PROJ`) or no block gives the first field.
fn after(
    layout: &Layout,
    connection_id: &str,
    options_id: &str,
    registry: &dyn cargoframe_layout::Registry,
) -> Vec<String> {
    if options_id.contains(':') {
        return Vec::new();
    }
    let giving = |field: &str| {
        layout.blocks.iter().find_map(|b| match &b.kind {
            BlockKind::SharingButton(s) if s.connection_id.as_deref() == Some(connection_id) => {
                s.mappings.iter().find_map(|m| match &m.source {
                    cargoframe_layout::ValueSource::Block(id) if m.field == field => {
                        Some(id.clone())
                    }
                    _ => None,
                })
            }
            _ => None,
        })
    };
    let mut out = Vec::new();
    for field in registry.list_after(connection_id, options_id) {
        match giving(&field) {
            Some(id) => out.push(id),
            // the list is asked for with the first field's choice: without it, nothing waits
            None if out.is_empty() => return Vec::new(),
            None => {}
        }
    }
    out
}

/// The blocks that give the fields list `options_id` of `connection_id` is narrowed by: those a
/// sharing button of that connection sends in them.
fn filters(
    layout: &Layout,
    connection_id: &str,
    options_id: &str,
    registry: &dyn cargoframe_layout::Registry,
) -> Vec<ListFilter> {
    let list = options_id.split(':').next().unwrap_or_default();
    registry
        .list_filters(connection_id, list)
        .into_iter()
        .filter_map(|field| {
            layout.blocks.iter().find_map(|b| match &b.kind {
                BlockKind::SharingButton(s)
                    if s.connection_id.as_deref() == Some(connection_id) =>
                {
                    s.mappings.iter().find_map(|m| match &m.source {
                        cargoframe_layout::ValueSource::Block(id) if m.field == field => {
                            Some(ListFilter {
                                field: field.clone(),
                                block: id.clone(),
                            })
                        }
                        _ => None,
                    })
                }
                _ => None,
            })
        })
        .collect()
}

/// Layout check results in the shape the web view draws.
pub fn issue_views(issues: &[cargoframe_layout::Issue]) -> Vec<IssueView> {
    issues
        .iter()
        .map(|i| IssueView {
            block_id: i.block_id.clone(),
            severity: severity_name(i.severity),
            code: code_name(i.code),
            message: i.message.clone(),
        })
        .collect()
}

pub fn build(inputs: &Inputs<'_>) -> SessionView {
    let mut view = SessionView {
        session_id: inputs.session_id,
        trigger_id: inputs.trigger_id.to_string(),
        trigger_name: inputs.trigger_name.to_string(),
        layout: None,
        layout_problem: None,
        subject: inputs.subject,
        notes: inputs.notes.clone(),
        app: inputs.app.clone(),
        project: inputs.project.clone(),
        image: inputs.image.clone(),
        video: None,
        variables: inputs.variables.clone(),
        texts: BTreeMap::new(),
        tags: BTreeMap::new(),
        files: BTreeMap::new(),
        dropdowns: BTreeMap::new(),
        issues: Vec::new(),
        sharing: BTreeMap::new(),
        captured_at_ms: 0,
        log_times: Vec::new(),
    };

    // each other destination of a button is a button of its own here (#134)
    let layout = match &inputs.layout {
        Ok(l) => &l.with_destinations(),
        Err(p) => {
            view.layout_problem = Some(problem_text(p));
            return view;
        }
    };
    view.layout = Some(layout.clone());

    let lookup = |name: &str| inputs.variables.get(name).cloned();
    let issues = validate(layout, inputs.registry);
    view.issues = issue_views(&issues);

    for block in &layout.blocks {
        match &block.kind {
            BlockKind::Text(t) => {
                // a value not found is empty: a typo in a name is the layout's issue, below
                let value = template::fill(&t.default_text, lookup);
                view.texts.insert(block.id.clone(), TextState { value });
            }
            BlockKind::Files(f) => {
                let scan = (inputs.scan)(f);
                view.files.insert(
                    block.id.clone(),
                    FilesState {
                        entries: scan.entries,
                        truncated: scan.truncated,
                        problem: scan.problem,
                        places: scan.places,
                    },
                );
            }
            BlockKind::Dropdown(_) => {
                if let Some(s) = dropdown_state(block, layout, inputs) {
                    view.dropdowns.insert(block.id.clone(), s);
                }
            }
            BlockKind::SharingButton(button) => {
                let kind = button
                    .connection_id
                    .as_deref()
                    .and_then(|id| inputs.registry.connection(id))
                    .filter(|_| {
                        sharing_mode(layout, &block.id, inputs.registry) == SharingMode::Send
                    })
                    .map(|c| c.kind.key());
                let reach = reach(layout, &block.id, inputs.registry);
                let needs = match (kind, button.connection_id.as_deref()) {
                    (Some(_), Some(id)) => inputs.registry.needs(id),
                    _ => Vec::new(),
                };
                let sv = match sharing_mode(layout, &block.id, inputs.registry) {
                    SharingMode::SaveLocally => {
                        let folder = inputs.local_folder.map(str::trim).filter(|f| !f.is_empty());
                        // a button past the five a window may have is no more usable for a zip
                        let over = matches!(
                            sharing_state(layout, &block.id, inputs.registry),
                            SharingState::Disabled(ref c) if c.contains(&Code::TooManySharingButtons)
                        );
                        match folder.filter(|_| !over) {
                            Some(folder) => SharingView {
                                enabled: true,
                                reasons: Vec::new(),
                                mode: "save_locally",
                                note: Some(tf(
                                    "No active connection: a zip is saved in {folder}",
                                    &[("folder", &folder)],
                                )),
                                kind,
                                reach,
                                needs,
                            },
                            None => SharingView {
                                enabled: false,
                                reasons: vec![if over {
                                    t(cargoframe_layout::TOO_MANY_BUTTONS).to_string()
                                } else {
                                    t(NEEDS_SAVE_FOLDER).to_string()
                                }],
                                mode: "save_locally",
                                note: None,
                                kind,
                                reach,
                                needs,
                            },
                        }
                    }
                    SharingMode::Send => match sharing_state(layout, &block.id, inputs.registry) {
                        SharingState::Ready => SharingView {
                            enabled: true,
                            reasons: Vec::new(),
                            mode: "send",
                            note: None,
                            kind,
                            reach,
                            needs,
                        },
                        SharingState::Disabled(codes) => SharingView {
                            enabled: false,
                            reasons: issues
                                .iter()
                                .filter(|i| {
                                    i.block_id.as_deref() == Some(block.id.as_str())
                                        && codes.contains(&i.code)
                                })
                                .map(|i| i.message.clone())
                                .collect(),
                            mode: "send",
                            note: None,
                            kind,
                            reach,
                            needs,
                        },
                    },
                };
                view.sharing.insert(block.id.clone(), sv);
            }
            BlockKind::Tags(t) => {
                let mut state = starting_tags(t, inputs.variables);
                if let Some(l) = &t.suggest {
                    let name = l.options_id.split(':').next().unwrap_or_default();
                    state.search = inputs.registry.list_searches(&l.connection_id, name);
                    state.after = after(layout, &l.connection_id, &l.options_id, inputs.registry);
                }
                view.tags.insert(block.id.clone(), state);
            }
            BlockKind::Screenshot(_)
            | BlockKind::Video(_)
            | BlockKind::LogView(_)
            | BlockKind::Tabs(_) => {}
        }
    }
    view
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::FileEntry;
    use cargoframe_handoff::ChatId;
    use cargoframe_layout::*;

    struct NoConnections;
    impl Registry for NoConnections {
        fn connection(&self, _: &str) -> Option<ConnectionInfo> {
            None
        }
        fn rule_exists(&self, _: &str) -> bool {
            false
        }
        fn is_known_variable(&self, name: &str) -> bool {
            crate::vars::NAMES.contains(&name)
        }
    }

    fn rect(y: u32) -> Rect {
        Rect {
            x: 0,
            y,
            w: 12,
            h: 1,
        }
    }

    fn layout() -> Layout {
        Layout {
            accepts_input: false,
            columns: cargoframe_layout::GRID_COLUMNS,
            id: "l".into(),
            name: "L".into(),
            blocks: vec![
                Block {
                    id: "shot".into(),
                    rect: rect(0),
                    shown_when: None,
                    kind: BlockKind::Screenshot(Default::default()),
                },
                Block {
                    id: "note".into(),
                    rect: rect(1),
                    shown_when: None,
                    kind: BlockKind::Text(TextBlock {
                        title: "Note".into(),
                        placement: TitlePlacement::Above,
                        role: TextRole::Plain,
                        default_text: "{{app.exe}} in {{project.name}} {{rule.missing}}".into(),
                        formatting: true,
                        one_line: false,
                    }),
                },
                Block {
                    id: "files".into(),
                    rect: rect(2),
                    shown_when: None,
                    kind: BlockKind::Files(FilesBlock {
                        title: "Logs".into(),
                        include: vec!["*.log".into()],
                        preselect: vec![],
                        look_in: Default::default(),
                    }),
                },
                Block {
                    id: "chat".into(),
                    rect: rect(3),
                    shown_when: None,
                    kind: BlockKind::Dropdown(DropdownBlock::new(
                        "Chat",
                        DropdownSource::ClaudeChats,
                    )),
                },
                Block {
                    id: "jira".into(),
                    rect: rect(4),
                    shown_when: None,
                    kind: BlockKind::Dropdown(DropdownBlock::new(
                        "Project",
                        DropdownSource::WebApi {
                            connection_id: "jira".into(),
                            options_id: "projects".into(),
                        },
                    )),
                },
                Block {
                    id: "send".into(),
                    rect: rect(5),
                    shown_when: None,
                    kind: BlockKind::SharingButton(SharingButton {
                        label: "Share".into(),
                        connection_id: None,
                        prompt_block_id: None,
                        mappings: vec![],
                        on_success: OnSuccess::CloseWindow,
                        send: Default::default(),
                        required: Vec::new(),
                        react: false,
                        ..Default::default()
                    }),
                },
            ],
        }
    }

    fn inputs<'a>(
        layout: Result<&'a Layout, LayoutProblem>,
        vars: &'a BTreeMap<String, String>,
        chats: &'a ChatList,
        reg: &'a dyn Registry,
        scan: &'a dyn Fn(&FilesBlock) -> Scan,
    ) -> Inputs<'a> {
        Inputs {
            session_id: 3,
            trigger_id: "bug",
            trigger_name: "Bug report",
            layout,
            subject: "window",
            notes: vec![],
            app: None,
            project: None,
            image: ImageView {
                width: 800,
                height: 600,
            },
            variables: vars,
            chats,
            registry: reg,
            local_folder: None,
            scan,
        }
    }

    #[test]
    fn every_block_kind_gets_its_state() {
        let l = layout();
        let mut vars = BTreeMap::new();
        vars.insert("app.exe".to_string(), "Foo.exe".to_string());
        vars.insert("project.name".to_string(), "Foo".to_string());
        let mut chats = ChatList::new();
        chats.add(
            ChatId::parse("01a168ea-ad83-718c-a341-75a44c6984ec").unwrap(),
            "Release",
            true,
            1,
        );
        chats.add(
            ChatId::parse("11a168ea-ad83-718c-a341-75a44c6984ec").unwrap(),
            "Bugs",
            false,
            2,
        );
        let scan = |_: &FilesBlock| Scan {
            entries: vec![FileEntry {
                path: "a.log".into(),
                size: 3,
                selected: true,
            }],
            ..Scan::default()
        };
        let v = build(&inputs(Ok(&l), &vars, &chats, &NoConnections, &scan));

        // text: variables substituted, a value not found left out (#81)
        assert_eq!(v.texts["note"].value, "Foo.exe in Foo ");
        // files
        assert_eq!(v.files["files"].entries.len(), 1);
        // Claude chats: pinned, recent, then New chat
        let labels: Vec<&str> = v.dropdowns["chat"]
            .options
            .iter()
            .map(|o| o.label.as_str())
            .collect();
        assert_eq!(labels, ["Release", "Bugs", "New chat"]);
        assert_eq!(
            v.dropdowns["chat"].options[0].group.as_deref(),
            Some("Pinned")
        );
        assert_eq!(
            v.dropdowns["chat"].selected.as_deref(),
            Some("01a168ea-ad83-718c-a341-75a44c6984ec")
        );
        // web dropdown without a connection
        assert_eq!(v.dropdowns["jira"].status, DropdownStatus::NeedsConnection);
        assert!(v.dropdowns["jira"]
            .message
            .as_deref()
            .unwrap()
            .contains("jira"));
        // a sharing button without a connection saves locally, and needs the folder for that
        assert_eq!(v.sharing["send"].mode, "save_locally");
        assert!(!v.sharing["send"].enabled);
        assert_eq!(v.sharing["send"].reasons, [NEEDS_SAVE_FOLDER]);
        // issues come most severe first with stable names
        assert!(v
            .issues
            .iter()
            .any(|i| i.code == "unresolved_variable" && i.severity == "debug"));
        assert!(v
            .issues
            .iter()
            .any(|i| i.code == "no_connection" && i.severity == "warning"));
        assert!(v
            .issues
            .iter()
            .any(|i| i.code == "missing_connection" && i.severity == "error"));
        let sev: Vec<&str> = v.issues.iter().map(|i| i.severity).collect();
        let mut sorted = sev.clone();
        sorted.sort_by_key(|s| match *s {
            "error" => 0,
            "warning" => 1,
            _ => 2,
        });
        assert_eq!(sev, sorted);
    }

    #[test]
    fn a_missing_layout_gives_a_hint_instead_of_blocks() {
        let vars = BTreeMap::new();
        let chats = ChatList::new();
        let scan = |_: &FilesBlock| Scan::default();
        for (problem, text) in [
            (LayoutProblem::NotSet, "no layout yet"),
            (LayoutProblem::Missing("x".into()), "no longer exists"),
            (LayoutProblem::Unreadable("bad json".into()), "bad json"),
        ] {
            let v = build(&inputs(Err(problem), &vars, &chats, &NoConnections, &scan));
            assert!(v.layout.is_none());
            assert!(v.layout_problem.unwrap().contains(text));
            assert!(v.texts.is_empty() && v.sharing.is_empty());
        }
    }

    #[test]
    fn the_view_is_plain_json() {
        let l = layout();
        let vars = BTreeMap::new();
        let chats = ChatList::new();
        let scan = |_: &FilesBlock| Scan::default();
        let v = build(&inputs(Ok(&l), &vars, &chats, &NoConnections, &scan));
        let json = serde_json::to_value(&v).unwrap();
        assert_eq!(json["trigger_name"], "Bug report");
        assert_eq!(json["layout"]["blocks"][0]["type"], "screenshot");
        assert_eq!(json["dropdowns"]["jira"]["status"], "needs_connection");
        assert_eq!(json["image"]["width"], 800);
    }

    struct Signed(ConnectionState);
    impl Registry for Signed {
        fn connection(&self, id: &str) -> Option<ConnectionInfo> {
            (id == "jira").then_some(ConnectionInfo::new(ConnectionKind::Jira, self.0))
        }
        fn rule_exists(&self, _: &str) -> bool {
            false
        }
        fn is_known_variable(&self, name: &str) -> bool {
            crate::vars::NAMES.contains(&name)
        }
    }

    /// Jira's lists that come after the project (#82).
    struct JiraAfter;
    impl Registry for JiraAfter {
        fn connection(&self, id: &str) -> Option<ConnectionInfo> {
            Signed(ConnectionState::Connected).connection(id)
        }
        fn rule_exists(&self, _: &str) -> bool {
            false
        }
        fn is_known_variable(&self, _: &str) -> bool {
            true
        }
        fn list_after(&self, _: &str, list: &str) -> Vec<String> {
            match list {
                "issue_types" => vec!["project".into()],
                "components" => vec!["project".into(), "issuetype".into()],
                _ => Vec::new(),
            }
        }
        fn list_info(&self, _: &str, list: &str) -> cargoframe_layout::ListInfo {
            cargoframe_layout::ListInfo {
                none: (list == "parents").then(|| "No parent".into()),
                free: list == "parents",
                scopes: Vec::new(),
            }
        }
    }

    #[test]
    fn a_dropdown_may_be_left_empty_as_its_list_or_the_layout_says() {
        let mut layout = one_button(Some("jira"));
        let mut optional = DropdownBlock::new(
            "Thread",
            DropdownSource::WebApi {
                connection_id: "jira".into(),
                options_id: "priorities".into(),
            },
        );
        optional.optional = true;
        let parent = DropdownBlock::new(
            "Parent",
            DropdownSource::WebApi {
                connection_id: "jira".into(),
                options_id: "parents".into(),
            },
        );
        let plain = DropdownBlock {
            optional: false,
            ..optional.clone()
        };
        for (id, d) in [("opt", optional), ("parent", parent), ("plain", plain)] {
            layout.blocks.push(Block {
                id: id.into(),
                rect: rect(1),
                shown_when: None,
                kind: BlockKind::Dropdown(d),
            });
        }
        let vars = BTreeMap::new();
        let chats = ChatList::new();
        let scan = |_: &FilesBlock| Scan::default();
        let v = build(&inputs(Ok(&layout), &vars, &chats, &JiraAfter, &scan));
        // the list's own entry for nothing (#140), the layout's "None", or none at all
        assert_eq!(v.dropdowns["parent"].none.as_deref(), Some("No parent"));
        assert!(v.dropdowns["parent"].free);
        assert_eq!(v.dropdowns["opt"].none.as_deref(), Some("None"));
        assert!(v.dropdowns["opt"].free);
        assert_eq!(v.dropdowns["plain"].none, None);
        assert!(!v.dropdowns["plain"].free);
    }

    #[test]
    fn a_list_waits_for_the_blocks_that_give_what_it_comes_after() {
        let list = |id: &str, options_id: &str| Block {
            id: id.into(),
            rect: rect(0),
            shown_when: None,
            kind: BlockKind::Dropdown(DropdownBlock::new(
                id,
                DropdownSource::WebApi {
                    connection_id: "jira".into(),
                    options_id: options_id.into(),
                },
            )),
        };
        let mut layout = one_button(Some("jira"));
        let BlockKind::SharingButton(b) = &mut layout.blocks[0].kind else {
            unreachable!()
        };
        for (field, block) in [
            ("project", "proj"),
            ("issuetype", "type"),
            ("components", "parts"),
        ] {
            b.mappings.push(InfoMapping {
                field: field.into(),
                source: ValueSource::Block(block.into()),
                update: None,
            });
        }
        layout.blocks.extend([
            list("proj", "projects"),
            list("type", "issue_types"),
            list("parts", "components"),
            // a project written in the layout: nothing to wait for
            list("fixed", "components:OOP"),
        ]);
        let vars = BTreeMap::new();
        let chats = ChatList::new();
        let scan = |_: &FilesBlock| Scan::default();
        let v = build(&inputs(Ok(&layout), &vars, &chats, &JiraAfter, &scan));
        assert!(v.dropdowns["proj"].after.is_empty());
        assert_eq!(v.dropdowns["type"].after, ["proj"]);
        assert_eq!(v.dropdowns["parts"].after, ["proj", "type"]);
        assert!(v.dropdowns["fixed"].after.is_empty());
    }

    fn one_button(connection: Option<&str>) -> Layout {
        Layout {
            accepts_input: false,
            columns: cargoframe_layout::GRID_COLUMNS,
            id: "l".into(),
            name: "L".into(),
            blocks: vec![Block {
                id: "send".into(),
                rect: rect(0),
                shown_when: None,
                kind: BlockKind::SharingButton(SharingButton {
                    label: "Create ticket".into(),
                    connection_id: connection.map(String::from),
                    prompt_block_id: None,
                    mappings: vec![],
                    on_success: OnSuccess::KeepOpen,
                    send: Default::default(),
                    required: Vec::new(),
                    react: false,
                    ..Default::default()
                }),
            }],
        }
    }

    #[test]
    fn with_no_active_connection_the_button_saves_locally_once_a_folder_is_set() {
        let vars = BTreeMap::new();
        let chats = ChatList::new();
        let scan = |_: &FilesBlock| Scan::default();
        let no_id = one_button(None);
        let signed_out = one_button(Some("jira"));
        for (layout, reg) in [
            (&no_id, &Signed(ConnectionState::Connected)),
            (&signed_out, &Signed(ConnectionState::Disconnected)),
        ] {
            let mut i = inputs(Ok(layout), &vars, &chats, reg, &scan);
            let v = build(&i);
            assert_eq!(v.sharing["send"].mode, "save_locally");
            assert!(!v.sharing["send"].enabled, "no folder, no saving");
            assert_eq!(v.sharing["send"].reasons, [NEEDS_SAVE_FOLDER]);
            // A blank setting is no folder either.
            i.local_folder = Some("  ");
            assert!(!build(&i).sharing["send"].enabled);
            i.local_folder = Some("/home/me/zips");
            let v = build(&i);
            assert!(v.sharing["send"].enabled && v.sharing["send"].reasons.is_empty());
            assert!(v.sharing["send"]
                .note
                .as_deref()
                .unwrap()
                .contains("/home/me/zips"));
        }
    }

    #[test]
    fn a_signed_in_connection_sends_whatever_the_folder_setting_says() {
        let vars = BTreeMap::new();
        let chats = ChatList::new();
        let scan = |_: &FilesBlock| Scan::default();
        let l = one_button(Some("jira"));
        for state in [ConnectionState::Connected, ConnectionState::Expired] {
            let reg = Signed(state);
            let v = build(&inputs(Ok(&l), &vars, &chats, &reg, &scan));
            assert_eq!(v.sharing["send"].mode, "send");
            assert!(v.sharing["send"].enabled && v.sharing["send"].note.is_none());
        }
    }

    #[test]
    fn a_button_carries_its_destination_kind_and_what_it_sends() {
        let vars = BTreeMap::new();
        let chats = ChatList::new();
        let scan = |_: &FilesBlock| Scan::default();
        let mut l = one_button(Some("jira"));
        l.blocks.push(Block {
            id: "shot".into(),
            rect: Rect::new(6, 0, 6, 1),
            shown_when: None,
            kind: BlockKind::Screenshot(Default::default()),
        });
        let reg = Signed(ConnectionState::Connected);
        let v = build(&inputs(Ok(&l), &vars, &chats, &reg, &scan));
        let s = &v.sharing["send"];
        assert_eq!(s.kind, Some("jira"));
        let reach = s.reach.as_ref().expect("a button always has a reach");
        assert_eq!(
            reach.of("shot"),
            Some(&cargoframe_layout::Verdict::Sent {
                role: cargoframe_layout::Role::Screenshot
            })
        );
        let json = serde_json::to_value(&v).unwrap();
        assert_eq!(json["sharing"]["send"]["kind"], "jira");
        assert_eq!(
            json["sharing"]["send"]["reach"]["blocks"][0]["state"],
            "sent"
        );
        assert_eq!(
            json["sharing"]["send"]["reach"]["blocks"][0]["role"],
            "screenshot"
        );
    }

    #[test]
    fn a_button_that_saves_locally_has_no_destination_kind_but_still_a_reach() {
        let vars = BTreeMap::new();
        let chats = ChatList::new();
        let scan = |_: &FilesBlock| Scan::default();
        let l = one_button(None);
        let reg = Signed(ConnectionState::Connected);
        let v = build(&inputs(Ok(&l), &vars, &chats, &reg, &scan));
        assert_eq!(v.sharing["send"].kind, None);
        assert!(v.sharing["send"].reach.is_some());
    }

    #[test]
    fn code_names_are_snake_case() {
        assert_eq!(code_name(Code::PromptBlockMissing), "prompt_block_missing");
        assert_eq!(code_name(Code::Overlap), "overlap");
    }

    #[test]
    fn a_tags_block_starts_with_the_tags_whose_values_are_found() {
        let block = cargoframe_layout::TagsBlock::new(
            "Labels",
            &[
                "crash",
                "{{rule.gpu}}",
                "gpu-{{rule.missing}}",
                "{{rule.platforms}}",
                "{{rule.empty}}",
            ],
        );
        let vars: BTreeMap<String, String> = [
            ("rule.gpu", "RTX 4070"),
            ("rule.platforms", "win64, linux\nwin64"),
            ("rule.empty", "  "),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
        let s = starting_tags(&block, &vars);
        assert_eq!(s.tags, ["crash", "RTX 4070", "win64", "linux"]);
        assert_eq!(s.over, 0);
    }
}

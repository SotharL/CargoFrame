//! Checks behind the builder's status chips.
//!
//! Severity maps to the palette: `Error` red (#E04F4F), `Warning` orange (#E0934F), `Debug`
//! purple (#B04FE0, unresolved or unknown). The interface always shows an icon and a label
//! next to the colour.
//!
//! Rules from the brief:
//! * a sharing button with no active connection (none chosen, one that was deleted, or one that
//!   is not signed in) is a warning, and the button reads "Save locally" and saves a zip;
//! * a sharing button to an AI destination needs a bound text block with the Prompt role,
//!   otherwise it is a warning and disabled;
//! * a dropdown whose connection is disconnected is an error;
//! * a `{{variable}}` nothing defines is shown as unresolved (debug).

use crate::capabilities::Capabilities;
use crate::model::{
    Block, BlockKind, DropdownBlock, DropdownSource, Layout, SharingButton, TabsBlock, TextRole,
    ValueSource,
};
use crate::reach::{reach, Verdict};
use cargoframe_context::template;
use cargoframe_i18n::{msg, t, tf};
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    /// Unresolved or unknown.
    Debug,
    Warning,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Code {
    DuplicateId,
    EmptySize,
    OutOfBounds,
    Overlap,
    NoConnection,
    MissingConnection,
    ConnectionDisconnected,
    ConnectionExpired,
    PromptBlockMissing,
    PromptBlockNotPrompt,
    MappingBlockMissing,
    MappingRuleMissing,
    UnresolvedVariable,
    SeveralZipNames,
    BadSubfolder,
    /// A dropdown narrowed by a text block that is not in the layout.
    NarrowByMissing,
    /// Two dropdowns choose where to post on the same connection.
    TwoPaths,
    /// A channel dropdown and a separate thread dropdown, where one dropdown can hold both.
    SeparateThreads,
    /// A block the destination has no place for, so this button leaves it out.
    CannotSend,
    /// More than [`MAX_SHARING_BUTTONS`] sharing buttons: the window has room for five boxes.
    TooManySharingButtons,
    /// A grid with fewer than [`crate::MIN_COLUMNS`] or more than [`crate::MAX_COLUMNS`] columns.
    BadColumns,
    /// A Tags block that starts with more than [`crate::MAX_TAGS`] tags.
    TooManyTags,
    /// A log viewer in a layout with no Files block.
    NoFilesToView,
    /// A Tabs block with too few or too many tabs, too small, or a block in its tabs that is
    /// not there, not inside it, in two tabs, or itself a Tabs block.
    BadTabs,
    /// A text, dropdown or tags block that no sharing button sends: what is typed or picked in
    /// it goes nowhere (0.7.3: an Assignee dropdown nobody mapped).
    NotSent,
    /// A field the service refuses to share without, and that nothing on the button sends
    /// (a Slack button with no channel).
    ServiceNeedsField,
    /// A block shown only for some choices of a dropdown that is not one, or that cannot be
    /// hidden (a screenshot, a recording, tabs, a sharing button), or with no choice to show it.
    ShownWhen,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Issue {
    pub block_id: Option<String>,
    pub severity: Severity,
    pub code: Code,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectionKind {
    Jira,
    Google,
    Reddit,
    Claude,
    Slack,
    Discord,
    Teams,
    CustomApi,
    X,
    Bluesky,
    Instagram,
    Github,
    Notion,
    /// A downloaded connector: what it can take comes with the connection.
    Pack,
}

impl ConnectionKind {
    /// The name the interface uses for the kind (the same as the connection's `kind`).
    pub fn key(self) -> &'static str {
        match self {
            ConnectionKind::Jira => "jira",
            ConnectionKind::Google => "google",
            ConnectionKind::Reddit => "reddit",
            ConnectionKind::Claude => "claude",
            ConnectionKind::Slack => "slack",
            ConnectionKind::Discord => "discord",
            ConnectionKind::Teams => "teams",
            ConnectionKind::CustomApi => "custom",
            ConnectionKind::X => "x",
            ConnectionKind::Bluesky => "bluesky",
            ConnectionKind::Instagram => "instagram",
            ConnectionKind::Github => "github",
            ConnectionKind::Notion => "notion",
            ConnectionKind::Pack => "pack",
        }
    }

    /// Destinations that need a prompt.
    pub fn is_ai_destination(self) -> bool {
        matches!(self, ConnectionKind::Claude)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectionState {
    Connected,
    Disconnected,
    /// Sign-in expired; reconnecting fixes it.
    Expired,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConnectionInfo {
    pub kind: ConnectionKind,
    pub state: ConnectionState,
    /// What this connection can take. The kind's table, unless the connection's own setup (a
    /// Custom API) or the system (Claude on Linux) narrows it.
    pub capabilities: Capabilities,
}

impl ConnectionInfo {
    /// A connection with the table of its kind, as on Windows.
    pub fn new(kind: ConnectionKind, state: ConnectionState) -> Self {
        Self {
            kind,
            state,
            capabilities: Capabilities::for_kind(kind, true),
        }
    }
}

/// A field the service of a connection refuses to share without (Slack's channel, Reddit's
/// subreddit, Jira's project to create an issue).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FieldNeed {
    pub field: String,
    /// What the service calls it, in the language in use.
    pub label: String,
    /// Not needed when this other field has a value (a thread link says its channel).
    pub unless: Option<String>,
}

/// What the builder knows about the rest of the configuration.
/// A step a list goes on to (Discord: the threads of a channel; Jira: the issue types of a
/// project, then the parents of an issue type).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathStep {
    pub list: String,
    pub field: String,
    /// What the step is called ("Thread or post", "Issue type").
    pub label: String,
}

/// What a list says of how it is chosen from, in the language in use: the same for a dropdown of
/// its own and a step of a path.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ListInfo {
    /// The entry that chooses nothing ("New message or post", "No parent"); `None`: one must be.
    pub none: Option<String>,
    /// Something not listed may be typed or pasted (a thread's link, an issue key).
    pub free: bool,
    /// The narrower lists a layout can ask for: (`id`, what it is called).
    pub scopes: Vec<(String, String)>,
}

pub trait Registry {
    fn connection(&self, id: &str) -> Option<ConnectionInfo>;
    fn rule_exists(&self, id: &str) -> bool;
    /// Is `name` something a `{{name}}` can resolve to (a data rule value or a built-in such
    /// as the capture or project-folder values)?
    fn is_known_variable(&self, name: &str) -> bool;
    /// Does the service of connection `connection_id` need a value for `field`? Used to keep the
    /// block that fills it from being cleared in the window. The default knows no such field.
    fn field_required(&self, _connection_id: &str, _field: &str) -> bool {
        false
    }
    /// Does the service search list `list` (its id, before any `:`) for what is typed, rather
    /// than send it whole? The default: none does.
    fn list_searches(&self, _connection_id: &str, _list: &str) -> bool {
        false
    }
    /// The fields of the service of `connection_id` to choose before its list `list` (its id,
    /// before any `:`), in order: Jira's issue types come after the project. The default: none.
    fn list_after(&self, _connection_id: &str, _list: &str) -> Vec<String> {
        Vec::new()
    }
    /// The fields whose values narrow the list `list` without making it wait (Jira's tickets to
    /// update: by the labels and components picked). The default: none.
    fn list_filters(&self, _connection_id: &str, _list: &str) -> Vec<String> {
        Vec::new()
    }
    /// What can be chosen inside a choice of list `list` (its id, before any `:`): the next step
    /// of a dropdown's path, in the language in use. The default: nothing.
    fn inside(&self, _connection_id: &str, _list: &str) -> Option<PathStep> {
        None
    }
    /// How list `list` (its id, before any `:`) is chosen from. The default: one must be chosen.
    fn list_info(&self, _connection_id: &str, _list: &str) -> ListInfo {
        ListInfo::default()
    }
    /// The fields the service of `connection_id` refuses to share without. The default: none.
    fn needs(&self, _connection_id: &str) -> Vec<FieldNeed> {
        Vec::new()
    }
    /// Does a field fill set `field` on every share to this connection? Then no block has to.
    fn field_filled(&self, _connection_id: &str, _field: &str) -> bool {
        false
    }
    /// The one field of the service of `connection_id` whose values come from its list `list`
    /// (as a block names it, `teams` or `suggestions:customfield_10050`): Jira's teams fill its
    /// Team field, a field's own values that field. The default: none.
    fn field_of_list(&self, _connection_id: &str, _list: &str) -> Option<String> {
        None
    }
}

/// What a sharing button does when pressed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SharingMode {
    /// Send to the connection the button names.
    Send,
    /// There is no active connection: save a zip in the folder for saved zips instead.
    SaveLocally,
}

/// Whether a sharing button works right now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SharingState {
    Ready,
    /// Disabled, with the reasons shown on the chip.
    Disabled(Vec<Code>),
}

/// Is `block_id` one of the sharing buttons past the [`MAX_SHARING_BUTTONS`] the window shows?
fn beyond_the_limit(layout: &Layout, block_id: &str) -> bool {
    // a button's other destinations are in its box (#134)
    let main = crate::main_button(block_id);
    layout
        .blocks
        .iter()
        .filter(|b| {
            matches!(b.kind, BlockKind::SharingButton(_)) && !b.id.contains(crate::DESTINATION)
        })
        .position(|b| b.id == main)
        .is_some_and(|at| at >= crate::MAX_SHARING_BUTTONS)
}

pub const TOO_MANY_BUTTONS: &str =
    msg!("A window has room for 5 sharing buttons: this one cannot send. Remove a button");

fn issue(block: &Block, severity: Severity, code: Code, message: impl Into<String>) -> Issue {
    Issue {
        block_id: Some(block.id.clone()),
        severity,
        code,
        message: message.into(),
    }
}

/// The service lists a dropdown chooses from: its own, and the ones its path goes on to (named
/// without a value: each is asked with the choices before it).
fn lists_of(d: &DropdownBlock) -> Vec<(&str, bool)> {
    let mut out = Vec::new();
    if let DropdownSource::WebApi { options_id, .. } = &d.source {
        out.push((options_id.as_str(), false));
    }
    out.extend(d.deeper.iter().map(|x| (x.list.as_str(), true)));
    out
}

/// A block shown only for some choices of a dropdown (a Components box per Jira project): the
/// dropdown is one of the layout's, other than the block itself, and some choice shows it. Only
/// what is filled in can be hidden: a text, a dropdown, tags, files, a log viewer.
fn check_shown_when(layout: &Layout, out: &mut Vec<Issue>) {
    for block in &layout.blocks {
        let Some(w) = &block.shown_when else { continue };
        let message = if !block.kind.can_be_hidden() {
            Some(t("Only a text, dropdown, tags, files or log block can be shown for some choices: this one is always shown").to_string())
        } else if w.block == block.id
            || !matches!(
                layout.block(&w.block).map(|b| &b.kind),
                Some(BlockKind::Dropdown(_))
            )
        {
            Some(tf(
                "Shown only for some choices of \u{201c}{block}\u{201d}, which is not a dropdown of this layout: it is never shown",
                &[("block", &w.block)],
            ))
        } else if w.any_of.iter().all(|v| v.trim().is_empty()) {
            Some(t("Shown for no choice: it is never shown. Pick the choices that show it, or show it always").to_string())
        } else {
            None
        };
        if let Some(m) = message {
            out.push(issue(block, Severity::Warning, Code::ShownWhen, m));
        }
    }
}

/// Never shown together: both shown only for choices of the same dropdown, none in common.
pub(crate) fn exclusive(a: &Block, b: &Block) -> bool {
    matches!((&a.shown_when, &b.shown_when), (Some(x), Some(y)) if x.excludes(y))
}

/// Whether two dropdowns choose from the same list: the same list and value, or a step of one's
/// path and the other's list with any value (the path's issue types and `issue_types:OOP`, #141).
fn same_list(a: &[(&str, bool)], b: &[(&str, bool)]) -> bool {
    let name = |l: &str| l.split(':').next().unwrap_or_default().to_string();
    a.iter().any(|&(x, x_step)| {
        b.iter()
            .any(|&(y, y_step)| x == y || ((x_step || y_step) && name(x) == name(y)))
    })
}

/// One dropdown holds the path to post in. A second one for the same connection that chooses from
/// a list the first one already covers is refused: the one that is not a path says so, else the
/// later of the two; and the old way of a channel dropdown with a thread dropdown beside it is
/// pointed out.
fn check_paths(
    layout: &Layout,
    block: &Block,
    d: &DropdownBlock,
    connection_id: &str,
    reg: &dyn Registry,
    out: &mut Vec<Issue>,
) {
    let mine = lists_of(d);
    let earlier = |b: &Block| {
        layout.blocks.iter().position(|x| x.id == b.id)
            < layout.blocks.iter().position(|x| x.id == block.id)
    };
    for other in layout.blocks.iter().filter(|b| b.id != block.id) {
        let BlockKind::Dropdown(o) = &other.kind else {
            continue;
        };
        // one per project, never shown together: each holds its own path or list
        if exclusive(block, other) {
            continue;
        }
        // the path stays and the other goes (#141: a separate Issue type beside the project's path)
        let i_go = match (d.deeper.is_empty(), o.deeper.is_empty()) {
            (true, false) => true,
            (false, true) => false,
            _ => earlier(other),
        };
        if !i_go {
            continue;
        }
        let DropdownSource::WebApi {
            connection_id: theirs,
            ..
        } = &o.source
        else {
            continue;
        };
        if theirs != connection_id || !same_list(&lists_of(o), &mine) {
            continue;
        }
        out.push(issue(
            block,
            Severity::Error,
            Code::TwoPaths,
            tf("\u{201c}{value}\u{201d} already chooses from the same list of this connection. One dropdown holds the whole path to post in: remove this one", &[("value", &if o.title.trim().is_empty() { &other.id } else { &o.title })]),
        ));
        return;
    }
    let is_discord = reg
        .connection(connection_id)
        .is_some_and(|c| c.kind == ConnectionKind::Discord);
    if is_discord && d.deeper.is_empty() {
        let is = |b: &Block, list: &str| {
            matches!(&b.kind, BlockKind::Dropdown(x) if matches!(&x.source,
                DropdownSource::WebApi { connection_id: c, options_id } if c == connection_id && options_id == list))
        };
        if is(block, "threads") && layout.blocks.iter().any(|b| is(b, "channels")) {
            out.push(issue(
                block,
                Severity::Warning,
                Code::SeparateThreads,
                cargoframe_i18n::t("A channel dropdown and a thread dropdown for the same Discord connection: use one \u{201c}Where to post\u{201d} dropdown that goes on to the threads by itself"),
            ));
        }
    }
}

pub fn validate(layout: &Layout, reg: &dyn Registry) -> Vec<Issue> {
    let mut out = Vec::new();
    check_geometry(layout, &mut out);
    check_sent(layout, reg, &mut out);
    check_shown_when(layout, &mut out);
    let mut zip_names = 0;
    for block in &layout.blocks {
        match &block.kind {
            BlockKind::Text(t) => {
                check_variables(block, &t.title, reg, &mut out);
                check_variables(block, &t.default_text, reg, &mut out);
                if t.role == TextRole::ZipName {
                    zip_names += 1;
                    if zip_names > 1 {
                        out.push(issue(
                            block,
                            Severity::Warning,
                            Code::SeveralZipNames,
                            cargoframe_i18n::t("Only the first block with the Zip name role names the zip: this one is ignored"),
                        ));
                    }
                }
            }
            BlockKind::SharingButton(s) => {
                check_variables(block, &s.label, reg, &mut out);
                if beyond_the_limit(layout, &block.id) {
                    out.push(issue(
                        block,
                        Severity::Error,
                        Code::TooManySharingButtons,
                        t(TOO_MANY_BUTTONS),
                    ));
                }
                out.extend(sharing_issues(layout, block, s, reg));
            }
            BlockKind::Dropdown(d) => {
                check_variables(block, &d.title, reg, &mut out);
                if let Some(by) = d.narrow_by.as_deref().filter(|b| !b.is_empty()) {
                    let is_text =
                        matches!(layout.block(by).map(|b| &b.kind), Some(BlockKind::Text(_)));
                    if !is_text {
                        out.push(issue(
                            block,
                            Severity::Warning,
                            Code::NarrowByMissing,
                            tf("This list is narrowed by the text block \"{by}\", which is not in this layout: it shows everything", &[("by", &by)]),
                        ));
                    }
                }
                if let DropdownSource::WebApi { connection_id, .. } = &d.source {
                    check_paths(layout, block, d, connection_id, reg, &mut out);
                    match reg.connection(connection_id) {
                        None => out.push(issue(
                            block,
                            Severity::Error,
                            Code::MissingConnection,
                            tf(
                                "Connection \"{connection_id}\" no longer exists",
                                &[("connection_id", &connection_id)],
                            ),
                        )),
                        Some(c) if c.state != ConnectionState::Connected => out.push(issue(
                            block,
                            Severity::Error,
                            Code::ConnectionDisconnected,
                            t("Connection is not signed in, so the options cannot load"),
                        )),
                        Some(_) => {}
                    }
                }
            }
            BlockKind::Files(f) => {
                check_variables(block, &f.title, reg, &mut out);
                if f.look_in.clean_subfolders().is_err() {
                    out.push(issue(
                        block,
                        Severity::Warning,
                        Code::BadSubfolder,
                        t("Each subfolder must be a plain folder name inside each folder, like logs: no drive, no leading slash, no .."),
                    ));
                }
            }
            BlockKind::Tags(t) => {
                check_variables(block, &t.title, reg, &mut out);
                for tag in &t.tags {
                    check_variables(block, tag, reg, &mut out);
                }
                if t.tags.len() > crate::MAX_TAGS {
                    out.push(issue(
                        block,
                        Severity::Warning,
                        Code::TooManyTags,
                        tf("A Tags block holds {MAX_TAGS} tags at most: the ones after are left out", &[("MAX_TAGS", &crate::MAX_TAGS)]),
                    ));
                }
            }
            BlockKind::LogView(l) => {
                check_variables(block, &l.title, reg, &mut out);
                if !layout
                    .blocks
                    .iter()
                    .any(|b| matches!(b.kind, BlockKind::Files(_)))
                {
                    out.push(issue(
                        block,
                        Severity::Warning,
                        Code::NoFilesToView,
                        cargoframe_i18n::t(
                            "A log viewer shows the files of a Files block: add one to this layout",
                        ),
                    ));
                }
            }
            BlockKind::Tabs(t) => check_tabs(layout, block, t, &mut out),
            BlockKind::Screenshot(_) => {}
            BlockKind::Video(_) => {}
        }
    }
    out.sort_by_key(|i| std::cmp::Reverse(i.severity));
    out
}

/// The most severe issue, if any.
pub fn worst(issues: &[Issue]) -> Option<Severity> {
    issues.iter().map(|i| i.severity).max()
}

/// Does the sharing button `block_id` send, or save locally? A connection is active when it
/// exists and is signed in; an expired sign-in still counts, because a failed send keeps a zip
/// and offers to reconnect.
pub fn sharing_mode(layout: &Layout, block_id: &str, reg: &dyn Registry) -> SharingMode {
    let Some(BlockKind::SharingButton(button)) = layout.block(block_id).map(|b| &b.kind) else {
        return SharingMode::Send;
    };
    match button
        .connection_id
        .as_deref()
        .and_then(|id| reg.connection(id))
    {
        Some(c) if c.state != ConnectionState::Disconnected => SharingMode::Send,
        _ => SharingMode::SaveLocally,
    }
}

/// Can the sharing button `block_id` do its job right now? Saving locally needs the folder for
/// saved zips, which the layout cannot know: the caller checks it.
pub fn sharing_state(layout: &Layout, block_id: &str, reg: &dyn Registry) -> SharingState {
    let Some(block) = layout.block(block_id) else {
        return SharingState::Disabled(vec![Code::MissingConnection]);
    };
    let BlockKind::SharingButton(button) = &block.kind else {
        return SharingState::Disabled(vec![Code::MissingConnection]);
    };
    if beyond_the_limit(layout, block_id) {
        return SharingState::Disabled(vec![Code::TooManySharingButtons]);
    }
    if sharing_mode(layout, block_id, reg) == SharingMode::SaveLocally {
        return SharingState::Ready;
    }
    let blocking: Vec<Code> = sharing_issues(layout, block, button, reg)
        .into_iter()
        .filter(|i| is_blocking(i.code))
        .map(|i| i.code)
        .collect();
    if blocking.is_empty() {
        SharingState::Ready
    } else {
        SharingState::Disabled(blocking)
    }
}

/// An expired sign-in only warns: the button stays usable and a failed send falls back to the
/// safe settings.
fn is_blocking(code: Code) -> bool {
    !matches!(
        code,
        Code::ConnectionExpired
            | Code::MappingRuleMissing
            | Code::UnresolvedVariable
            | Code::CannotSend
            | Code::NotSent
    )
}

fn sharing_issues(
    layout: &Layout,
    block: &Block,
    button: &SharingButton,
    reg: &dyn Registry,
) -> Vec<Issue> {
    let mut out = Vec::new();

    let Some(connection_id) = button.connection_id.as_deref() else {
        out.push(issue(
            block,
            Severity::Warning,
            Code::NoConnection,
            t("No connection chosen: this button reads \u{201c}Save locally\u{201d} and saves a zip"),
        ));
        return out;
    };

    let Some(connection) = reg.connection(connection_id) else {
        out.push(issue(
            block,
            Severity::Warning,
            Code::MissingConnection,
            tf("Connection \"{connection_id}\" no longer exists: this button reads \u{201c}Save locally\u{201d}", &[("connection_id", &connection_id)]),
        ));
        return out;
    };

    match connection.state {
        ConnectionState::Connected => {}
        ConnectionState::Disconnected => {
            out.push(issue(
                block,
                Severity::Warning,
                Code::ConnectionDisconnected,
                t("This connection is not signed in: this button reads \u{201c}Save locally\u{201d}"),
            ));
            return out;
        }
        ConnectionState::Expired => out.push(issue(
            block,
            Severity::Warning,
            Code::ConnectionExpired,
            t("Sign-in expired: reconnect, or a share will be saved locally instead"),
        )),
    }

    if connection.kind.is_ai_destination() {
        match button
            .prompt_block_id
            .as_deref()
            .and_then(|id| layout.block(id))
        {
            None => out.push(issue(
                block,
                Severity::Warning,
                Code::PromptBlockMissing,
                t(
                    "Sharing to an AI tool needs a prompt: add a text block with the Prompt role \
                 and bind it to this button",
                ),
            )),
            Some(prompt) => match &prompt.kind {
                BlockKind::Text(t) if t.role == TextRole::Prompt => {}
                _ => out.push(issue(
                    block,
                    Severity::Warning,
                    Code::PromptBlockNotPrompt,
                    t("The bound block is not a text block with the Prompt role"),
                )),
            },
        }
    }

    for mapping in &button.mappings {
        match &mapping.source {
            ValueSource::Block(id) if layout.block(id).is_none() => out.push(issue(
                block,
                Severity::Error,
                Code::MappingBlockMissing,
                tf(
                    "Field \"{field}\" reads from a block that was removed",
                    &[("field", &mapping.field)],
                ),
            )),
            ValueSource::Rule(id) if !reg.rule_exists(id) => out.push(issue(
                block,
                Severity::Warning,
                Code::MappingRuleMissing,
                tf(
                    "Field \"{field}\" reads from a data rule that does not exist",
                    &[("field", &mapping.field)],
                ),
            )),
            _ => {}
        }
    }
    // what the service refuses to share without: mapped to a block or a fixed value, set by a
    // field fill, or made unnecessary by the field that stands in for it
    let mapped = crate::effective_mappings(layout, button, Some(connection.kind), reg);
    // a step of a dropdown's path fills its field by itself (#136: the issue type after the project)
    let by_step = |field: &str| {
        mapped.iter().any(|m| {
            matches!(&m.source, ValueSource::Block(id) if matches!(
                layout.block(id).map(|b| &b.kind),
                Some(BlockKind::Dropdown(d)) if d.step_fields().any(|f| f == field)
            ))
        })
    };
    let sends = |field: &str| {
        mapped.iter().any(|m| m.field == field)
            || by_step(field)
            || reg.field_filled(connection_id, field)
    };
    for need in reg.needs(connection_id) {
        if sends(&need.field) || need.unless.as_deref().is_some_and(sends) {
            continue;
        }
        out.push(issue(
            block,
            Severity::Error,
            Code::ServiceNeedsField,
            tf(
                "\u{201c}{name}\u{201d} is required: map it to a block in the layout",
                &[("name", &need.label)],
            ),
        ));
    }
    out.extend(cannot_send_issues(layout, block, reg));
    out
}

/// One warning for each block this button's destination has no place for, so the builder can say
/// what a button leaves out and why.
fn cannot_send_issues(layout: &Layout, button_block: &Block, reg: &dyn Registry) -> Vec<Issue> {
    let Some(r) = reach(layout, &button_block.id, reg) else {
        return Vec::new();
    };
    r.blocks
        .iter()
        .filter_map(|b| match &b.verdict {
            Verdict::CannotSend { why } => {
                let name = layout
                    .block(&b.block_id)
                    .map(|blk| match &blk.kind {
                        BlockKind::Screenshot(_) => t("the screenshot").to_string(),
                        BlockKind::Video(_) => t("the video").to_string(),
                        BlockKind::Files(f) if f.title.trim().is_empty() => {
                            t("the files").to_string()
                        }
                        BlockKind::Files(f) => tf(
                            "the files in \u{201c}{title}\u{201d}",
                            &[("title", &f.title.trim())],
                        ),
                        BlockKind::Text(t) if !t.title.trim().is_empty() => {
                            format!("\u{201c}{}\u{201d}", t.title.trim())
                        }
                        BlockKind::Dropdown(d) if !d.title.trim().is_empty() => {
                            format!("\u{201c}{}\u{201d}", d.title.trim())
                        }
                        _ => format!("block \"{}\"", blk.id),
                    })
                    .unwrap_or_else(|| b.block_id.clone());
                Some(issue(
                    button_block,
                    Severity::Warning,
                    Code::CannotSend,
                    tf(
                        "This button does not send {name}: {why}",
                        &[("name", &name), ("why", &why)],
                    ),
                ))
            }
            _ => None,
        })
        .collect()
}

/// A block to fill that no sharing button sends. Only when the layout has a button: a layout
/// without one sends nothing anyway, and says so elsewhere.
fn check_sent(layout: &Layout, reg: &dyn Registry, out: &mut Vec<Issue>) {
    let reaches: Vec<_> = layout
        .blocks
        .iter()
        .filter(|b| matches!(b.kind, BlockKind::SharingButton(_)))
        .filter_map(|b| reach(layout, &b.id, reg))
        .collect();
    if reaches.is_empty() {
        return;
    }
    for block in &layout.blocks {
        let title = match &block.kind {
            // a zip name is used when the share is saved here, not sent
            BlockKind::Text(t) if t.role != TextRole::ZipName => &t.title,
            BlockKind::Dropdown(d) => &d.title,
            BlockKind::Tags(t) => &t.title,
            _ => continue,
        };
        if reaches
            .iter()
            .all(|r| matches!(r.of(&block.id), Some(Verdict::NotUsed)))
        {
            let name = if title.trim().is_empty() {
                block.id.as_str()
            } else {
                title.trim()
            };
            out.push(issue(
                block,
                Severity::Warning,
                Code::NotSent,
                tf(
                    "No sharing button sends \u{201c}{name}\u{201d}, so what is put in it goes nowhere: choose the field it fills in a button\u{2019}s properties",
                    &[("name", &name)],
                ),
            ));
        }
    }
}

fn check_geometry(layout: &Layout, out: &mut Vec<Issue>) {
    if !(crate::MIN_COLUMNS..=crate::MAX_COLUMNS).contains(&layout.columns) {
        out.push(Issue {
            block_id: None,
            severity: Severity::Warning,
            code: Code::BadColumns,
            message: tf(
                "A grid has {MIN_COLUMNS} to {MAX_COLUMNS} columns: {layout} is used",
                &[
                    ("MIN_COLUMNS", &crate::MIN_COLUMNS),
                    ("MAX_COLUMNS", &crate::MAX_COLUMNS),
                    ("layout", &layout.grid_columns()),
                ],
            ),
        });
    }
    for (i, block) in layout.blocks.iter().enumerate() {
        if layout.blocks[..i].iter().any(|b| b.id == block.id) {
            out.push(issue(
                block,
                Severity::Error,
                Code::DuplicateId,
                t("Two blocks share an id"),
            ));
        }
        if block.rect.w == 0 || block.rect.h == 0 {
            out.push(issue(
                block,
                Severity::Error,
                Code::EmptySize,
                t("Block has no size"),
            ));
        } else if block.rect.right() > layout.grid_columns() {
            out.push(issue(
                block,
                Severity::Error,
                Code::OutOfBounds,
                t("Block extends past the right edge of the grid"),
            ));
        } else if block.rect.bottom() > crate::grid::MAX_ROWS {
            out.push(issue(
                block,
                Severity::Error,
                Code::OutOfBounds,
                t("Block goes too far down the grid"),
            ));
        }
        if let Some(other) = layout.blocks[..i]
            .iter()
            .find(|b| b.rect.overlaps(&block.rect) && !layout.may_share(&b.id, &block.id))
        {
            out.push(issue(
                block,
                Severity::Error,
                Code::Overlap,
                tf("Overlaps block \"{id}\"", &[("id", &other.id)]),
            ));
        }
    }
}

fn check_tabs(layout: &Layout, block: &Block, tabs: &TabsBlock, out: &mut Vec<Issue>) {
    let mut bad =
        |severity, message: String| out.push(issue(block, severity, Code::BadTabs, message));
    if !(crate::MIN_TABS..=crate::MAX_TABS).contains(&tabs.tabs.len()) {
        bad(
            Severity::Error,
            tf(
                "A Tabs block has {MIN_TABS} to {MAX_TABS} tabs",
                &[
                    ("MIN_TABS", &crate::MIN_TABS),
                    ("MAX_TABS", &crate::MAX_TABS),
                ],
            ),
        );
    }
    let r = &block.rect;
    if r.w < crate::MIN_TABS_SIZE || r.h < crate::MIN_TABS_SIZE {
        bad(
            Severity::Error,
            tf(
                "A Tabs block is at least {size} by {size} cells",
                &[("size", &crate::MIN_TABS_SIZE)],
            ),
        );
    }
    for (i, tab) in tabs.tabs.iter().enumerate() {
        for id in &tab.blocks {
            let name = &tab.name;
            // a block is in the first tab that lists it; any other that lists it is wrong
            if layout.tab_of(id).map(|(t, j)| (t.id.as_str(), j)) != Some((block.id.as_str(), i)) {
                bad(
                    Severity::Error,
                    tf("The block \"{id}\" is in two tabs", &[("id", &id)]),
                );
                continue;
            }
            match layout.block(id) {
                None => bad(
                    Severity::Warning,
                    tf("The tab \u{201c}{name}\u{201d} lists the block \"{id}\", which is not in this layout", &[("name", &name), ("id", &id)]),
                ),
                Some(b) if matches!(b.kind, BlockKind::Tabs(_)) => {
                    bad(Severity::Error, t("Tabs cannot go inside tabs").into())
                }
                Some(b)
                    if b.rect.x < r.x
                        || b.rect.y < r.y
                        || b.rect.right() > r.right()
                        || b.rect.bottom() > r.bottom() =>
                {
                    bad(
                        Severity::Error,
                        tf("The block \"{id}\" of the tab \u{201c}{name}\u{201d} is not inside the tabs", &[("id", &id), ("name", &name)]),
                    )
                }
                Some(_) => {}
            }
        }
    }
}

fn check_variables(block: &Block, text: &str, reg: &dyn Registry, out: &mut Vec<Issue>) {
    for name in template::variables(text) {
        if !reg.is_known_variable(&name) {
            out.push(issue(
                block,
                Severity::Debug,
                Code::UnresolvedVariable,
                tf(
                    "{var} is not defined by any data rule",
                    &[("var", &format!("{{{name}}}"))],
                ),
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::*;
    use std::collections::HashMap;

    #[derive(Default)]
    struct Reg {
        connections: HashMap<String, ConnectionInfo>,
        rules: Vec<String>,
        needs: Vec<FieldNeed>,
        filled: Vec<String>,
    }

    impl Reg {
        fn with(mut self, id: &str, kind: ConnectionKind, state: ConnectionState) -> Self {
            self.connections
                .insert(id.into(), ConnectionInfo::new(kind, state));
            self
        }
        fn rule(mut self, id: &str) -> Self {
            self.rules.push(id.into());
            self
        }
    }

    impl Registry for Reg {
        fn connection(&self, id: &str) -> Option<ConnectionInfo> {
            self.connections.get(id).copied()
        }
        fn rule_exists(&self, id: &str) -> bool {
            self.rules.iter().any(|r| r == id)
        }
        fn is_known_variable(&self, name: &str) -> bool {
            self.rules.iter().any(|r| name == format!("rule.{r}"))
        }
        fn needs(&self, _connection_id: &str) -> Vec<FieldNeed> {
            self.needs.clone()
        }
        fn field_filled(&self, _connection_id: &str, field: &str) -> bool {
            self.filled.iter().any(|f| f == field)
        }
    }

    fn at(id: &str, y: u32, kind: BlockKind) -> Block {
        Block {
            id: id.into(),
            rect: Rect::new(0, y, 6, 1),
            shown_when: None,
            kind,
        }
    }

    fn button(connection: Option<&str>, prompt: Option<&str>) -> BlockKind {
        BlockKind::SharingButton(SharingButton {
            label: "Send".into(),
            connection_id: connection.map(String::from),
            prompt_block_id: prompt.map(String::from),
            mappings: vec![],
            on_success: OnSuccess::CloseWindow,
            send: Default::default(),
            required: Vec::new(),
            react: false,
            ..Default::default()
        })
    }

    fn text(role: TextRole, body: &str) -> BlockKind {
        BlockKind::Text(TextBlock {
            title: "T".into(),
            placement: TitlePlacement::Above,
            role,
            default_text: body.into(),
            formatting: true,
            one_line: false,
        })
    }

    fn layout(blocks: Vec<Block>) -> Layout {
        Layout {
            accepts_input: false,
            columns: crate::GRID_COLUMNS,
            id: "l".into(),
            name: "L".into(),
            blocks,
        }
    }

    fn codes(issues: &[Issue]) -> Vec<Code> {
        issues.iter().map(|i| i.code).collect()
    }

    #[test]
    fn a_video_block_is_fine_alone_and_beside_a_screenshot() {
        let alone = layout(vec![at("clip", 0, BlockKind::Video(Default::default()))]);
        assert!(validate(&alone, &Reg::default()).is_empty());

        let both = layout(vec![
            at("shot", 0, BlockKind::Screenshot(Default::default())),
            at("clip", 1, BlockKind::Video(Default::default())),
        ]);
        assert!(validate(&both, &Reg::default()).is_empty());
    }

    #[test]
    fn empty_layout_is_clean() {
        assert!(validate(&Layout::empty("l", "L"), &Reg::default()).is_empty());
    }

    #[test]
    fn button_without_connection_warns_and_saves_locally() {
        let l = layout(vec![at("s", 0, button(None, None))]);
        let issues = validate(&l, &Reg::default());
        assert_eq!(codes(&issues), vec![Code::NoConnection]);
        assert_eq!(issues[0].severity, Severity::Warning);
        assert!(issues[0].message.contains("Save locally"));
        assert_eq!(
            sharing_mode(&l, "s", &Reg::default()),
            SharingMode::SaveLocally
        );
        // The layout itself has nothing to block; the folder for saved zips is the caller's check.
        assert_eq!(sharing_state(&l, "s", &Reg::default()), SharingState::Ready);
    }

    #[test]
    fn a_window_has_room_for_five_sharing_buttons_and_the_sixth_cannot_send() {
        let reg = Reg::default().with("jira", ConnectionKind::Jira, ConnectionState::Connected);
        let buttons = |n: u32| {
            layout(
                (0..n)
                    .map(|i| at(&format!("s{i}"), i, button(Some("jira"), None)))
                    .collect(),
            )
        };
        let five = buttons(5);
        assert!(validate(&five, &reg).is_empty());
        assert_eq!(sharing_state(&five, "s4", &reg), SharingState::Ready);

        // a button's other destinations are in its box: buttons of their own, none past the
        // limit, none overlapping it (#134)
        let mut more = buttons(5);
        if let BlockKind::SharingButton(b) = &mut more.blocks[0].kind {
            b.also = vec![
                Destination {
                    connection_id: Some("jira".into()),
                    ..Default::default()
                },
                Destination::default(),
            ];
        }
        let more = more.with_destinations();
        let ids: Vec<&str> = more.blocks.iter().map(|b| b.id.as_str()).collect();
        assert_eq!(ids, ["s0", "s1", "s2", "s3", "s4", "s0#1", "s0#2"]);
        assert_eq!(more.blocks[5].rect, more.blocks[0].rect);
        assert_eq!(sharing_state(&more, "s0#1", &reg), SharingState::Ready);
        // the second has no connection: a zip saved here, like any button without one
        assert_eq!(codes(&validate(&more, &reg)), vec![Code::NoConnection]);
        assert_eq!(validate(&more, &reg)[0].block_id.as_deref(), Some("s0#2"));

        let six = buttons(6);
        let issues = validate(&six, &reg);
        assert_eq!(codes(&issues), vec![Code::TooManySharingButtons]);
        assert_eq!(issues[0].block_id.as_deref(), Some("s5"));
        assert_eq!(issues[0].severity, Severity::Error);
        assert_eq!(sharing_state(&six, "s4", &reg), SharingState::Ready);
        assert_eq!(
            sharing_state(&six, "s5", &reg),
            SharingState::Disabled(vec![Code::TooManySharingButtons])
        );
        // even a button that only saves locally cannot go past the limit
        let local = layout(
            (0..6)
                .map(|i| at(&format!("s{i}"), i, button(None, None)))
                .collect(),
        );
        assert_eq!(
            sharing_state(&local, "s5", &Reg::default()),
            SharingState::Disabled(vec![Code::TooManySharingButtons])
        );
    }

    #[test]
    fn button_to_a_connected_service_is_ready() {
        let reg = Reg::default().with("jira", ConnectionKind::Jira, ConnectionState::Connected);
        let l = layout(vec![at("s", 0, button(Some("jira"), None))]);
        assert!(validate(&l, &reg).is_empty());
        assert_eq!(sharing_state(&l, "s", &reg), SharingState::Ready);
    }

    #[test]
    fn ai_destination_needs_a_prompt_block() {
        let reg = Reg::default().with("claude", ConnectionKind::Claude, ConnectionState::Connected);
        let l = layout(vec![at("s", 0, button(Some("claude"), None))]);
        assert_eq!(codes(&validate(&l, &reg)), vec![Code::PromptBlockMissing]);
        assert!(matches!(
            sharing_state(&l, "s", &reg),
            SharingState::Disabled(_)
        ));
    }

    #[test]
    fn plain_text_block_is_not_a_prompt() {
        let reg = Reg::default().with("claude", ConnectionKind::Claude, ConnectionState::Connected);
        let l = layout(vec![
            at("t", 0, text(TextRole::Plain, "")),
            at("s", 1, button(Some("claude"), Some("t"))),
        ]);
        assert_eq!(codes(&validate(&l, &reg)), vec![Code::PromptBlockNotPrompt]);
    }

    #[test]
    fn bound_prompt_block_enables_the_button() {
        let reg = Reg::default().with("claude", ConnectionKind::Claude, ConnectionState::Connected);
        let l = layout(vec![
            at("p", 0, text(TextRole::Prompt, "")),
            at("s", 1, button(Some("claude"), Some("p"))),
        ]);
        assert!(validate(&l, &reg).is_empty());
        assert_eq!(sharing_state(&l, "s", &reg), SharingState::Ready);
    }

    #[test]
    fn one_zip_name_block_is_fine_and_a_second_is_ignored_with_a_warning() {
        let reg = Reg::default();
        let one = layout(vec![at("z", 0, text(TextRole::ZipName, ""))]);
        assert!(validate(&one, &reg).is_empty());
        let two = layout(vec![
            at("z1", 0, text(TextRole::ZipName, "")),
            at("z2", 1, text(TextRole::ZipName, "")),
        ]);
        let issues = validate(&two, &reg);
        assert_eq!(codes(&issues), vec![Code::SeveralZipNames]);
        assert_eq!(issues[0].severity, Severity::Warning);
        assert_eq!(issues[0].block_id.as_deref(), Some("z2"));
    }

    #[test]
    fn a_subfolder_that_could_leave_the_folder_warns() {
        let files = |sub: &str| {
            BlockKind::Files(FilesBlock {
                title: "Logs".into(),
                include: vec!["*.log".into()],
                preselect: vec![],
                look_in: LookIn {
                    folders: vec![LookFolder::Program],
                    subfolder: sub.into(),
                },
            })
        };
        let reg = Reg::default();
        assert!(validate(&layout(vec![at("f", 0, files("logs"))]), &reg).is_empty());
        assert!(validate(&layout(vec![at("f", 0, files(""))]), &reg).is_empty());
        let issues = validate(&layout(vec![at("f", 0, files("../secrets"))]), &reg);
        assert_eq!(codes(&issues), vec![Code::BadSubfolder]);
        assert_eq!(issues[0].severity, Severity::Warning);
    }

    #[test]
    fn a_zip_name_block_is_not_a_prompt() {
        let reg = Reg::default().with("claude", ConnectionKind::Claude, ConnectionState::Connected);
        let l = layout(vec![
            at("z", 0, text(TextRole::ZipName, "")),
            at("s", 1, button(Some("claude"), Some("z"))),
        ]);
        assert_eq!(codes(&validate(&l, &reg)), vec![Code::PromptBlockNotPrompt]);
    }

    #[test]
    fn removed_prompt_block_disables_the_button_again() {
        let reg = Reg::default().with("claude", ConnectionKind::Claude, ConnectionState::Connected);
        let l = layout(vec![at("s", 1, button(Some("claude"), Some("gone")))]);
        assert_eq!(
            sharing_state(&l, "s", &reg),
            SharingState::Disabled(vec![Code::PromptBlockMissing])
        );
    }

    #[test]
    fn expired_sign_in_warns_but_stays_enabled() {
        let reg = Reg::default().with("jira", ConnectionKind::Jira, ConnectionState::Expired);
        let l = layout(vec![at("s", 0, button(Some("jira"), None))]);
        let issues = validate(&l, &reg);
        assert_eq!(codes(&issues), vec![Code::ConnectionExpired]);
        assert_eq!(issues[0].severity, Severity::Warning);
        assert_eq!(sharing_state(&l, "s", &reg), SharingState::Ready);
    }

    #[test]
    fn a_connection_that_is_not_signed_in_is_not_active() {
        let reg = Reg::default().with("jira", ConnectionKind::Jira, ConnectionState::Disconnected);
        let l = layout(vec![at("s", 0, button(Some("jira"), None))]);
        let issues = validate(&l, &reg);
        assert_eq!(codes(&issues), vec![Code::ConnectionDisconnected]);
        assert_eq!(issues[0].severity, Severity::Warning);
        assert_eq!(sharing_mode(&l, "s", &reg), SharingMode::SaveLocally);
        assert_eq!(sharing_state(&l, "s", &reg), SharingState::Ready);
    }

    #[test]
    fn an_ai_button_without_a_prompt_still_saves_locally_when_not_signed_in() {
        // The prompt is for the AI tool; a local zip does not need one.
        let reg = Reg::default().with(
            "claude",
            ConnectionKind::Claude,
            ConnectionState::Disconnected,
        );
        let l = layout(vec![at("s", 0, button(Some("claude"), None))]);
        assert_eq!(
            codes(&validate(&l, &reg)),
            vec![Code::ConnectionDisconnected]
        );
        assert_eq!(sharing_state(&l, "s", &reg), SharingState::Ready);
    }

    #[test]
    fn a_deleted_connection_warns_and_saves_locally() {
        let l = layout(vec![at("s", 0, button(Some("old"), None))]);
        let issues = validate(&l, &Reg::default());
        assert_eq!(codes(&issues), vec![Code::MissingConnection]);
        assert_eq!(issues[0].severity, Severity::Warning);
        assert_eq!(
            sharing_mode(&l, "s", &Reg::default()),
            SharingMode::SaveLocally
        );
    }

    #[test]
    fn signed_in_and_expired_connections_send() {
        let reg = Reg::default()
            .with("a", ConnectionKind::Jira, ConnectionState::Connected)
            .with("b", ConnectionKind::Jira, ConnectionState::Expired);
        let l = layout(vec![
            at("s", 0, button(Some("a"), None)),
            at("t", 1, button(Some("b"), None)),
        ]);
        assert_eq!(sharing_mode(&l, "s", &reg), SharingMode::Send);
        assert_eq!(sharing_mode(&l, "t", &reg), SharingMode::Send);
    }

    #[test]
    fn disconnected_dropdown_is_an_error() {
        let reg = Reg::default().with("jira", ConnectionKind::Jira, ConnectionState::Disconnected);
        let l = layout(vec![at(
            "d",
            0,
            BlockKind::Dropdown(DropdownBlock::new(
                "Project",
                DropdownSource::WebApi {
                    connection_id: "jira".into(),
                    options_id: "projects".into(),
                },
            )),
        )]);
        let issues = validate(&l, &reg);
        assert_eq!(codes(&issues), vec![Code::ConnectionDisconnected]);
        assert_eq!(issues[0].severity, Severity::Error);
    }

    #[test]
    fn a_list_narrowed_by_a_missing_text_block_is_a_warning() {
        let reg = Reg::default().with("d", ConnectionKind::Discord, ConnectionState::Connected);
        let list = |narrow: Option<&str>| {
            let mut d = DropdownBlock::new(
                "Thread",
                DropdownSource::WebApi {
                    connection_id: "d".into(),
                    options_id: "threads".into(),
                },
            );
            d.narrow_by = narrow.map(String::from);
            at("thread", 0, BlockKind::Dropdown(d))
        };
        let title = at(
            "title",
            1,
            BlockKind::Text(TextBlock {
                title: "Title".into(),
                placement: TitlePlacement::Above,
                role: TextRole::Plain,
                default_text: String::new(),
                formatting: true,
                one_line: false,
            }),
        );
        assert!(validate(&layout(vec![list(Some("title")), title.clone()]), &reg).is_empty());
        assert!(validate(&layout(vec![list(None), title]), &reg).is_empty());
        let issues = validate(&layout(vec![list(Some("nope"))]), &reg);
        assert_eq!(codes(&issues), vec![Code::NarrowByMissing]);
        assert_eq!(issues[0].severity, Severity::Warning);
    }

    fn web(id: &str, title: &str, connection: &str, list: &str, y: u32) -> Block {
        at(
            id,
            y,
            BlockKind::Dropdown(DropdownBlock::new(
                title,
                DropdownSource::WebApi {
                    connection_id: connection.into(),
                    options_id: list.into(),
                },
            )),
        )
    }

    fn deeper(mut b: Block, list: &str, field: &str) -> Block {
        if let BlockKind::Dropdown(d) = &mut b.kind {
            d.deeper = vec![crate::model::Deeper::new(list, field)];
        }
        b
    }

    fn when(mut b: Block, block: &str, any_of: &[&str]) -> Block {
        b.shown_when = Some(crate::model::ShownWhen {
            block: block.into(),
            any_of: any_of.iter().map(|v| v.to_string()).collect(),
        });
        b
    }

    #[test]
    fn a_block_shown_for_some_choices_needs_a_dropdown_and_a_choice() {
        let reg = Reg::default().with("j", ConnectionKind::Jira, ConnectionState::Connected);
        let project = || web("p", "Project", "j", "projects", 0);
        let comp =
            |b: &str, any: &[&str]| when(web("c", "Components", "j", "components:CTG", 1), b, any);
        assert!(validate(&layout(vec![project(), comp("p", &["CTG"])]), &reg).is_empty());
        // a block that is not a dropdown, itself, or no choice: never shown, said
        let note = at("n", 2, text(TextRole::Plain, ""));
        for l in [
            layout(vec![project(), comp("n", &["CTG"]), note]),
            layout(vec![project(), comp("c", &["CTG"])]),
            layout(vec![project(), comp("p", &[" "])]),
        ] {
            let issues = validate(&l, &reg);
            assert_eq!(codes(&issues), vec![Code::ShownWhen], "{issues:?}");
            assert_eq!(issues[0].severity, Severity::Warning);
        }
        // what is not filled in cannot be hidden
        let shot = when(
            at("s", 3, BlockKind::Screenshot(Default::default())),
            "p",
            &["CTG"],
        );
        assert_eq!(
            codes(&validate(&layout(vec![project(), shot]), &reg)),
            vec![Code::ShownWhen]
        );
    }

    #[test]
    fn dropdowns_shown_for_different_projects_may_choose_from_the_same_list() {
        let reg = Reg::default().with("j", ConnectionKind::Jira, ConnectionState::Connected);
        let project = || web("p", "Project", "j", "projects", 0);
        let comp = |id: &str, y: u32, any: &[&str]| {
            when(web(id, "Components", "j", "components", y), "p", any)
        };
        let apart = layout(vec![
            project(),
            comp("c1", 1, &["CTG"]),
            comp("c2", 2, &["OOP", "KAN"]),
        ]);
        let issues = validate(&apart, &reg);
        assert!(issues.is_empty(), "{issues:?}");
        // shown together for KAN: the later one is refused, as before
        let together = layout(vec![
            project(),
            comp("c1", 1, &["CTG", "kan"]),
            comp("c2", 2, &["OOP", "KAN"]),
        ]);
        assert_eq!(codes(&validate(&together, &reg)), vec![Code::TwoPaths]);
    }

    #[test]
    fn one_dropdown_holds_the_path_and_a_second_for_the_same_list_is_refused() {
        let reg = Reg::default()
            .with("d", ConnectionKind::Discord, ConnectionState::Connected)
            .with("e", ConnectionKind::Discord, ConnectionState::Connected);
        let path = || {
            deeper(
                web("where", "Where to post", "d", "channels", 0),
                "threads",
                "thread",
            )
        };
        // one path dropdown is fine
        assert!(validate(&layout(vec![path()]), &reg).is_empty());
        // the same list twice, for the same connection: the later one is refused
        let twice = layout(vec![path(), web("again", "Channel", "d", "channels", 1)]);
        let issues = validate(&twice, &reg);
        assert_eq!(codes(&issues), vec![Code::TwoPaths]);
        assert_eq!(issues[0].block_id.as_deref(), Some("again"));
        assert_eq!(issues[0].severity, Severity::Error);
        // a separate dropdown for the list the path already goes on to is refused as well
        let inner = layout(vec![path(), web("t", "Thread", "d", "threads", 1)]);
        assert_eq!(codes(&validate(&inner, &reg)), vec![Code::TwoPaths]);
        // a separate dropdown for a step of the path, with a value of its own, wherever it is: it
        // goes, the path stays (#141: Jira's issue types beside the project's path)
        let jira = Reg::default().with("j", ConnectionKind::Jira, ConnectionState::Connected);
        let project = || {
            deeper(
                web("p", "Project", "j", "projects", 0),
                "issue_types",
                "issuetype",
            )
        };
        let types = || web("t", "Issue type", "j", "issue_types:OOP", 2);
        for l in [
            layout(vec![project(), types()]),
            layout(vec![types(), project()]),
        ] {
            let issues = validate(&l, &jira);
            let two: Vec<_> = issues.iter().filter(|i| i.code == Code::TwoPaths).collect();
            assert_eq!(two.len(), 1, "{issues:?}");
            assert_eq!(two[0].block_id.as_deref(), Some("t"));
        }
        // two lists with values of their own are two lists (two fields' suggestions)
        let a = web("a", "Platform", "j", "suggestions:customfield_1", 0);
        let b = web("b", "Severity", "j", "suggestions:customfield_2", 1);
        assert!(!codes(&validate(&layout(vec![a, b]), &jira)).contains(&Code::TwoPaths));
        // another connection has its own path
        let other = layout(vec![path(), web("x", "Channel", "e", "channels", 1)]);
        assert!(validate(&other, &reg).is_empty());
    }

    #[test]
    fn the_old_channel_and_thread_dropdowns_still_work_but_are_pointed_out() {
        let reg = Reg::default().with("d", ConnectionKind::Discord, ConnectionState::Connected);
        let l = layout(vec![
            web("c", "Channel", "d", "channels", 0),
            web("t", "Thread", "d", "threads", 1),
        ]);
        let issues = validate(&l, &reg);
        assert_eq!(codes(&issues), vec![Code::SeparateThreads]);
        assert_eq!(issues[0].severity, Severity::Warning);
        assert_eq!(issues[0].block_id.as_deref(), Some("t"));
    }

    #[test]
    fn claude_chat_dropdown_needs_no_connection() {
        let l = layout(vec![at(
            "d",
            0,
            BlockKind::Dropdown(DropdownBlock::new("Chat", DropdownSource::ClaudeChats)),
        )]);
        assert!(validate(&l, &Reg::default()).is_empty());
    }

    #[test]
    fn unresolved_variables_use_the_debug_severity() {
        let reg = Reg::default().rule("build");
        let l = layout(vec![at(
            "t",
            0,
            text(TextRole::Plain, "{{rule.build}} {{rule.nope}}"),
        )]);
        let issues = validate(&l, &reg);
        assert_eq!(codes(&issues), vec![Code::UnresolvedVariable]);
        assert_eq!(issues[0].severity, Severity::Debug);
        assert!(issues[0].message.contains("rule.nope"));
    }

    #[test]
    fn mapping_to_a_removed_block_is_an_error() {
        let reg = Reg::default().with("jira", ConnectionKind::Jira, ConnectionState::Connected);
        let l = layout(vec![at(
            "s",
            0,
            BlockKind::SharingButton(SharingButton {
                label: "Send".into(),
                connection_id: Some("jira".into()),
                prompt_block_id: None,
                mappings: vec![
                    InfoMapping {
                        field: "summary".into(),
                        source: ValueSource::Block("gone".into()),
                        update: None,
                    },
                    InfoMapping {
                        field: "build".into(),
                        source: ValueSource::Rule("nope".into()),
                        update: None,
                    },
                ],
                on_success: OnSuccess::KeepOpen,
                send: Default::default(),
                required: Vec::new(),
                react: false,
                ..Default::default()
            }),
        )]);
        let issues = validate(&l, &reg);
        assert_eq!(
            codes(&issues),
            vec![Code::MappingBlockMissing, Code::MappingRuleMissing]
        );
        // A missing block blocks sending; a missing rule alone does not.
        assert!(
            matches!(sharing_state(&l, "s", &reg), SharingState::Disabled(ref c) if c == &[Code::MappingBlockMissing])
        );
    }

    #[test]
    fn geometry_problems() {
        let mut wide = at("wide", 5, BlockKind::Screenshot(Default::default()));
        wide.rect = Rect::new(8, 5, 6, 1);
        let mut flat = at("flat", 6, BlockKind::Screenshot(Default::default()));
        flat.rect = Rect::new(0, 6, 0, 1);
        let l = layout(vec![
            at("a", 0, BlockKind::Screenshot(Default::default())),
            at("a", 0, BlockKind::Screenshot(Default::default())), // same id and same cells
            wide,
            flat,
        ]);
        let c = codes(&validate(&l, &Reg::default()));
        assert!(c.contains(&Code::DuplicateId));
        assert!(c.contains(&Code::Overlap));
        assert!(c.contains(&Code::OutOfBounds));
        assert!(c.contains(&Code::EmptySize));
    }

    #[test]
    fn a_wider_grid_has_room_on_the_side_and_its_column_count_is_checked() {
        let mut wide = at("wide", 0, BlockKind::Screenshot(Default::default()));
        wide.rect = Rect::new(12, 0, 4, 1);
        let mut l = layout(vec![wide]);
        assert!(codes(&validate(&l, &Reg::default())).contains(&Code::OutOfBounds));
        l.columns = 16;
        let c = codes(&validate(&l, &Reg::default()));
        assert!(!c.contains(&Code::OutOfBounds), "{c:?}");
        assert!(!c.contains(&Code::BadColumns));
        assert!(l.can_place(&Rect::new(14, 1, 2, 1), None));
        l.columns = 40;
        assert!(codes(&validate(&l, &Reg::default())).contains(&Code::BadColumns));
        assert_eq!(l.grid_columns(), crate::MAX_COLUMNS);
    }

    #[test]
    fn the_column_count_is_written_only_when_it_is_not_twelve() {
        let mut l = layout(vec![]);
        let json = serde_json::to_string(&l).unwrap();
        assert!(!json.contains("columns"), "{json}");
        l.columns = 18;
        let json = serde_json::to_string(&l).unwrap();
        assert!(json.contains("\"columns\":18"), "{json}");
        let back: Layout = serde_json::from_str(&json).unwrap();
        assert_eq!(back.columns, 18);
        let old: Layout = serde_json::from_str("{\"blocks\":[]}").unwrap();
        assert_eq!(old.columns, 12);
    }

    fn files_block() -> BlockKind {
        BlockKind::Files(FilesBlock {
            title: "Logs".into(),
            include: vec![],
            preselect: vec![],
            look_in: LookIn::default(),
        })
    }

    #[test]
    fn a_button_says_which_block_its_destination_cannot_take_and_still_works() {
        let reg = Reg::default().with("r", ConnectionKind::Reddit, ConnectionState::Connected);
        let l = layout(vec![
            at("shot", 0, BlockKind::Screenshot(Default::default())),
            at("files", 1, files_block()),
            at("go", 2, button(Some("r"), None)),
        ]);
        let issues = validate(&l, &reg);
        assert_eq!(codes(&issues), vec![Code::CannotSend]);
        assert_eq!(issues[0].severity, Severity::Warning);
        assert_eq!(issues[0].block_id.as_deref(), Some("go"));
        assert!(
            issues[0].message.contains("files in \u{201c}Logs\u{201d}")
                && issues[0].message.contains("Reddit"),
            "{}",
            issues[0].message
        );
        // Only a warning: the rest of the share still goes.
        assert_eq!(sharing_state(&l, "go", &reg), SharingState::Ready);
    }

    #[test]
    fn a_destination_that_takes_the_block_gets_no_such_warning() {
        let reg = Reg::default().with("j", ConnectionKind::Jira, ConnectionState::Connected);
        let l = layout(vec![
            at("files", 0, files_block()),
            at("go", 1, button(Some("j"), None)),
        ]);
        assert!(validate(&l, &reg).is_empty());
    }

    #[test]
    fn switching_the_files_off_on_the_button_removes_nothing_to_warn_about() {
        let reg = Reg::default().with("r", ConnectionKind::Reddit, ConnectionState::Connected);
        let BlockKind::SharingButton(mut b) = button(Some("r"), None) else {
            unreachable!()
        };
        b.send.files = FilesHow::None;
        let l = layout(vec![
            at("files", 0, files_block()),
            at("go", 1, BlockKind::SharingButton(b)),
        ]);
        assert!(validate(&l, &reg).is_empty());
    }

    #[test]
    fn a_block_no_button_sends_is_said() {
        let reg = Reg::default();
        let mapped = |field: &str, block: &str| {
            let BlockKind::SharingButton(mut b) = button(None, None) else {
                unreachable!()
            };
            b.mappings = vec![InfoMapping {
                field: field.into(),
                source: ValueSource::Block(block.into()),
                update: None,
            }];
            BlockKind::SharingButton(b)
        };
        let l = layout(vec![
            at("summary", 0, text(TextRole::Plain, "")),
            at("note", 1, text(TextRole::Plain, "")),
            at("send", 2, mapped("summary", "summary")),
        ]);
        let not_sent: Vec<_> = validate(&l, &reg)
            .into_iter()
            .filter(|i| i.code == Code::NotSent)
            .map(|i| i.block_id.unwrap_or_default())
            .collect();
        assert_eq!(not_sent, vec!["note".to_string()]);
        // a warning, not a block: the button still works
        assert!(!is_blocking(Code::NotSent));
        // no button at all: nothing is sent anyway, nothing to say about each block
        let alone = layout(vec![at("note", 0, text(TextRole::Plain, ""))]);
        assert!(validate(&alone, &reg)
            .iter()
            .all(|i| i.code != Code::NotSent));
    }

    #[test]
    fn issues_are_sorted_most_severe_first() {
        let reg = Reg::default();
        let l = layout(vec![
            at("t", 0, text(TextRole::Plain, "{{x}}")),
            at("s", 1, button(None, None)),
            at("e", 1, BlockKind::Screenshot(Default::default())), // overlaps the button: an error
        ]);
        let issues = validate(&l, &reg);
        let sev: Vec<Severity> = issues.iter().map(|i| i.severity).collect();
        // the warnings: no connection chosen, and the text no button sends
        assert_eq!(
            sev,
            vec![
                Severity::Error,
                Severity::Warning,
                Severity::Warning,
                Severity::Debug
            ]
        );
        assert_eq!(worst(&issues), Some(Severity::Error));
        assert_eq!(worst(&[]), None);
    }

    fn tabs(names: &[(&str, &[&str])]) -> BlockKind {
        BlockKind::Tabs(TabsBlock {
            tabs: names
                .iter()
                .map(|(n, ids)| Tab {
                    name: (*n).into(),
                    blocks: ids.iter().map(|s| s.to_string()).collect(),
                    locked: false,
                })
                .collect(),
            side: TabSide::Top,
        })
    }

    fn sized(id: &str, rect: Rect, kind: BlockKind) -> Block {
        Block {
            id: id.into(),
            rect,
            shown_when: None,
            kind,
        }
    }

    fn bad_tabs(l: &Layout) -> Vec<String> {
        validate(l, &Reg::default())
            .into_iter()
            .filter(|i| matches!(i.code, Code::BadTabs | Code::Overlap))
            .map(|i| i.message)
            .collect()
    }

    #[test]
    fn blocks_in_tabs_share_the_tabs_area_and_one_another_s_across_tabs() {
        let l = layout(vec![
            sized(
                "tabs",
                Rect::new(0, 0, 6, 4),
                tabs(&[("One", &["a"]), ("Two", &["b"])]),
            ),
            sized(
                "a",
                Rect::new(0, 0, 6, 4),
                BlockKind::Screenshot(Default::default()),
            ),
            sized("b", Rect::new(0, 1, 3, 2), text(TextRole::Plain, "")),
        ]);
        assert!(bad_tabs(&l).is_empty(), "{:?}", bad_tabs(&l));
        assert_eq!(
            l.tab_of("b").map(|(t, i)| (t.id.as_str(), i)),
            Some(("tabs", 1))
        );
        assert!(l.may_share("a", "b") && l.may_share("tabs", "a") && !l.may_share("a", "a2"));
    }

    #[test]
    fn blocks_of_the_same_tab_or_outside_the_tabs_do_not_overlap() {
        let l = layout(vec![
            sized(
                "tabs",
                Rect::new(0, 0, 6, 4),
                tabs(&[("One", &["a", "b"]), ("Two", &[])]),
            ),
            sized(
                "a",
                Rect::new(0, 0, 4, 2),
                BlockKind::Screenshot(Default::default()),
            ),
            sized(
                "b",
                Rect::new(2, 1, 4, 2),
                BlockKind::Screenshot(Default::default()),
            ),
            sized(
                "c",
                Rect::new(5, 3, 2, 1),
                BlockKind::Screenshot(Default::default()),
            ),
        ]);
        assert_eq!(
            bad_tabs(&l),
            vec![
                "Overlaps block \"a\"".to_string(),
                "Overlaps block \"tabs\"".to_string()
            ]
        );
    }

    #[test]
    fn says_what_is_wrong_with_tabs() {
        let l = layout(vec![
            sized(
                "tabs",
                Rect::new(0, 0, 1, 4),
                tabs(&[("One", &["a", "gone", "inner"])]),
            ),
            sized(
                "a",
                Rect::new(0, 3, 1, 2),
                BlockKind::Screenshot(Default::default()),
            ),
            sized(
                "inner",
                Rect::new(0, 0, 1, 1),
                tabs(&[("x", &[]), ("y", &["a"])]),
            ),
        ]);
        let all = bad_tabs(&l);
        for want in [
            "A Tabs block has 2 to 5 tabs",
            "A Tabs block is at least 2 by 2 cells",
            "The block \"a\" of the tab \u{201c}One\u{201d} is not inside the tabs",
            "The tab \u{201c}One\u{201d} lists the block \"gone\", which is not in this layout",
            "Tabs cannot go inside tabs",
        ] {
            assert!(all.iter().any(|m| m == want), "{want} not in {all:?}");
        }
        // the inner Tabs block lists "a" too
        assert!(
            all.iter().any(|m| m == "The block \"a\" is in two tabs"),
            "{all:?}"
        );
    }

    #[test]
    fn tabs_keep_their_shape_in_json() {
        let b = sized(
            "tabs",
            Rect::new(0, 0, 4, 3),
            BlockKind::Tabs(TabsBlock {
                tabs: vec![
                    Tab::named("Logs"),
                    Tab {
                        name: "Notes".into(),
                        blocks: vec!["n".into()],
                        locked: false,
                    },
                ],
                side: TabSide::Left,
            }),
        );
        let json = serde_json::to_value(&b).unwrap();
        assert_eq!(
            json,
            serde_json::json!({"id": "tabs", "rect": {"x": 0, "y": 0, "w": 4, "h": 3}, "type": "tabs",
                "tabs": [{"name": "Logs"}, {"name": "Notes", "blocks": ["n"]}], "side": "left"})
        );
        assert_eq!(serde_json::from_value::<Block>(json).unwrap(), b);
        // the side is "top" when it is not said
        let top: Block = serde_json::from_value(serde_json::json!({"id": "t", "rect": {"x": 0, "y": 0, "w": 2, "h": 2}, "type": "tabs", "tabs": [{"name": "A"}, {"name": "B"}]})).unwrap();
        assert!(matches!(
            top.kind,
            BlockKind::Tabs(TabsBlock {
                side: TabSide::Top,
                ..
            })
        ));
    }

    #[test]
    fn a_field_the_service_needs_must_be_sent_by_the_button() {
        let mut reg =
            Reg::default().with("slack", ConnectionKind::Slack, ConnectionState::Connected);
        reg.needs = vec![FieldNeed {
            field: "channel".into(),
            label: "Channel".into(),
            unless: Some("thread".into()),
        }];
        let with = |mappings: Vec<(&str, ValueSource)>| {
            let mut b = button(Some("slack"), None);
            if let BlockKind::SharingButton(s) = &mut b {
                s.mappings = mappings
                    .into_iter()
                    .map(|(field, source)| InfoMapping {
                        field: field.into(),
                        source,
                        update: None,
                    })
                    .collect();
            }
            layout(vec![at("s", 0, b), at("t", 1, text(TextRole::Plain, ""))])
        };
        // nothing sends it: an error that keeps the button grey, naming the field
        let l = with(vec![]);
        let issues = validate(&l, &reg);
        assert!(
            codes(&issues).contains(&Code::ServiceNeedsField),
            "{issues:?}"
        );
        assert!(issues
            .iter()
            .any(|i| i.message.contains("Channel") && i.severity == Severity::Error));
        assert!(matches!(
            sharing_state(&l, "s", &reg),
            SharingState::Disabled(c) if c == vec![Code::ServiceNeedsField]
        ));
        // a block, a fixed value, the field that stands in for it, or a field fill: fine
        for sent in [
            with(vec![("channel", ValueSource::Block("t".into()))]),
            with(vec![("channel", ValueSource::Fixed("#bugs".into()))]),
            with(vec![("thread", ValueSource::Block("t".into()))]),
        ] {
            assert!(!codes(&validate(&sent, &reg)).contains(&Code::ServiceNeedsField));
        }
        reg.filled = vec!["channel".into()];
        assert!(!codes(&validate(&with(vec![]), &reg)).contains(&Code::ServiceNeedsField));
        // a button that saves a zip here needs nothing of a service
        let local = layout(vec![at("s", 0, button(None, None))]);
        assert!(!codes(&validate(&local, &reg)).contains(&Code::ServiceNeedsField));
        // a step of a path dropdown the button sends fills it too (#136)
        let mut path = with(vec![("where", ValueSource::Block("w".into()))]);
        reg.filled = vec![];
        path.blocks.push(deeper(
            web("w", "Where", "slack", "workspaces", 2),
            "channels",
            "channel",
        ));
        assert!(!codes(&validate(&path, &reg)).contains(&Code::ServiceNeedsField));
    }
}

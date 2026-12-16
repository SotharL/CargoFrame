//! Layout data model. Serialized as-is into `layouts/<id>.json` and sent to the Svelte builder.

use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// A cell rectangle on the grid. `x` and `w` count columns, `y` and `h` count rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rect {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Layout {
    /// Taken from the file name when loaded.
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub blocks: Vec<Block>,
    /// Other programs on this computer may fill its text boxes and dropdowns
    /// (`cargoframe open --trigger <id> --set <block>=<text>`). Off unless the person turns it on.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub accepts_input: bool,
    /// Columns in its grid: 12, or more for a wider window with more side by side.
    #[serde(default = "twelve", skip_serializing_if = "is_twelve")]
    pub columns: u32,
}

fn twelve() -> u32 {
    crate::GRID_COLUMNS
}

fn is_twelve(n: &u32) -> bool {
    *n == crate::GRID_COLUMNS
}

impl Layout {
    /// A new layout has no blocks: the window opens empty with an "Edit layout" hint.
    pub fn empty(id: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            blocks: Vec::new(),
            accepts_input: false,
            columns: crate::GRID_COLUMNS,
        }
    }

    /// Its columns, kept within what a layout can have.
    pub fn grid_columns(&self) -> u32 {
        self.columns.clamp(crate::MIN_COLUMNS, crate::MAX_COLUMNS)
    }

    pub fn block(&self, id: &str) -> Option<&Block> {
        self.blocks.iter().find(|b| b.id == id)
    }

    /// The Tabs block a block is in, and the index of its tab.
    pub fn tab_of(&self, id: &str) -> Option<(&Block, usize)> {
        self.blocks.iter().find_map(|b| match &b.kind {
            BlockKind::Tabs(t) => t
                .tabs
                .iter()
                .position(|tab| tab.blocks.iter().any(|x| x == id))
                .map(|i| (b, i)),
            _ => None,
        })
    }

    /// May the blocks `a` and `b` take the same cells? A Tabs block and a block in one of its
    /// tabs do, and so do blocks in different tabs of the same Tabs block (one shows at a time).
    pub fn may_share(&self, a: &str, b: &str) -> bool {
        // a button and its other destinations are one box (#134), in the tab the button is in
        let (ma, mb) = (self.box_of(a), self.box_of(b));
        if a != b && ma == mb {
            return true;
        }
        let (a, b) = (ma, mb);
        match (self.tab_of(a), self.tab_of(b)) {
            (Some((pa, ta)), Some((pb, tb))) => pa.id == pb.id && ta != tb,
            (Some((p, _)), None) => p.id == b,
            (None, Some((p, _))) => p.id == a,
            (None, None) => false,
        }
    }
}

impl Layout {
    /// The ids of the blocks hidden while the dropdowns hold what `value_of` gives (by block id):
    /// a block whose condition does not hold, or whose dropdown is hidden itself.
    pub fn hidden(&self, value_of: impl Fn(&str) -> Option<String>) -> BTreeSet<String> {
        let mut hidden = BTreeSet::new();
        // a condition may name a block that has one too: settled in as many passes as blocks
        for _ in 0..=self.blocks.len() {
            let before = hidden.len();
            for b in self.blocks.iter().filter(|b| b.kind.can_be_hidden()) {
                let Some(w) = &b.shown_when else { continue };
                if hidden.contains(&w.block) || !w.holds(value_of(&w.block).as_deref()) {
                    hidden.insert(b.id.clone());
                }
            }
            if hidden.len() == before {
                break;
            }
        }
        hidden
    }

    /// The layout without the blocks in `hidden`: out of its tabs, and out of what its sharing
    /// buttons send, so nothing of them is checked, required or sent.
    pub fn without(&self, hidden: &BTreeSet<String>) -> Layout {
        if hidden.is_empty() {
            return self.clone();
        }
        let shown =
            |m: &InfoMapping| !matches!(&m.source, ValueSource::Block(id) if hidden.contains(id));
        let mut out = self.clone();
        out.blocks.retain(|b| !hidden.contains(&b.id));
        for b in &mut out.blocks {
            match &mut b.kind {
                BlockKind::Tabs(t) => {
                    for tab in &mut t.tabs {
                        tab.blocks.retain(|id| !hidden.contains(id));
                    }
                }
                BlockKind::SharingButton(s) => {
                    s.mappings.retain(shown);
                    s.required.retain(|id| !hidden.contains(id));
                    for d in &mut s.also {
                        d.mappings.retain(shown);
                    }
                }
                _ => {}
            }
        }
        out
    }
}

/// Joins a sharing button's id to the number of one of its other destinations: `send#1` is the
/// first of `send`'s `also` (#134). Block ids never hold it.
pub const DESTINATION: char = '#';

impl Layout {
    /// The block whose box `id` is drawn in: a sharing button's for one of its other
    /// destinations (`send#1`), the block itself for any other id (a `#` in a hand-written id
    /// names no button).
    fn box_of<'s>(&self, id: &'s str) -> &'s str {
        let main = main_button(id);
        let button = self
            .block(main)
            .is_some_and(|b| matches!(b.kind, BlockKind::SharingButton(_)));
        if button {
            main
        } else {
            id
        }
    }
}

/// The button a destination id belongs to (`send#1` → `send`); any other id as it is.
pub fn main_button(id: &str) -> &str {
    id.split(DESTINATION).next().unwrap_or(id)
}

impl Layout {
    /// The layout with each other destination of a sharing button as a button of its own,
    /// `send#1`, `send#2`… in the same box (#134). The window, the share and the checks read
    /// this, so a destination is checked, shown and sent like any button; the builder edits
    /// them on their button.
    pub fn with_destinations(&self) -> Layout {
        let mut out = self.clone();
        for block in &self.blocks {
            let BlockKind::SharingButton(b) = &block.kind else {
                continue;
            };
            for (n, d) in b.also.iter().enumerate() {
                out.blocks.push(Block {
                    id: format!("{}{DESTINATION}{}", block.id, n + 1),
                    rect: block.rect,
                    shown_when: None,
                    kind: BlockKind::SharingButton(SharingButton {
                        connection_id: d.connection_id.clone(),
                        mappings: d.mappings.clone(),
                        react: d.react,
                        also: Vec::new(),
                        ..b.clone()
                    }),
                });
            }
        }
        out
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Block {
    pub id: String,
    pub rect: Rect,
    /// Shown, filled in and sent only while a dropdown holds one of some values: a Components
    /// box for each Jira project (0.9.3). `None`: always.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shown_when: Option<ShownWhen>,
    #[serde(flatten)]
    pub kind: BlockKind,
}

/// When a block is shown: while the dropdown `block` holds one of `any_of`. For a path, its own
/// choice is the first step's (the project); the case of the letters does not matter.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShownWhen {
    pub block: String,
    pub any_of: Vec<String>,
}

impl ShownWhen {
    /// Does `value`, the dropdown's choice, show the block?
    pub fn holds(&self, value: Option<&str>) -> bool {
        let Some(v) = value.map(str::trim).filter(|v| !v.is_empty()) else {
            return false;
        };
        self.any_of.iter().any(|x| x.trim().eq_ignore_ascii_case(v))
    }

    /// Can `self` and `other` never both hold: the same dropdown, no value in common.
    pub fn excludes(&self, other: &ShownWhen) -> bool {
        self.block == other.block
            && !self.any_of.iter().any(|a| {
                other
                    .any_of
                    .iter()
                    .any(|b| a.trim().eq_ignore_ascii_case(b.trim()))
            })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum BlockKind {
    Text(TextBlock),
    Screenshot(ScreenshotBlock),
    /// The recording a video trigger made: played, trimmed, cropped and marked in the window.
    /// What is recorded (the screen or the window in focus) and which sounds go in is set here.
    Video(VideoBlock),
    SharingButton(SharingButton),
    Dropdown(DropdownBlock),
    Files(FilesBlock),
    /// Tags, like Jira's labels: a few words the capture starts with (from its values) and the
    /// person adds to or takes out of; sent in a field that takes several values.
    Tags(TagsBlock),
    /// A log viewer: shows a file of the window's Files blocks, line by line, with a filter.
    /// Nothing of it is sent.
    LogView(LogViewBlock),
    /// Tabs, like a binder: each tab holds blocks laid out inside the tabs block's area, and the
    /// window shows the blocks of one tab at a time. Nothing of the tabs themselves is sent; the
    /// blocks in them are sent as any other.
    Tabs(TabsBlock),
}

impl BlockKind {
    /// Can it be shown only for some choices (a text, a dropdown, tags, files, a log viewer)? A
    /// screenshot, a recording, tabs and a sharing button are always shown.
    pub fn can_be_hidden(&self) -> bool {
        matches!(
            self,
            BlockKind::Text(_)
                | BlockKind::Dropdown(_)
                | BlockKind::Tags(_)
                | BlockKind::Files(_)
                | BlockKind::LogView(_)
        )
    }
}

/// The fewest and the most tabs a Tabs block has.
pub const MIN_TABS: usize = 2;
pub const MAX_TABS: usize = 5;
/// The smallest a Tabs block is, in grid cells each way: room for its names and one block.
pub const MIN_TABS_SIZE: u32 = 2;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TabsBlock {
    /// The tabs, in the order they are shown; the first one is open when the window opens.
    pub tabs: Vec<Tab>,
    /// The side the names of the tabs are on.
    #[serde(default, skip_serializing_if = "TabSide::is_top")]
    pub side: TabSide,
}

impl Default for TabsBlock {
    fn default() -> Self {
        Self {
            tabs: vec![Tab::named("Tab 1"), Tab::named("Tab 2")],
            side: TabSide::Top,
        }
    }
}

/// One tab: its name, and the ids of the blocks it holds (each inside the Tabs block's area).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Tab {
    pub name: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub blocks: Vec<String>,
    /// Locked in the layout builder: its blocks stay where they are (not moved, resized or
    /// removed) and nothing is dropped in it, until it is unlocked. The window does not change.
    #[serde(default, skip_serializing_if = "is_false")]
    pub locked: bool,
}

impl Tab {
    pub fn named(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            blocks: Vec::new(),
            locked: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TabSide {
    #[default]
    Top,
    Right,
    Bottom,
    Left,
}

impl TabSide {
    fn is_top(&self) -> bool {
        *self == TabSide::Top
    }
}

/// The most tags one Tags block holds.
pub const MAX_TAGS: usize = 25;
/// The longest a tag may be, in characters.
pub const MAX_TAG_CHARS: usize = 100;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TagsBlock {
    #[serde(default)]
    pub title: String,
    /// The tags it starts with. Each may use `{{variables}}`: one whose values are not found is
    /// left out, and one that gives several values (`a, b`, or one per line) gives several tags.
    #[serde(default)]
    pub tags: Vec<String>,
    /// Offer the last five tags used in this block.
    #[serde(default = "yes", skip_serializing_if = "is_true")]
    pub remember: bool,
    /// Suggest the service's own list while typing (Jira's labels, a repository's labels).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub suggest: Option<TagList>,
}

/// A list of a connection that suggests tags.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TagList {
    pub connection_id: String,
    pub options_id: String,
}

impl TagsBlock {
    pub fn new(title: &str, tags: &[&str]) -> Self {
        Self {
            title: title.to_string(),
            tags: tags.iter().map(|t| t.to_string()).collect(),
            remember: true,
            suggest: None,
        }
    }
}

/// One tag as it is kept: trimmed, spaces made single, at most [`MAX_TAG_CHARS`] characters, no
/// control characters. `None` when nothing is left.
pub fn clean_tag(raw: &str) -> Option<String> {
    let words: Vec<&str> = raw
        .split(|c: char| c.is_whitespace() || c.is_control())
        .filter(|w| !w.is_empty())
        .collect();
    let tag: String = words.join(" ").chars().take(MAX_TAG_CHARS).collect();
    let tag = tag.trim().to_string();
    (!tag.is_empty()).then_some(tag)
}

/// The tags in a text: separated by commas or lines, cleaned, each once (case aside), at most
/// [`MAX_TAGS`]. The second value says how many were left out over the limit.
pub fn split_tags<'a>(texts: impl IntoIterator<Item = &'a str>) -> (Vec<String>, usize) {
    let mut out: Vec<String> = Vec::new();
    let mut over = 0;
    for text in texts {
        for part in text.split([',', '\n', ';']) {
            let Some(tag) = clean_tag(part) else { continue };
            if out.iter().any(|t| t.eq_ignore_ascii_case(&tag)) {
                continue;
            }
            if out.len() >= MAX_TAGS {
                over += 1;
            } else {
                out.push(tag);
            }
        }
    }
    (out, over)
}

/// What a log viewer shows.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct LogViewBlock {
    pub title: String,
    /// The filter it starts with (`error`); empty shows every line.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub filter: String,
    /// The times written in the files are UTC (Unreal Engine's logs, by default), not the
    /// computer's own time. A time that says its zone is read as it says.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub utc: bool,
    /// Start on the lines written during the recording (or around the capture).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub during: bool,
    /// How the lines write their time (`[YYYY-MM-DD HH:mm:ss]`), when no data rule says it for the
    /// file shown. Empty: the viewer finds the time by itself.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub time_format: String,
}

/// The screenshot, edited in the window with the tools the layout leaves on.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ScreenshotBlock {
    /// The editing tools the window does not offer for it (all are offered by default).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tools_off: Vec<EditTool>,
}

/// A tool of the window to change a screenshot or a recording, which a layout can turn off. The
/// marks (select, pen, square, circle, arrow, text) are the same on both; the others belong to
/// one of them. One that does not belong to the block is ignored.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EditTool {
    Select,
    Crop,
    Pen,
    Rect,
    Ellipse,
    Arrow,
    Text,
    /// Screenshot: pixelate a part.
    Hide,
    /// Screenshot: read the text of a part.
    Read,
    /// Recording: the keys pressed, over it.
    Keys,
    /// Recording: the time of each moment, over it.
    Clock,
    /// Recording: the crop follows the window as it was moved.
    Follow,
    /// Recording: take the picture on screen for the screenshot block.
    Screenshot,
}

/// What a video trigger records, set in the layout the trigger opens.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct VideoBlock {
    /// What is recorded.
    pub subject: VideoSubject,
    /// Which sounds go into the recording.
    pub audio: VideoAudio,
    /// With a screenshot block in the same layout: start it filled with the picture taken when
    /// the recording stopped. Off, it starts empty and the person takes one from the recording.
    pub screenshot_at_end: bool,
    /// Show the keys pressed during the recording over the clip, each when it was pressed
    /// ("Ctrl+S", "hello ⏎"). Reading the keyboard while recording costs a little, so it is off
    /// unless asked for. Wayland does not let a program see them.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub keys: bool,
    /// Start with the time of each moment shown over the clip (the person can hide it).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub clock: bool,
    /// The editing tools the window does not offer for it (all are offered by default).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tools_off: Vec<EditTool>,
}

/// What a recording shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VideoSubject {
    /// The whole screen.
    #[default]
    Screen,
    /// The window that has the focus when the recording starts, as it is placed and sized then.
    FocusedWindow,
}

/// Where one sound comes from.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AudioChoice {
    /// Not recorded.
    Off,
    /// The system's own choice: the sound the computer plays (for the desktop sound), or the
    /// default microphone.
    #[default]
    Default,
    /// One device, by the name the system gives it.
    Device(String),
}

/// Whose sound "the sound of the computer" is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DesktopSound {
    /// Everything the computer plays.
    #[default]
    Everything,
    /// Only the program that has the focus when the recording starts (Windows only for now).
    FocusedProgram,
}

/// The sounds that go into a recording: what the computer plays, and what a microphone hears.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct VideoAudio {
    /// The sound of the computer. On by default.
    pub desktop: AudioChoice,
    /// With the system's own choice for `desktop`: all of it, or one program's.
    pub desktop_from: DesktopSound,
    /// A microphone. Off by default.
    pub microphone: AudioChoice,
}

impl Default for VideoAudio {
    fn default() -> Self {
        Self {
            desktop: AudioChoice::Default,
            desktop_from: DesktopSound::Everything,
            microphone: AudioChoice::Off,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TitlePlacement {
    #[default]
    Above,
    Inside,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextRole {
    #[default]
    Plain,
    /// The text sent to an AI destination. A sharing button to an AI tool needs one.
    Prompt,
    /// The name of the zip saved locally (a share with no connection, or one that kept a copy).
    /// Only the first block with this role is used.
    ZipName,
    /// The name the screenshot is sent and kept under, its values filled in
    /// (`{capture.date}_{project.name}_Screenshot`); `.png` is added. Empty: `screenshot.png`.
    ScreenshotName,
    /// The same for the recording; `.mp4` is added. Empty: `recording.mp4`.
    RecordingName,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TextBlock {
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub placement: TitlePlacement,
    #[serde(default)]
    pub role: TextRole,
    /// Initial content; may use values (`{app.title}`, `{map}`, or `{{app.title}}`).
    #[serde(default)]
    pub default_text: String,
    /// Offer bold, italic, code, lists and the like above a plain text box, for the services that
    /// can show them. A block that is not plain text never has them.
    #[serde(default = "yes", skip_serializing_if = "is_true")]
    pub formatting: bool,
    /// The box is one line high, whatever the size of the block.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub one_line: bool,
}

/// Where a value for an info-type field comes from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum ValueSource {
    /// A text or dropdown block of this layout.
    Block(String),
    /// A data rule, by id.
    Rule(String),
    Fixed(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InfoMapping {
    /// Field name from the connection's info type.
    pub field: String,
    pub source: ValueSource,
    /// What it does to an issue that already exists (a share that updates one). `None`: what
    /// the service did before 0.7.1 (Jira, GitHub: the description becomes a comment).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub update: Option<UpdateMode>,
}

/// What a value does to an issue that already exists.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UpdateMode {
    /// Takes the place of what is there.
    Replace,
    /// Is added below what is there (a text).
    Append,
    /// Only its first line is added below what is there: the issue stays short.
    AppendLine,
    /// Is added to what is there (labels, components: each one once).
    Add,
    /// Adds 1 to the number there (or the number it holds): a count of times seen.
    Increment,
    /// Leaves the issue as it is.
    Skip,
    /// Fills the field only when the issue has nothing in it (#126).
    IfEmpty,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OnSuccess {
    #[default]
    CloseWindow,
    KeepOpen,
}

/// What happens to the ticked files when a button is pressed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FilesHow {
    /// Sent as files (attached, pasted, or zipped, as the destination does it).
    #[default]
    Attach,
    /// Text files that fit the size cap are written into the message; the rest are attached.
    /// Only a destination that takes a message (a Claude chat) can do this.
    Inline,
    /// The ticked files stay out of this button's share.
    None,
}

/// The size cap for files written into a message, in kilobytes, and the most it may be set to.
pub const DEFAULT_INLINE_KB: u32 = 64;
pub const MAX_INLINE_KB: u32 = 512;

fn yes() -> bool {
    true
}

fn default_inline_kb() -> u32 {
    DEFAULT_INLINE_KB
}

/// What one button sends beyond its text: the picture and the files. The prompt, the title and
/// the values are chosen by the button's own prompt block and field list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SendRules {
    #[serde(default = "yes")]
    pub screenshot: bool,
    #[serde(default)]
    pub files: FilesHow,
    /// With `files` set to inline: the most text, in kilobytes, written into the message.
    #[serde(default = "default_inline_kb")]
    pub inline_limit_kb: u32,
}

impl Default for SendRules {
    fn default() -> Self {
        Self {
            screenshot: true,
            files: FilesHow::Attach,
            inline_limit_kb: DEFAULT_INLINE_KB,
        }
    }
}

impl SendRules {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// The cap in bytes, kept inside what can be set.
    pub fn inline_limit_bytes(&self) -> usize {
        self.inline_limit_kb.clamp(1, MAX_INLINE_KB) as usize * 1024
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct SharingButton {
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub connection_id: Option<String>,
    /// For AI destinations: the text block (role Prompt) that holds the prompt.
    #[serde(default)]
    pub prompt_block_id: Option<String>,
    #[serde(default)]
    pub mappings: Vec<InfoMapping>,
    #[serde(default)]
    pub on_success: OnSuccess,
    /// Whether the picture and the files go with it. Absent from the file when untouched.
    #[serde(default, skip_serializing_if = "SendRules::is_default")]
    pub send: SendRules,
    /// Blocks that must be filled before it shares (a text written, a choice made, a tag, a
    /// file ticked, the picture there): the button waits until they are.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub required: Vec<String>,
    /// On an issue that already exists, also react to it: a vote (Jira), a 👍 (GitHub).
    #[serde(default, skip_serializing_if = "is_false")]
    pub react: bool,
    /// Open what was made (the ticket, the post) once it is sent (#137).
    #[serde(default, skip_serializing_if = "is_false")]
    pub open_link: bool,
    /// The other places the same press sends to, each with its own connection and fields
    /// (#134). The rest of the button (label, prompt, what is sent, what must be filled) is
    /// theirs too.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub also: Vec<Destination>,
}

/// Another place a sharing button sends to (#134).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Destination {
    #[serde(default)]
    pub connection_id: Option<String>,
    #[serde(default)]
    pub mappings: Vec<InfoMapping>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub react: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum DropdownSource {
    /// Options fetched from a web service through a connection.
    WebApi {
        connection_id: String,
        options_id: String,
    },
    /// Pinned and recent Claude chats, plus "New chat".
    ClaudeChats,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DropdownBlock {
    #[serde(default)]
    pub title: String,
    pub source: DropdownSource,
    /// Keep the last five choices at the top of the list and start on the last one used.
    #[serde(default = "yes", skip_serializing_if = "is_true")]
    pub remember: bool,
    /// The person may leave it empty, or type or paste something that is not in the list (a
    /// thread's link). With no list at all it is just a text box.
    #[serde(default, skip_serializing_if = "is_false")]
    pub optional: bool,
    /// The text block whose words narrow the list while it is shown, so a thread named like the
    /// title is found at once. Empty: no narrowing. With `deeper`, it narrows that second list.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub narrow_by: Option<String>,
    /// Go on after the choice: choose what is inside it (the threads of a Discord channel, the
    /// posts of a forum), and inside that (Jira: the project, its issue type, the parent, #136).
    /// One dropdown then holds the whole path to post in. Files from before 0.9.3 have one step,
    /// written on its own.
    #[serde(
        default,
        skip_serializing_if = "Vec::is_empty",
        deserialize_with = "one_or_many"
    )]
    pub deeper: Vec<Deeper>,
    /// The choice it starts on, picked from its list in the builder (#122); the person can change
    /// it in the window. When the block remembers its choices, the last one used comes first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub starts_on: Option<Choice>,
    /// Which of the narrower lists the service offers it lists (Jira's parents: `mine`, only
    /// the ones assigned to you, #140). Empty: the list as it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scope: Option<String>,
    /// The steps of its path one under the other; else side by side, on one line, as far as the
    /// block is wide enough (#145).
    #[serde(default, skip_serializing_if = "is_false")]
    pub stacked: bool,
}

/// One entry of a list, as it was offered: its value and the name shown for it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Choice {
    pub value: String,
    pub label: String,
}

/// A step of a dropdown's path after the first: a list of what is inside the choices before.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Deeper {
    /// The service's list, asked for as `<list>:<the choices before, between />` (`threads:123`,
    /// `parents:OOP/10001`).
    pub list: String,
    /// The field of the destination the choice fills. It is filled by itself: the button needs no
    /// mapping for it.
    pub field: String,
    /// Which of the narrower lists the service offers it lists (see [`DropdownBlock::scope`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scope: Option<String>,
}

impl Deeper {
    /// A step that lists `list` and fills `field`, as the service gives the list.
    pub fn new(list: &str, field: &str) -> Self {
        Self {
            list: list.into(),
            field: field.into(),
            scope: None,
        }
    }
}

/// The steps of a path: a list of them, or the one step a file from before 0.9.3 wrote.
fn one_or_many<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<Deeper>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Steps {
        Many(Vec<Deeper>),
        One(Deeper),
        None(()),
    }
    Ok(match Steps::deserialize(d)? {
        Steps::Many(v) => v,
        Steps::One(s) => vec![s],
        Steps::None(()) => Vec::new(),
    })
}

impl DropdownBlock {
    /// The fields the steps of its path fill by themselves, in order.
    pub fn step_fields(&self) -> impl Iterator<Item = &str> {
        self.deeper.iter().map(|s| s.field.as_str())
    }
}

impl DropdownBlock {
    /// A dropdown with the usual behaviour: remembers its choices, must be answered, shows all.
    pub fn new(title: &str, source: DropdownSource) -> Self {
        Self {
            title: title.to_string(),
            source,
            remember: true,
            optional: false,
            narrow_by: None,
            deeper: Vec::new(),
            starts_on: None,
            scope: None,
            stacked: false,
        }
    }
}

fn is_true(b: &bool) -> bool {
    *b
}

fn is_false(b: &bool) -> bool {
    !*b
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FilesBlock {
    #[serde(default)]
    pub title: String,
    /// Globs, relative to each folder looked in, listing the files to offer.
    #[serde(default)]
    pub include: Vec<String>,
    /// Globs of the files ticked by default.
    #[serde(default)]
    pub preselect: Vec<String>,
    /// Which folders to look in. The default is the project folder.
    #[serde(default)]
    pub look_in: LookIn,
}

/// A folder a Files block can look in, found from the program that had focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum LookFolder {
    /// The project folder worked out for the capture (see the brief): the default.
    #[serde(rename = "project")]
    Project,
    /// The folder the program file sits in.
    #[serde(rename = "program")]
    Program,
    /// One folder above the program's folder.
    #[serde(rename = "above_1")]
    Above1,
    #[serde(rename = "above_2")]
    Above2,
    #[serde(rename = "above_3")]
    Above3,
}

impl LookFolder {
    /// How many folders above the program's own folder, for the choices that count that way.
    pub fn levels_above_program(self) -> Option<usize> {
        match self {
            LookFolder::Project => None,
            LookFolder::Program => Some(0),
            LookFolder::Above1 => Some(1),
            LookFolder::Above2 => Some(2),
            LookFolder::Above3 => Some(3),
        }
    }
}

/// Where a Files block looks: some folders, and named subfolders inside each (such as `logs`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LookIn {
    /// Empty means the project folder, like the default.
    #[serde(default = "default_folders")]
    pub folders: Vec<LookFolder>,
    /// Folders inside each of the folders above, separated by commas (`logs, crash`); empty
    /// means the folder itself.
    #[serde(default)]
    pub subfolder: String,
}

fn default_folders() -> Vec<LookFolder> {
    vec![LookFolder::Project]
}

impl Default for LookIn {
    fn default() -> Self {
        Self {
            folders: default_folders(),
            subfolder: String::new(),
        }
    }
}

impl LookIn {
    /// The folders to look in, in a fixed order and without repeats; the project folder when
    /// none was chosen.
    pub fn folders(&self) -> Vec<LookFolder> {
        let mut out = self.folders.clone();
        out.sort();
        out.dedup();
        if out.is_empty() {
            out.push(LookFolder::Project);
        }
        out
    }

    /// The subfolders as clean relative paths with `/` separators, without repeats: empty when
    /// none is set, `Err` when one is not a plain relative folder (absolute, drive letter, `..`).
    pub fn clean_subfolders(&self) -> Result<Vec<String>, NotASubfolder> {
        let mut out: Vec<String> = Vec::new();
        for raw in self.subfolder.split(',') {
            if let Some(s) = clean_subfolder(raw)? {
                if !out.contains(&s) {
                    out.push(s);
                }
            }
        }
        Ok(out)
    }
}

/// The text is not a plain relative folder: it could point outside the folder it is joined to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotASubfolder;

/// `logs`, `\build\logs\` or `./logs` become `logs`, `build/logs`, `logs`. Anything that could
/// point outside the folder it is joined to is refused.
pub fn clean_subfolder(raw: &str) -> Result<Option<String>, NotASubfolder> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Ok(None);
    }
    if raw.contains('\0') || raw.contains(':') || raw.starts_with(['/', '\\']) {
        return Err(NotASubfolder);
    }
    let mut parts = Vec::new();
    for part in raw.split(['/', '\\']) {
        match part.trim() {
            "" | "." => {}
            ".." => return Err(NotASubfolder),
            p => parts.push(p.to_string()),
        }
    }
    if parts.is_empty() {
        Ok(None)
    } else {
        Ok(Some(parts.join("/")))
    }
}

#[cfg(test)]
mod tag_tests {
    use super::*;

    #[test]
    fn tags_are_split_cleaned_kept_once_and_at_most_twenty_five() {
        let (tags, over) = split_tags(["crash,  GPU  driver\nwindows;Crash", "", " , "]);
        assert_eq!(tags, ["crash", "GPU driver", "windows"]);
        assert_eq!(over, 0);
        let many: Vec<String> = (0..30).map(|n| format!("t{n}")).collect();
        let (tags, over) = split_tags(many.iter().map(String::as_str));
        assert_eq!(tags.len(), MAX_TAGS);
        assert_eq!(over, 5);
        assert_eq!(clean_tag(&"x".repeat(300)).unwrap().len(), MAX_TAG_CHARS);
        assert_eq!(clean_tag(" \t "), None);
    }

    #[test]
    fn a_tags_block_is_written_short_and_read_back() {
        let b = Block {
            id: "tags".into(),
            rect: Rect {
                x: 0,
                y: 0,
                w: 4,
                h: 1,
            },
            shown_when: None,
            kind: BlockKind::Tags(TagsBlock::new("Labels", &["{{rule.gpu}}", "crash"])),
        };
        let json = serde_json::to_value(&b).unwrap();
        assert_eq!(
            json,
            serde_json::json!({"id": "tags", "rect": {"x": 0, "y": 0, "w": 4, "h": 1}, "type": "tags", "title": "Labels", "tags": ["{{rule.gpu}}", "crash"]})
        );
        assert_eq!(serde_json::from_value::<Block>(json).unwrap(), b);
        let log: Block = serde_json::from_value(serde_json::json!({"id": "log", "rect": {"x": 0, "y": 0, "w": 4, "h": 3}, "type": "log_view"})).unwrap();
        assert_eq!(log.kind, BlockKind::LogView(LogViewBlock::default()));
    }
}

#[cfg(test)]
mod shown_tests {
    use super::*;

    fn at(id: &str, y: u32, kind: BlockKind, when: Option<(&str, &[&str])>) -> Block {
        Block {
            id: id.into(),
            rect: Rect {
                x: 0,
                y,
                w: 6,
                h: 1,
            },
            shown_when: when.map(|(block, any)| ShownWhen {
                block: block.into(),
                any_of: any.iter().map(|v| v.to_string()).collect(),
            }),
            kind,
        }
    }

    fn layout() -> Layout {
        let project =
            BlockKind::Dropdown(DropdownBlock::new("Project", DropdownSource::ClaudeChats));
        let tags = || BlockKind::Tags(TagsBlock::new("Components", &[]));
        let mut l = Layout::empty("l", "L");
        l.blocks = vec![
            at("p", 0, project.clone(), None),
            at("ctg", 1, tags(), Some(("p", &["CTG"]))),
            at("oop", 2, tags(), Some(("p", &["OOP", "KAN"]))),
            // shown with the OOP box only: hidden when it is
            at("area", 3, project, Some(("oop", &["Engine"]))),
            at(
                "send",
                4,
                BlockKind::SharingButton(SharingButton {
                    mappings: vec![
                        InfoMapping {
                            field: "components".into(),
                            source: ValueSource::Block("ctg".into()),
                            update: None,
                        },
                        InfoMapping {
                            field: "components".into(),
                            source: ValueSource::Block("oop".into()),
                            update: None,
                        },
                    ],
                    required: vec!["ctg".into(), "oop".into()],
                    ..Default::default()
                }),
                None,
            ),
        ];
        l
    }

    #[test]
    fn a_block_is_shown_only_for_its_choices_and_with_the_block_it_follows() {
        let l = layout();
        let of = |v: Option<&'static str>| {
            move |id: &str| (id == "p").then(|| v.map(String::from)).flatten()
        };
        let ids = |s: BTreeSet<String>| s.into_iter().collect::<Vec<_>>();
        assert_eq!(ids(l.hidden(of(Some("ctg")))), ["area", "oop"]);
        assert_eq!(ids(l.hidden(of(Some(" kan ")))), ["area", "ctg"]);
        // nothing picked: every block that waits for a choice is hidden
        assert_eq!(ids(l.hidden(of(None))), ["area", "ctg", "oop"]);
    }

    #[test]
    fn a_hidden_block_is_out_of_what_the_button_sends_and_requires() {
        let l = layout();
        let hidden: BTreeSet<String> = ["oop".to_string(), "area".to_string()].into();
        let shown = l.without(&hidden);
        assert!(shown.block("oop").is_none() && shown.block("ctg").is_some());
        let Some(BlockKind::SharingButton(b)) = shown.block("send").map(|b| &b.kind) else {
            panic!("no button");
        };
        assert_eq!(b.mappings.len(), 1);
        assert_eq!(b.mappings[0].source, ValueSource::Block("ctg".into()));
        assert_eq!(b.required, ["ctg"]);
        // a layout from before has no condition and loses nothing
        assert_eq!(l.without(&BTreeSet::new()), l);
    }

    #[test]
    fn the_condition_is_written_only_when_there_is_one() {
        let l = layout();
        let json = serde_json::to_string(&l).unwrap();
        assert!(
            json.contains(r#""shown_when":{"block":"p","any_of":["CTG"]}"#),
            "{json}"
        );
        assert_eq!(json.matches("shown_when").count(), 3);
        let back: Layout = serde_json::from_str(&json).unwrap();
        assert_eq!(back, l);
    }
}

#[cfg(test)]
mod serde_tests {
    use super::*;

    #[test]
    fn layout_round_trips_with_a_flat_block_shape() {
        let layout = Layout {
            accepts_input: false,
            columns: crate::GRID_COLUMNS,
            id: "bugs".into(),
            name: "Bug report".into(),
            blocks: vec![
                Block {
                    id: "shot".into(),
                    rect: Rect {
                        x: 0,
                        y: 0,
                        w: 8,
                        h: 6,
                    },
                    shown_when: None,
                    kind: BlockKind::Screenshot(Default::default()),
                },
                Block {
                    id: "prompt".into(),
                    rect: Rect {
                        x: 8,
                        y: 0,
                        w: 4,
                        h: 3,
                    },
                    shown_when: None,
                    kind: BlockKind::Text(TextBlock {
                        title: "Prompt".into(),
                        placement: TitlePlacement::Inside,
                        role: TextRole::Prompt,
                        default_text: "Look at {{app.title}}".into(),
                        formatting: true,
                        one_line: false,
                    }),
                },
                Block {
                    id: "send".into(),
                    rect: Rect {
                        x: 8,
                        y: 3,
                        w: 4,
                        h: 1,
                    },
                    shown_when: None,
                    kind: BlockKind::SharingButton(SharingButton {
                        label: "Send".into(),
                        connection_id: Some("claude".into()),
                        prompt_block_id: Some("prompt".into()),
                        mappings: vec![InfoMapping {
                            field: "summary".into(),
                            source: ValueSource::Rule("version".into()),
                            update: None,
                        }],
                        on_success: OnSuccess::KeepOpen,
                        send: Default::default(),
                        required: Vec::new(),
                        react: false,
                        ..Default::default()
                    }),
                },
                Block {
                    id: "chat".into(),
                    rect: Rect {
                        x: 8,
                        y: 4,
                        w: 4,
                        h: 1,
                    },
                    shown_when: None,
                    kind: BlockKind::Dropdown(DropdownBlock::new(
                        "Chat",
                        DropdownSource::ClaudeChats,
                    )),
                },
            ],
        };
        let json = serde_json::to_value(&layout).unwrap();
        // The builder reads `type` next to the block's own fields.
        assert_eq!(json["blocks"][0]["type"], "screenshot");
        assert_eq!(json["blocks"][1]["type"], "text");
        assert_eq!(json["blocks"][1]["role"], "prompt");
        assert_eq!(json["blocks"][2]["mappings"][0]["source"]["kind"], "rule");
        assert_eq!(json["blocks"][3]["source"]["type"], "claude_chats");
        let back: Layout = serde_json::from_value(json).unwrap();
        assert_eq!(back, layout);
    }

    #[test]
    fn a_video_block_is_written_and_read_as_type_video() {
        let block: Block = serde_json::from_str(
            r#"{"id": "clip", "type": "video", "rect": {"x":0,"y":0,"w":8,"h":8}}"#,
        )
        .unwrap();
        assert_eq!(block.kind, BlockKind::Video(VideoBlock::default()));
        assert_eq!(serde_json::to_value(&block).unwrap()["type"], "video");
    }

    #[test]
    fn an_old_video_block_records_the_screen_with_the_computer_sound_and_no_microphone() {
        let block: Block = serde_json::from_str(
            r#"{"id": "clip", "type": "video", "rect": {"x":0,"y":0,"w":8,"h":8}}"#,
        )
        .unwrap();
        let BlockKind::Video(v) = &block.kind else {
            panic!("not video");
        };
        assert_eq!(v.subject, VideoSubject::Screen);
        assert_eq!(v.audio.desktop, AudioChoice::Default);
        assert_eq!(v.audio.microphone, AudioChoice::Off);
    }

    #[test]
    fn what_a_video_block_records_is_written_with_plain_names() {
        let block = Block {
            id: "clip".into(),
            rect: Rect {
                x: 0,
                y: 0,
                w: 8,
                h: 8,
            },
            shown_when: None,
            kind: BlockKind::Video(VideoBlock {
                subject: VideoSubject::FocusedWindow,
                audio: VideoAudio {
                    desktop: AudioChoice::Off,
                    microphone: AudioChoice::Device("USB Mic".into()),
                    ..VideoAudio::default()
                },
                screenshot_at_end: true,
                keys: true,
                clock: true,
                tools_off: vec![EditTool::Keys, EditTool::Select],
            }),
        };
        let json = serde_json::to_value(&block).unwrap();
        assert_eq!(json["keys"], true);
        assert_eq!(json["tools_off"], serde_json::json!(["keys", "select"]));
        assert_eq!(json["clock"], true);
        assert_eq!(json["type"], "video");
        assert_eq!(json["subject"], "focused_window");
        assert_eq!(json["screenshot_at_end"], true);
        assert_eq!(json["audio"]["desktop"], "off");
        assert_eq!(
            json["audio"]["microphone"],
            serde_json::json!({"device": "USB Mic"})
        );
        assert_eq!(serde_json::from_value::<Block>(json).unwrap(), block);
        // each part may be left out of a file: it then takes its default
        let partial: Block = serde_json::from_str(
            r#"{"id":"c","type":"video","rect":{"x":0,"y":0,"w":8,"h":8},"audio":{"microphone":"default"}}"#,
        )
        .unwrap();
        let BlockKind::Video(v) = &partial.kind else {
            panic!("not video");
        };
        assert_eq!(v.audio.desktop, AudioChoice::Default);
        assert_eq!(v.audio.microphone, AudioChoice::Default);
        assert_eq!(v.subject, VideoSubject::Screen);
        assert!(v.tools_off.is_empty());
        // a screenshot of a file from before 0.9.4 offers every tool; one turned off is kept
        let old: Block = serde_json::from_str(
            r#"{"id":"s","type":"screenshot","rect":{"x":0,"y":0,"w":4,"h":4}}"#,
        )
        .unwrap();
        assert_eq!(old.kind, BlockKind::Screenshot(ScreenshotBlock::default()));
        assert_eq!(serde_json::to_value(&old).unwrap().get("tools_off"), None);
        let off: Block = serde_json::from_str(
            r#"{"id":"s","type":"screenshot","rect":{"x":0,"y":0,"w":4,"h":4},"tools_off":["hide","read"]}"#,
        )
        .unwrap();
        assert_eq!(
            off.kind,
            BlockKind::Screenshot(ScreenshotBlock {
                tools_off: vec![EditTool::Hide, EditTool::Read]
            })
        );
        // a file from before "whose sound" was asked is the sound of the whole computer
        assert_eq!(v.audio.desktop_from, DesktopSound::Everything);
        // and one program's sound is written with a plain name
        let one = VideoAudio {
            desktop_from: DesktopSound::FocusedProgram,
            ..VideoAudio::default()
        };
        let json = serde_json::to_value(&one).unwrap();
        assert_eq!(json["desktop_from"], "focused_program");
        assert_eq!(serde_json::from_value::<VideoAudio>(json).unwrap(), one);
    }

    #[test]
    fn a_dropdown_that_goes_deeper_is_written_with_its_steps_and_old_files_still_open() {
        let step = Deeper::new;
        let mut d = DropdownBlock::new(
            "Where",
            DropdownSource::WebApi {
                connection_id: "j".into(),
                options_id: "projects".into(),
            },
        );
        d.deeper = vec![step("issue_types", "issuetype"), step("parents", "parent")];
        let json = serde_json::to_value(&d).unwrap();
        assert_eq!(
            json["deeper"],
            serde_json::json!([{"list": "issue_types", "field": "issuetype"}, {"list": "parents", "field": "parent"}])
        );
        assert_eq!(serde_json::from_value::<DropdownBlock>(json).unwrap(), d);
        assert_eq!(d.step_fields().collect::<Vec<_>>(), ["issuetype", "parent"]);
        // before 0.9.3 a path had one step more at most, written on its own
        let one: DropdownBlock = serde_json::from_str(
            r#"{"title":"Where to post","source":{"type":"web_api","connection_id":"d","options_id":"channels"},"deeper":{"list":"threads","field":"thread"}}"#,
        )
        .unwrap();
        assert_eq!(one.deeper, vec![step("threads", "thread")]);
        // a dropdown saved before has no step, and a plain one writes nothing for it
        let old: DropdownBlock = serde_json::from_str(
            r#"{"title":"Channel","source":{"type":"web_api","connection_id":"d","options_id":"channels"},"deeper":null}"#,
        )
        .unwrap();
        assert!(old.deeper.is_empty());
        assert!(serde_json::to_value(&old).unwrap().get("deeper").is_none());
    }

    #[test]
    fn a_files_block_without_look_in_looks_in_the_project_folder() {
        let text = r#"{"id": "f", "type": "files", "rect": {"x":0,"y":0,"w":6,"h":2}, "include": ["*.log"]}"#;
        let block: Block = serde_json::from_str(text).unwrap();
        let BlockKind::Files(f) = &block.kind else {
            panic!("not files");
        };
        assert_eq!(f.look_in, LookIn::default());
        assert_eq!(f.look_in.folders(), vec![LookFolder::Project]);
        assert_eq!(f.look_in.clean_subfolders(), Ok(vec![]));
    }

    #[test]
    fn several_subfolders_are_separated_by_commas() {
        let look = |s: &str| LookIn {
            folders: vec![LookFolder::Project],
            subfolder: s.into(),
        };
        assert_eq!(
            look(" logs , saved\\crash, logs,, ").clean_subfolders(),
            Ok(vec!["logs".to_string(), "saved/crash".to_string()])
        );
        assert_eq!(
            look("logs, ../secrets").clean_subfolders(),
            Err(NotASubfolder)
        );
    }

    #[test]
    fn look_in_is_written_with_plain_names() {
        let look = LookIn {
            folders: vec![LookFolder::Above2, LookFolder::Program, LookFolder::Above2],
            subfolder: "logs".into(),
        };
        let json = serde_json::to_value(&look).unwrap();
        assert_eq!(
            json["folders"],
            serde_json::json!(["above_2", "program", "above_2"])
        );
        let back: LookIn = serde_json::from_value(json).unwrap();
        assert_eq!(back, look);
        // Sorted, without repeats.
        assert_eq!(
            look.folders(),
            vec![LookFolder::Program, LookFolder::Above2]
        );
        // Nothing chosen means the project folder.
        let none = LookIn {
            folders: vec![],
            subfolder: String::new(),
        };
        assert_eq!(none.folders(), vec![LookFolder::Project]);
        assert_eq!(LookFolder::Above3.levels_above_program(), Some(3));
        assert_eq!(LookFolder::Project.levels_above_program(), None);
    }

    #[test]
    fn subfolders_are_plain_relative_folders() {
        let ok = |s: &str| clean_subfolder(s);
        assert_eq!(ok(""), Ok(None));
        assert_eq!(ok("  "), Ok(None));
        assert_eq!(ok("logs"), Ok(Some("logs".into())));
        assert_eq!(ok("./logs/"), Ok(Some("logs".into())));
        assert_eq!(ok("build\\logs"), Ok(Some("build/logs".into())));
        assert_eq!(ok("a//b"), Ok(Some("a/b".into())));
        for bad in [
            "..",
            "../x",
            "a/../b",
            "/etc",
            "\\\\server\\share",
            "C:\\x",
            "a:b",
            "x\0y",
        ] {
            assert_eq!(ok(bad), Err(NotASubfolder), "{bad:?}");
        }
    }

    #[test]
    fn the_zip_name_role_is_written_in_snake_case() {
        let text =
            r#"{"id": "z", "type": "text", "rect": {"x":0,"y":0,"w":6,"h":1}, "role": "zip_name"}"#;
        let block: Block = serde_json::from_str(text).unwrap();
        match &block.kind {
            BlockKind::Text(t) => assert_eq!(t.role, TextRole::ZipName),
            other => panic!("unexpected {other:?}"),
        }
        assert_eq!(serde_json::to_value(&block).unwrap()["role"], "zip_name");
    }

    #[test]
    fn hand_written_minimal_blocks_load_with_defaults() {
        let text = r#"{
            "blocks": [
              {"id": "t", "type": "text", "rect": {"x":0,"y":0,"w":6,"h":2}},
              {"id": "b", "type": "sharing_button", "rect": {"x":6,"y":0,"w":6,"h":1}},
              {"id": "f", "type": "files", "rect": {"x":0,"y":2,"w":12,"h":3}, "include": ["*.log"]}
            ]
        }"#;
        let layout: Layout = serde_json::from_str(text).unwrap();
        assert_eq!(layout.blocks.len(), 3);
        match &layout.blocks[0].kind {
            BlockKind::Text(t) => {
                assert_eq!(t.role, TextRole::Plain);
                assert_eq!(t.placement, TitlePlacement::Above);
            }
            other => panic!("unexpected {other:?}"),
        }
        match &layout.blocks[1].kind {
            BlockKind::SharingButton(s) => assert!(s.connection_id.is_none()),
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn an_unknown_block_type_is_an_error_not_a_silent_drop() {
        let text = r#"{"blocks":[{"id":"x","type":"hologram","rect":{"x":0,"y":0,"w":1,"h":1}}]}"#;
        assert!(serde_json::from_str::<Layout>(text).is_err());
    }
    #[test]
    fn a_text_block_offers_formatting_unless_it_is_switched_off() {
        let plain: TextBlock = serde_json::from_str(r#"{"title": "Note"}"#).unwrap();
        assert!(plain.formatting);
        // the default is not written, so older files stay as they were
        assert!(!serde_json::to_string(&plain)
            .unwrap()
            .contains("formatting"));
        let off: TextBlock =
            serde_json::from_str(r#"{"title": "Note", "formatting": false}"#).unwrap();
        assert!(!off.formatting);
        assert!(serde_json::to_string(&off)
            .unwrap()
            .contains("\"formatting\":false"));
    }
}

#[cfg(test)]
mod share_tests {
    use super::*;

    #[test]
    fn a_button_in_a_tab_shares_its_cells_with_its_other_destinations_only() {
        let layout: Layout = serde_json::from_value(serde_json::json!({
            "id": "l", "name": "L",
            "blocks": [
                {"id": "capture", "type": "tabs", "rect": {"x": 0, "y": 0, "w": 6, "h": 4},
                 "tabs": [{"name": "A", "blocks": ["send"]}, {"name": "B", "blocks": ["note"]}]},
                {"id": "send", "type": "sharing_button", "rect": {"x": 0, "y": 1, "w": 2, "h": 1},
                 "connection_id": "jira", "label": "Send", "also": [{"connection_id": "slack"}]},
                {"id": "note", "type": "text", "rect": {"x": 0, "y": 1, "w": 2, "h": 1}, "title": "Note"},
                {"id": "a#2", "type": "text", "rect": {"x": 4, "y": 5, "w": 1, "h": 1}, "title": "A"},
                {"id": "a", "type": "text", "rect": {"x": 4, "y": 5, "w": 1, "h": 1}, "title": "A"}
            ]
        }))
        .unwrap();
        let all = layout.with_destinations();
        assert!(all.may_share("send", "send#1"));
        assert!(all.may_share("capture", "send#1"));
        assert!(all.may_share("note", "send#1"));
        // a `#` in a block of another kind names no button
        assert!(!all.may_share("a", "a#2"));
    }
}

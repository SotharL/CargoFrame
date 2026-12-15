//! Starting points for the layout builder: a ready-made window for each kind of destination,
//! and one for saving a capture on this computer when there is no connection.
//!
//! A template is never a file the person edits. It is built on request, shown in the builder
//! as an unsaved layout, and saving it writes a copy under a name of the person's choosing, so
//! the template itself is always there as it was. It is built for one connection: the
//! dropdowns that fetch lists and the sharing button name it.

use crate::model::{
    Block, BlockKind, Deeper, DropdownBlock, DropdownSource, FilesBlock, InfoMapping, Layout,
    LogViewBlock, OnSuccess, Rect, SharingButton, Tab, TabSide, TabsBlock, TagList, TagsBlock,
    TextBlock, TextRole, TitlePlacement, UpdateMode, ValueSource, VideoBlock, VideoSubject,
};
use crate::validate::ConnectionKind;
use cargoframe_i18n::{msg, t};

/// What the person sees in the list of starting points.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TemplateInfo {
    /// Stable name used to ask for the template.
    pub key: &'static str,
    pub name: &'static str,
    /// One sentence on what the window is for.
    pub description: &'static str,
    /// The kind of connection it is built for; `None` for the one that saves locally.
    pub service: Option<ConnectionKind>,
}

pub const TEMPLATES: [TemplateInfo; 27] = [
    TemplateInfo {
        key: "local-capture",
        name: msg!("Save a capture locally"),
        description: msg!("The screenshot, a note and the files you tick, saved as a zip in your folder for saved zips. A Logs tab beside the screenshot reads the logs. No account needed."),
        service: None,
    },
    TemplateInfo {
        key: "local-video",
        name: msg!("Save a recording locally"),
        description: msg!("The recording of the window in focus, the screenshot taken from it, a note and the files you tick, saved as a zip in your folder for saved zips. A shortcut that opens it records the window in focus. No account needed."),
        service: None,
    },
    TemplateInfo {
        key: "jira-ticket",
        name: msg!("Jira ticket"),
        description: msg!("Creates a ticket assigned to you (or to whoever you pick), or updates the one you pick in Ticket to update: the summary and the assignee stay, the description goes below the one there and the labels are added. An optional comment goes with either. The screenshot and the ticked files are attached, and a Logs tab beside the screenshot reads the logs."),
        service: Some(ConnectionKind::Jira),
    },
    TemplateInfo {
        key: "jira-video",
        name: msg!("Jira ticket with recording"),
        description: msg!("Like the Jira ticket, with the recording of the window in focus attached; tabs hold the recording (with the time of each moment over it), the screenshot taken from it and the logs, starting on the lines written while it recorded. A shortcut that opens it records the window in focus."),
        service: Some(ConnectionKind::Jira),
    },
    TemplateInfo {
        key: "github-issue",
        name: msg!("GitHub issue"),
        description: msg!("Opens an issue in a repository, or updates the one you pick in Issue to update: the title stays, the description goes below the one there and the labels are added. An optional comment goes with either. The screenshot and the ticked files are shown in it, and a Logs tab beside the screenshot reads the logs."),
        service: Some(ConnectionKind::Github),
    },
    TemplateInfo {
        key: "github-video",
        name: msg!("GitHub issue with recording"),
        description: msg!("Like the GitHub issue, with the recording of the window in focus linked from it beside the screenshot taken from it; tabs hold the recording, the screenshot and the logs. A shortcut that opens it records the window in focus."),
        service: Some(ConnectionKind::Github),
    },
    TemplateInfo {
        key: "cargoframe-report",
        name: msg!("CargoFrame bug report"),
        description: msg!("Debug mode: a GitHub issue about CargoFrame itself, from a capture of one of its windows. The title starts with where it was (window, page, tab, section), the description says what was in focus, and the layout on screen, the data rules, the settings and the end of the log are attached."),
        service: Some(ConnectionKind::Github),
    },
    TemplateInfo {
        key: "google-drive",
        name: msg!("Google Drive upload"),
        description: msg!("Upload the screenshot and a zip of the ticked files to a Drive folder you pick. A Logs tab beside the screenshot reads the logs."),
        service: Some(ConnectionKind::Google),
    },
    TemplateInfo {
        key: "google-drive-video",
        name: msg!("Google Drive upload of a recording"),
        description: msg!("Upload the recording of the window in focus, the screenshot taken from it and a zip of the ticked files to a Drive folder you pick. A shortcut that opens it records the window in focus."),
        service: Some(ConnectionKind::Google),
    },
    TemplateInfo {
        key: "google-sheet",
        name: msg!("Google Sheet row"),
        description: msg!("Add a row to a spreadsheet: the date, two columns you fill, and links to the uploads."),
        service: Some(ConnectionKind::Google),
    },
    TemplateInfo {
        key: "reddit-post",
        name: msg!("Reddit post"),
        description: msg!("Post the screenshot to a subreddit you follow, with a title and text."),
        service: Some(ConnectionKind::Reddit),
    },
    TemplateInfo {
        key: "claude-ask",
        name: msg!("Ask Claude about a capture"),
        description: msg!("Write a prompt, choose a new or existing chat, and hand the screenshot and prompt to Claude. A Logs tab beside the screenshot reads the logs, to copy lines into the prompt."),
        service: Some(ConnectionKind::Claude),
    },
    TemplateInfo {
        key: "notion-page",
        name: msg!("Notion page"),
        description: msg!("Adds a page to a Notion database (a bug tracker, a list of reports): its title, tags, the text, the screenshot and the ticked files, with the computer's details folded under Environment. A Logs tab beside the screenshot reads the logs."),
        service: Some(ConnectionKind::Notion),
    },
    TemplateInfo {
        key: "notion-video",
        name: msg!("Notion page with a recording"),
        description: msg!("Like the Notion page, with the recording of the window in focus shown in it (20 MB at most); tabs hold the recording, the screenshot taken from it and the logs. A shortcut that opens it records the window in focus."),
        service: Some(ConnectionKind::Notion),
    },
    TemplateInfo {
        key: "slack-message",
        name: msg!("Slack message"),
        description: msg!("Post a message with the screenshot and a zip of the ticked files into a channel the app is in, or reply in a thread. A Logs tab beside the screenshot reads the logs."),
        service: Some(ConnectionKind::Slack),
    },
    TemplateInfo {
        key: "slack-video",
        name: msg!("Slack message with a recording"),
        description: msg!("Post a message with the recording of the window in focus and a zip of the ticked files into a channel the app is in, or reply in a thread; tabs hold the recording (with the time of each moment over it), the screenshot taken from it and the logs, starting on the lines written while it recorded. A shortcut that opens it records the window in focus."),
        service: Some(ConnectionKind::Slack),
    },
    TemplateInfo {
        key: "discord-message",
        name: msg!("Discord message"),
        description: msg!("Post a message with the screenshot and a zip of the ticked files into a channel, or start a post in a forum. Nobody is pinged. A Logs tab beside the screenshot reads the logs."),
        service: Some(ConnectionKind::Discord),
    },
    TemplateInfo {
        key: "discord-video",
        name: msg!("Discord message with a recording"),
        description: msg!("Post a message with the recording of the window in focus and a zip of the ticked files into a channel, or start a post in a forum, within the server's upload limit; tabs hold the recording, the screenshot taken from it and the logs. A shortcut that opens it records the window in focus."),
        service: Some(ConnectionKind::Discord),
    },
    TemplateInfo {
        key: "teams-message",
        name: msg!("Teams message"),
        description: msg!("Post a message with the screenshot inside it into a chat, a channel or a channel thread, as you."),
        service: Some(ConnectionKind::Teams),
    },
    TemplateInfo {
        key: "teams-video",
        name: msg!("Teams message with a recording"),
        description: msg!("Post a message with the recording of the window in focus and a zip of the ticked files: in a channel they go in its Files and are attached, in a chat they go in your OneDrive and are linked. Tabs hold the recording, the screenshot taken from it (shown in the message) and the logs. A shortcut that opens it records the window in focus."),
        service: Some(ConnectionKind::Teams),
    },
    TemplateInfo {
        key: "x-post",
        name: msg!("X post"),
        description: msg!("Post the screenshot to your X account with a short text (280 characters), hashtags and a description of the picture."),
        service: Some(ConnectionKind::X),
    },
    TemplateInfo {
        key: "x-video",
        name: msg!("X post with a recording"),
        description: msg!("Post the recording of the window in focus to your X account as the post's video, with a short text (280 characters) and hashtags. A shortcut that opens it records the window in focus."),
        service: Some(ConnectionKind::X),
    },
    TemplateInfo {
        key: "bluesky-post",
        name: msg!("Bluesky post"),
        description: msg!("Post the screenshot to your Bluesky account with a short text (300 characters), hashtags and a description of the picture."),
        service: Some(ConnectionKind::Bluesky),
    },
    TemplateInfo {
        key: "bluesky-video",
        name: msg!("Bluesky post with a recording"),
        description: msg!("Post the recording of the window in focus to your Bluesky account as the post's video, with a short text (300 characters), hashtags and a description. A shortcut that opens it records the window in focus."),
        service: Some(ConnectionKind::Bluesky),
    },
    TemplateInfo {
        key: "instagram-post",
        name: msg!("Instagram post"),
        description: msg!("Post the screenshot to your Instagram professional account with a caption and hashtags."),
        service: Some(ConnectionKind::Instagram),
    },
    TemplateInfo {
        key: "instagram-video",
        name: msg!("Instagram reel of a recording"),
        description: msg!("Post the recording of the window in focus to your Instagram professional account as a reel, with a caption and hashtags; it is put on your picture server first. A shortcut that opens it records the window in focus."),
        service: Some(ConnectionKind::Instagram),
    },
    TemplateInfo {
        key: "custom-post",
        name: msg!("Custom API post"),
        description: msg!("A title and a message with the screenshot and files, sent through the request you described."),
        service: Some(ConnectionKind::CustomApi),
    },
];

pub fn info(key: &str) -> Option<&'static TemplateInfo> {
    TEMPLATES.iter().find(|t| t.key == key)
}

fn rect(x: u32, y: u32, w: u32, h: u32) -> Rect {
    Rect { x, y, w, h }
}

fn block(id: &str, r: Rect, kind: BlockKind) -> Block {
    Block {
        id: id.to_string(),
        rect: r,
        shown_when: None,
        kind,
    }
}

fn text(title: &str, role: TextRole, default_text: &str) -> BlockKind {
    BlockKind::Text(TextBlock {
        title: t(title).to_string(),
        placement: TitlePlacement::Above,
        role,
        default_text: t(default_text).to_string(),
        formatting: true,
        one_line: false,
    })
}

/// A text whose default is built here (from translated parts) rather than one message.
fn text_of(title: &str, default_text: String) -> BlockKind {
    BlockKind::Text(TextBlock {
        title: t(title).to_string(),
        placement: TitlePlacement::Above,
        role: TextRole::Plain,
        default_text,
        formatting: true,
        one_line: false,
    })
}

/// A text of one line: a title, a link. Services do not format those.
fn line(title: &str, default_text: &str) -> BlockKind {
    BlockKind::Text(TextBlock {
        title: t(title).to_string(),
        placement: TitlePlacement::Above,
        role: TextRole::Plain,
        default_text: t(default_text).to_string(),
        formatting: false,
        one_line: true,
    })
}

/// Hashtags added at the end of a post (X, Bluesky, Instagram).
fn hashtags() -> BlockKind {
    BlockKind::Tags(TagsBlock::new(t("Hashtags"), &[]))
}

fn files(title: &str) -> BlockKind {
    BlockKind::Files(FilesBlock {
        title: t(title).to_string(),
        include: vec!["*.log".to_string(), "*.txt".to_string()],
        preselect: Vec::new(),
        look_in: Default::default(),
    })
}

/// The left of a window with much to fill in: a Tabs block, `h` rows high, holding the capture
/// and the logs, one at a time and each at full size. A recording's window has the recording, the
/// screenshot taken when it ends (or from it), and the logs; a picture's, the picture and the
/// logs. The logs are the files to send and a log viewer to read them, to copy lines from.
fn capture_tabs(h: u32, video: bool, files_title: &str) -> Vec<Block> {
    let whole = rect(0, 0, 7, h);
    let tab = |name: &str, ids: &[&str]| Tab {
        name: t(name).into(),
        blocks: ids.iter().map(|id| id.to_string()).collect(),
        locked: false,
    };
    let mut tabs = Vec::new();
    let mut blocks = Vec::new();
    if video {
        tabs.push(tab(msg!("Recording"), &["clip"]));
        blocks.push(block(
            "clip",
            whole,
            BlockKind::Video(VideoBlock {
                // the window in focus, whose program the capture's values come from
                subject: VideoSubject::FocusedWindow,
                screenshot_at_end: true,
                // the time of each moment, to match the lines of the logs
                clock: true,
                ..Default::default()
            }),
        ));
    }
    tabs.push(tab(msg!("Screenshot"), &["shot"]));
    blocks.push(block(
        "shot",
        whole,
        BlockKind::Screenshot(Default::default()),
    ));
    tabs.push(tab(msg!("Logs"), &["files", "log"]));
    blocks.push(block("files", rect(0, 0, 7, 3), files(files_title)));
    blocks.push(block(
        "log",
        rect(0, 3, 7, h - 3),
        BlockKind::LogView(LogViewBlock {
            title: t("Log").into(),
            // a recording's window starts on the lines written while it recorded
            during: video,
            ..Default::default()
        }),
    ));
    blocks.insert(
        0,
        block(
            "capture",
            whole,
            BlockKind::Tabs(TabsBlock {
                tabs,
                side: TabSide::Top,
            }),
        ),
    );
    blocks
}

fn web_list(title: &str, connection_id: &str, options_id: &str) -> BlockKind {
    BlockKind::Dropdown(DropdownBlock::new(
        t(title),
        DropdownSource::WebApi {
            connection_id: connection_id.to_string(),
            options_id: options_id.to_string(),
        },
    ))
}

/// One dropdown for a whole path of several steps: a list, then each `(list, field)` inside the
/// choices before, each filling its field by itself. `narrow_by` narrows the last step's list.
fn path(
    title: &str,
    connection_id: &str,
    options_id: &str,
    steps: &[(&str, &str)],
    narrow_by: Option<&str>,
) -> BlockKind {
    let BlockKind::Dropdown(mut d) = web_list(title, connection_id, options_id) else {
        unreachable!("web_list makes a dropdown")
    };
    d.narrow_by = narrow_by.map(String::from);
    d.deeper = steps
        .iter()
        .map(|(list, field)| Deeper::new(list, field))
        .collect();
    BlockKind::Dropdown(d)
}

/// Tags that suggest the connection's list as they are typed.
fn tags(title: &str, connection_id: &str, options_id: &str) -> BlockKind {
    BlockKind::Tags(TagsBlock {
        suggest: Some(TagList {
            connection_id: connection_id.to_string(),
            options_id: options_id.to_string(),
        }),
        ..TagsBlock::new(t(title), &[])
    })
}

fn from_block(field: &str, block_id: &str) -> InfoMapping {
    InfoMapping {
        field: field.to_string(),
        source: ValueSource::Block(block_id.to_string()),
        update: None,
    }
}

/// A list from the connection that may stay empty (an issue to update: none picked makes a new one).
fn optional_list(title: &str, connection_id: &str, list: &str) -> BlockKind {
    match web_list(title, connection_id, list) {
        BlockKind::Dropdown(mut d) => {
            d.optional = true;
            BlockKind::Dropdown(d)
        }
        other => other,
    }
}

/// A mapping that says what it does to an issue that is there.
fn updating(field: &str, block_id: &str, how: UpdateMode) -> InfoMapping {
    InfoMapping {
        update: Some(how),
        ..from_block(field, block_id)
    }
}

/// The sharing button of `button`, with the blocks that must be filled before sharing.
fn requiring(mut b: Block, required: &[&str]) -> Block {
    if let BlockKind::SharingButton(s) = &mut b.kind {
        s.required = required.iter().map(|r| r.to_string()).collect();
    }
    b
}

fn button(
    r: Rect,
    label: &str,
    connection_id: Option<&str>,
    prompt_block_id: Option<&str>,
    mappings: Vec<InfoMapping>,
) -> Block {
    block(
        "send",
        r,
        BlockKind::SharingButton(SharingButton {
            label: t(label).to_string(),
            connection_id: connection_id.map(String::from),
            prompt_block_id: prompt_block_id.map(String::from),
            mappings,
            on_success: OnSuccess::CloseWindow,
            send: Default::default(),
            required: Vec::new(),
            react: false,
            ..Default::default()
        }),
    )
}

/// What the person sees of the program in the first text boxes.
const WHERE: &str = "{app.title}";
/// Written with formatting: the templates that use it send it where formatting is shown.
const SEEN_IN: &str =
    msg!("Seen in `{app.exe}` **({project.name})** on *{capture.date}* at *{capture.time}*.");

/// Where it was seen and on what computer, one line each, for Jira's Environment field: a line
/// whose value is not found is left out (a page only when a browser was in focus).
fn environment() -> String {
    [
        (msg!("Program"), "{app.exe}"),
        (msg!("Program version"), "{app.version}"),
        (msg!("Window"), "{app.window}"),
        (msg!("Project"), "{project.name}"),
        (msg!("Page"), "{app.url}"),
        (msg!("Seen at"), "{capture.datetime}"),
        (msg!("System"), "{system.os}"),
        (msg!("Language"), "{system.language}"),
        (msg!("Processor"), "{system.cpu}"),
        (msg!("Memory"), "{system.ram}"),
        (msg!("Graphics"), "{system.gpu}"),
        (msg!("Graphics driver"), "{system.gpu_driver}"),
        (msg!("Screens"), "{system.screens}"),
    ]
    .iter()
    .map(|(label, value)| format!("{}: {value}", t(label)))
    .collect::<Vec<_>>()
    .join("\n")
}

/// Where it was seen, and the page as a link when one was shown (the line goes when not): what
/// every message and report starts with.
fn seen() -> String {
    format!("{}\n{}: {{app.link}}", t(SEEN_IN), t("Page"))
}

/// The default text of a report where pictures show inside the text (Jira, GitHub, the connector
/// packs' issue trackers): where it was seen, what a developer asks first (steps, expected,
/// actual: 0.9.4), then a table that shows the recording beside the screenshot, or the
/// screenshot.
fn report(video: bool) -> String {
    let table = if video {
        format!(
            "| {} | {} |\n| --- | --- |\n| {{capture.recording}} | {{capture.screenshot}} |",
            t("Recording"),
            t("Screenshot")
        )
    } else {
        format!(
            "| {} |\n| --- |\n| {{capture.screenshot}} |",
            t("Screenshot")
        )
    };
    format!(
        "{}\n\n**{}**\n1. \n\n**{}**\n\n\n**{}**\n\n\n{table}",
        seen(),
        t("Steps to reproduce"),
        t("Expected"),
        t("Actual")
    )
}

/// Build the template `key` as a layout, for the connection `connection_id`. Templates made for
/// a service need one (`None` gives no template); the one that saves locally takes none. The
/// layout has no id: the caller chooses it when the person saves a copy.
pub fn build(key: &str, connection_id: Option<&str>) -> Option<Layout> {
    let tpl = info(key)?;
    // A template for a recording is the one for a picture with the picture block swapped for a
    // video block, so the two cannot drift apart.
    let (key, is_video) = match key {
        "local-video" => ("local-capture", true),
        "jira-video" => ("jira-ticket", true),
        "github-video" => ("github-issue", true),
        "notion-video" => ("notion-page", true),
        // the GitHub issue, with its title, description and labels made from what was on screen
        "cargoframe-report" => ("github-issue", false),
        "google-drive-video" => ("google-drive", true),
        "slack-video" => ("slack-message", true),
        "discord-video" => ("discord-message", true),
        "teams-video" => ("teams-message", true),
        "x-video" => ("x-post", true),
        "bluesky-video" => ("bluesky-post", true),
        "instagram-video" => ("instagram-post", true),
        other => (other, false),
    };
    let c = match (
        tpl.service,
        connection_id.map(str::trim).filter(|c| !c.is_empty()),
    ) {
        (Some(_), None) => return None,
        (Some(_), Some(c)) => Some(c),
        (None, _) => None,
    };
    let shot = |h| {
        block(
            "shot",
            rect(0, 0, 7, h),
            BlockKind::Screenshot(Default::default()),
        )
    };
    // a post's picture, or its recording beside the screenshot taken from it
    let post_media = |h: u32| -> Vec<Block> {
        if !is_video {
            return vec![shot(h)];
        }
        let whole = rect(0, 0, 7, h);
        let tab = |name: &str, id: &str| Tab {
            name: t(name).into(),
            blocks: vec![id.to_string()],
            locked: false,
        };
        vec![
            block(
                "capture",
                whole,
                BlockKind::Tabs(TabsBlock {
                    tabs: vec![
                        tab(msg!("Recording"), "clip"),
                        tab(msg!("Screenshot"), "shot"),
                    ],
                    side: TabSide::Top,
                }),
            ),
            block(
                "clip",
                whole,
                BlockKind::Video(VideoBlock {
                    subject: VideoSubject::FocusedWindow,
                    screenshot_at_end: true,
                    ..Default::default()
                }),
            ),
            block("shot", whole, BlockKind::Screenshot(Default::default())),
        ]
    };
    let blocks = match (key, c) {
        ("local-capture", _) => [
            capture_tabs(8, is_video, msg!("Files to keep")),
            vec![
                block(
                    "note",
                    rect(7, 0, 5, 7),
                    text(msg!("Note"), TextRole::Plain, SEEN_IN),
                ),
                button(
                    rect(7, 7, 5, 1),
                    msg!("Save locally"),
                    None,
                    None,
                    vec![from_block("note", "note")],
                ),
            ],
        ]
        .concat(),
        // In the order Jira asks: one dropdown for the path (the project, its issue type, the
        // parent the new ticket goes under, #136), then what is in the project (its tickets to
        // update, who can be assigned there), each list waiting for the project.
        ("jira-ticket", Some(c)) => [
            capture_tabs(13, is_video, msg!("Attach files")),
            vec![
                // the path on one line, its steps side by side (#145)
                block(
                    "project",
                    rect(7, 0, 5, 1),
                    path(
                        msg!("Project"),
                        c,
                        "projects",
                        &[("issue_types", "issuetype"), ("parents", "parent")],
                        None,
                    ),
                ),
                block(
                    "issue",
                    rect(7, 1, 5, 1),
                    optional_list(msg!("Ticket to update"), c, "recent_issues"),
                ),
                block("assignee", rect(7, 2, 3, 1), {
                    // you, unless someone else is picked: a new ticket starts on "Me" each time
                    match web_list(msg!("Assignee"), c, "assignable_users") {
                        BlockKind::Dropdown(mut d) => {
                            d.remember = false;
                            BlockKind::Dropdown(d)
                        }
                        other => other,
                    }
                }),
                block(
                    "priority",
                    rect(10, 2, 2, 1),
                    optional_list(msg!("Priority"), c, "priorities"),
                ),
                // the team and the components most projects ask for (0.9.4), each waiting for
                // the project; a project that has none leaves them out of the ticket
                block("team", rect(7, 3, 2, 1), optional_list(msg!("Team"), c, "teams")),
                block(
                    "components",
                    rect(9, 3, 3, 1),
                    tags(msg!("Components"), c, "components"),
                ),
                block("summary", rect(7, 4, 5, 1), line(msg!("Summary"), WHERE)),
                block(
                    "description",
                    rect(7, 5, 5, 4),
                    text_of(msg!("Description"), report(is_video)),
                ),
                block(
                    "labels",
                    rect(7, 9, 5, 1),
                    tags(msg!("Labels"), c, "labels"),
                ),
                block(
                    "comment",
                    rect(7, 10, 5, 2),
                    text(msg!("Comment (optional)"), TextRole::Plain, ""),
                ),
                requiring(
                    button(
                        rect(7, 12, 5, 1),
                        msg!("Send to Jira"),
                        Some(c),
                        None,
                        vec![
                            from_block("issue", "issue"),
                            from_block("project", "project"),
                            // an update keeps who the ticket is assigned to, and its priority
                            updating("assignee", "assignee", UpdateMode::Skip),
                            updating("priority", "priority", UpdateMode::Skip),
                            updating("team", "team", UpdateMode::Skip),
                            updating("components", "components", UpdateMode::Add),
                            updating("summary", "summary", UpdateMode::Skip),
                            updating("description", "description", UpdateMode::Append),
                            updating("labels", "labels", UpdateMode::Add),
                            from_block("comment", "comment"),
                            // the computer and the program, in Jira's own Environment field
                            InfoMapping {
                                field: "environment".into(),
                                source: ValueSource::Fixed(environment()),
                                update: Some(UpdateMode::Skip),
                            },
                        ],
                    ),
                    &["summary"],
                ),
            ],
        ]
        .concat(),
        ("github-issue", Some(c)) => [
            capture_tabs(10, is_video, msg!("Attach files")),
            vec![
                block(
                    "issue",
                    rect(7, 0, 5, 1),
                    optional_list(msg!("Issue to update"), c, "recent_issues"),
                ),
                block("title", rect(7, 1, 5, 1), line(msg!("Title"), WHERE)),
                block(
                    "labels",
                    rect(7, 2, 5, 1),
                    tags(msg!("Labels"), c, "labels"),
                ),
                // who takes it, and when it is due (0.9.4)
                block(
                    "assignees",
                    rect(7, 3, 3, 1),
                    tags(msg!("Assignees"), c, "assignees"),
                ),
                block(
                    "milestone",
                    rect(10, 3, 2, 1),
                    optional_list(msg!("Milestone"), c, "milestones"),
                ),
                block(
                    "description",
                    rect(7, 4, 5, 3),
                    text_of(msg!("Description"), report(is_video)),
                ),
                block(
                    "comment",
                    rect(7, 7, 5, 2),
                    text(msg!("Comment (optional)"), TextRole::Plain, ""),
                ),
                requiring(
                    button(
                        rect(7, 9, 5, 1),
                        msg!("Send to GitHub"),
                        Some(c),
                        None,
                        vec![
                            from_block("issue", "issue"),
                            updating("title", "title", UpdateMode::Skip),
                            updating("labels", "labels", UpdateMode::Add),
                            updating("assignees", "assignees", UpdateMode::Add),
                            updating("milestone", "milestone", UpdateMode::Skip),
                            updating("body", "description", UpdateMode::Append),
                            from_block("comment", "comment"),
                        ],
                    ),
                    &["title"],
                ),
            ],
        ]
        .concat(),
        ("google-drive", Some(c)) => [
            capture_tabs(7, is_video, msg!("Files to upload")),
            vec![
                block(
                    "folder",
                    rect(7, 0, 5, 1),
                    web_list(msg!("Drive folder"), c, "folders"),
                ),
                button(
                    rect(7, 1, 5, 1),
                    msg!("Upload to Drive"),
                    Some(c),
                    None,
                    vec![from_block("folder", "folder")],
                ),
            ],
        ]
        .concat(),
        ("google-sheet", Some(c)) => vec![
            shot(7),
            block(
                "spreadsheet",
                rect(7, 0, 5, 1),
                line(msg!("Spreadsheet (id or link)"), ""),
            ),
            block("sheet", rect(7, 1, 5, 1), line(msg!("Sheet tab"), "Sheet1")),
            block(
                "what",
                rect(7, 2, 5, 3),
                text(msg!("What happened"), TextRole::Plain, WHERE),
            ),
            block(
                "project",
                rect(7, 5, 5, 1),
                line(msg!("Project"), "{project.name}"),
            ),
            button(
                rect(7, 6, 5, 1),
                msg!("Add row"),
                Some(c),
                None,
                vec![
                    from_block("spreadsheet", "spreadsheet"),
                    from_block("sheet", "sheet"),
                    from_block("col1", "what"),
                    from_block("col2", "project"),
                    // in what, and on what (0.9.4): a sheet sorts and filters on them; the row
                    // already starts with the date
                    InfoMapping {
                        field: "col3".into(),
                        source: ValueSource::Fixed("{app.exe} {app.version}".into()),
                        update: None,
                    },
                    InfoMapping {
                        field: "col4".into(),
                        source: ValueSource::Fixed("{system.os}".into()),
                        update: None,
                    },
                ],
            ),
        ],
        ("reddit-post", Some(c)) => vec![
            shot(8),
            block(
                "subreddit",
                rect(7, 0, 5, 1),
                web_list(msg!("Subreddit"), c, "subscribed"),
            ),
            block("title", rect(7, 1, 5, 1), line(msg!("Title"), WHERE)),
            // the flair many subreddits ask for, from the subreddit's own list (0.9.4)
            block("flair", rect(7, 2, 5, 1), optional_list(msg!("Flair"), c, "flairs")),
            block(
                "body",
                rect(7, 3, 5, 4),
                text(msg!("Text"), TextRole::Plain, ""),
            ),
            button(
                rect(7, 7, 5, 1),
                msg!("Post"),
                Some(c),
                None,
                vec![
                    from_block("subreddit", "subreddit"),
                    from_block("title", "title"),
                    from_block("flair_id", "flair"),
                    from_block("text", "body"),
                ],
            ),
        ],
        ("x-post", Some(c)) => [
            post_media(8),
            vec![
                block(
                    "text",
                    rect(7, 0, 5, 4),
                    text(msg!("Post (280 characters)"), TextRole::Plain, WHERE),
                ),
                block("hashtags", rect(7, 4, 5, 1), hashtags()),
                block(
                    "alt",
                    rect(7, 5, 5, 2),
                    text(
                        msg!("Picture description"),
                        TextRole::Plain,
                        msg!("A screenshot of {app.title}"),
                    ),
                ),
                button(
                    rect(7, 7, 5, 1),
                    msg!("Post to X"),
                    Some(c),
                    None,
                    vec![
                        from_block("text", "text"),
                        from_block("hashtags", "hashtags"),
                        from_block("alt", "alt"),
                    ],
                ),
            ],
        ]
        .concat(),
        ("bluesky-post", Some(c)) => [
            post_media(8),
            vec![
                block(
                    "text",
                    rect(7, 0, 5, 4),
                    text(msg!("Post (300 characters)"), TextRole::Plain, WHERE),
                ),
                block("hashtags", rect(7, 4, 5, 1), hashtags()),
                block(
                    "alt",
                    rect(7, 5, 5, 2),
                    text(
                        msg!("Picture description"),
                        TextRole::Plain,
                        msg!("A screenshot of {app.title}"),
                    ),
                ),
                button(
                    rect(7, 7, 5, 1),
                    msg!("Post to Bluesky"),
                    Some(c),
                    None,
                    vec![
                        from_block("text", "text"),
                        from_block("hashtags", "hashtags"),
                        from_block("alt", "alt"),
                    ],
                ),
            ],
        ]
        .concat(),
        ("instagram-post", Some(c)) => [
            post_media(8),
            vec![
                block(
                    "caption",
                    rect(7, 0, 5, 6),
                    text(msg!("Caption"), TextRole::Plain, WHERE),
                ),
                block("hashtags", rect(7, 6, 5, 1), hashtags()),
                button(
                    rect(7, 7, 5, 1),
                    msg!("Post to Instagram"),
                    Some(c),
                    None,
                    vec![
                        from_block("caption", "caption"),
                        from_block("hashtags", "hashtags"),
                    ],
                ),
            ],
        ]
        .concat(),
        ("claude-ask", Some(c)) => [
            capture_tabs(9, is_video, msg!("Files to mention")),
            vec![
                block(
                    "chat",
                    rect(7, 0, 5, 1),
                    BlockKind::Dropdown(DropdownBlock::new(t("Chat"), DropdownSource::ClaudeChats)),
                ),
                block(
                    "prompt",
                    rect(7, 1, 5, 7),
                    text(
                        msg!("Prompt"),
                        TextRole::Prompt,
                        msg!("What is wrong in {app.title}? The screenshot shows it. It is {app.exe} on {system.os}."),
                    ),
                ),
                button(
                    rect(7, 8, 5, 1),
                    msg!("Ask Claude"),
                    Some(c),
                    Some("prompt"),
                    vec![from_block("chat", "chat")],
                ),
            ],
        ]
        .concat(),
        // the path first (the database), then what goes in the page
        ("notion-page", Some(c)) => [
            capture_tabs(10, is_video, msg!("Attach files")),
            vec![
                block(
                    "database",
                    rect(7, 0, 5, 1),
                    web_list(msg!("Database"), c, "databases"),
                ),
                block("title", rect(7, 1, 5, 1), line(msg!("Title"), WHERE)),
                block("tags", rect(7, 2, 5, 1), tags(msg!("Tags"), c, "tags")),
                block(
                    "body",
                    rect(7, 3, 5, 6),
                    text_of(msg!("Text"), seen()),
                ),
                requiring(
                    button(
                        rect(7, 9, 5, 1),
                        msg!("Add to Notion"),
                        Some(c),
                        None,
                        vec![
                            from_block("database", "database"),
                            from_block("title", "title"),
                            from_block("tags", "tags"),
                            from_block("body", "body"),
                            InfoMapping {
                                field: "environment".into(),
                                source: ValueSource::Fixed(environment()),
                                update: None,
                            },
                        ],
                    ),
                    &["title"],
                ),
            ],
        ]
        .concat(),
        ("slack-message", Some(c)) => [
            capture_tabs(10, is_video, msg!("Attach files")),
            vec![
                block(
                    "channel",
                    rect(7, 0, 5, 1),
                    web_list(msg!("Channel"), c, "channels"),
                ),
                block(
                    "message",
                    rect(7, 1, 5, 7),
                    text_of(msg!("Message"), seen()),
                ),
                block(
                    "thread",
                    rect(7, 8, 5, 1),
                    line(msg!("Reply in a thread (message link, optional)"), ""),
                ),
                button(
                    rect(7, 9, 5, 1),
                    msg!("Post to Slack"),
                    Some(c),
                    Some("message"),
                    vec![
                        from_block("channel", "channel"),
                        from_block("thread", "thread"),
                    ],
                ),
            ],
        ]
        .concat(),
        ("discord-message", Some(c)) => [
            capture_tabs(10, is_video, msg!("Attach files")),
            // The whole path in one dropdown: the channel, then (when there is one to choose) the
            // thread or forum post inside it. The title narrows the second list.
            vec![
                block(
                    "channel",
                    rect(7, 0, 5, 2),
                    path(
                        msg!("Where to post"),
                        c,
                        "channels",
                        &[("threads", "thread")],
                        Some("title"),
                    ),
                ),
                block(
                    "title",
                    rect(7, 2, 5, 1),
                    line(msg!("Title (a forum post's name)"), WHERE),
                ),
                block(
                    "message",
                    rect(7, 3, 5, 6),
                    text_of(msg!("Message"), seen()),
                ),
                button(
                    rect(7, 9, 5, 1),
                    msg!("Post to Discord"),
                    Some(c),
                    Some("message"),
                    vec![
                        from_block("channel", "channel"),
                        from_block("title", "title"),
                    ],
                ),
            ],
        ]
        .concat(),
        ("teams-message", Some(c)) => [
            if is_video {
                capture_tabs(8, true, msg!("Attach files"))
            } else {
                vec![shot(8)]
            },
            vec![
                block(
                    "target",
                    rect(7, 0, 5, 1),
                    web_list(msg!("Chat or channel"), c, "targets"),
                ),
                block(
                    "title",
                    rect(7, 1, 5, 1),
                    line(msg!("Headline (optional)"), ""),
                ),
                block(
                    "message",
                    rect(7, 2, 5, 4),
                    text_of(msg!("Message"), seen()),
                ),
                block(
                    "thread",
                    rect(7, 6, 5, 1),
                    line(
                        msg!("Reply in a channel thread (message link, optional)"),
                        "",
                    ),
                ),
                button(
                    rect(7, 7, 5, 1),
                    msg!("Post to Teams"),
                    Some(c),
                    Some("message"),
                    vec![
                        from_block("target", "target"),
                        from_block("title", "title"),
                        from_block("thread", "thread"),
                    ],
                ),
            ],
        ]
        .concat(),
        ("custom-post", Some(c)) => vec![
            shot(8),
            block("title", rect(7, 0, 5, 1), line(msg!("Title"), WHERE)),
            block(
                "message",
                rect(7, 1, 5, 4),
                text_of(msg!("Message"), seen()),
            ),
            block("files", rect(7, 5, 5, 3), files(msg!("Attach files"))),
            button(
                rect(7, 8, 5, 1),
                msg!("Send"),
                Some(c),
                Some("message"),
                vec![from_block("title", "title")],
            ),
        ],
        _ => return None,
    };
    let blocks = if tpl.key == "cargoframe-report" {
        blocks.into_iter().map(debug_report).collect()
    } else {
        blocks
    };
    Some(Layout {
        accepts_input: false,
        columns: crate::GRID_COLUMNS,
        id: String::new(),
        name: t(tpl.name).to_string(),
        blocks,
    })
}

/// A downloaded connector's template, as its pack describes it: the blocks on the right, top to
/// bottom, each filling one field of the service.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PackTemplate {
    /// The layout's name.
    pub name: String,
    /// The sharing button's label ("Send to GitLab").
    pub button: String,
    pub blocks: Vec<PackBlock>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PackBlock {
    /// The service field it fills; also the block's id.
    pub field: String,
    /// `list`, `optional_list`, `tags`, `line`, `text`, `report`, `seen`, `environment`.
    pub kind: String,
    /// Already in the language in use.
    pub label: String,
    /// The connection's list a `list`, `optional_list` or `tags` block offers.
    pub list: String,
    /// The text a `line` or `text` starts with (values like `{app.title}` are filled in).
    pub default_text: String,
    /// What it does to an item that is already there (`append`, `add`, `skip`...).
    pub mode: Option<UpdateMode>,
    pub rows: u32,
    /// The share waits until it has a value.
    pub required: bool,
}

/// Build a downloaded connector's template for the connection `connection_id`: the capture and
/// the logs on the left (the recording too, with `video`), the pack's blocks on the right, and
/// a sharing button that maps each block to its field.
pub fn from_pack(tpl: &PackTemplate, connection_id: &str, video: bool) -> Layout {
    let c = connection_id;
    let mut right = Vec::new();
    let mut mappings = Vec::new();
    let mut required = Vec::new();
    let mut y = 0;
    for b in &tpl.blocks {
        let rows = match (b.rows, b.kind.as_str()) {
            (0, "report" | "seen") => 3,
            (0, "text" | "environment") => 2,
            (0, _) => 1,
            (n, _) => n.min(6),
        };
        let kind = match b.kind.as_str() {
            "list" => web_list(&b.label, c, &b.list),
            "optional_list" => optional_list(&b.label, c, &b.list),
            "tags" if b.list.is_empty() => BlockKind::Tags(TagsBlock::new(&b.label, &[])),
            "tags" => tags(&b.label, c, &b.list),
            "report" => text_of(&b.label, report(video)),
            // where it was seen, for a service that cannot show pictures in its text
            "seen" => text_of(
                &b.label,
                format!("{}\n{}: {{app.link}}", t(SEEN_IN), t("Page")),
            ),
            "environment" => text_of(&b.label, environment()),
            "text" => BlockKind::Text(TextBlock {
                title: b.label.clone(),
                placement: TitlePlacement::Above,
                role: TextRole::Plain,
                default_text: b.default_text.clone(),
                formatting: true,
                one_line: false,
            }),
            _ => BlockKind::Text(TextBlock {
                title: b.label.clone(),
                placement: TitlePlacement::Above,
                role: TextRole::Plain,
                default_text: b.default_text.clone(),
                formatting: false,
                one_line: true,
            }),
        };
        right.push(block(&b.field, rect(7, y, 5, rows), kind));
        mappings.push(match b.mode {
            Some(m) => updating(&b.field, &b.field, m),
            None => from_block(&b.field, &b.field),
        });
        if b.required {
            required.push(b.field.as_str());
        }
        y += rows;
    }
    let h = (y + 1).max(7);
    right.push(requiring(
        button(rect(7, y, 5, 1), &tpl.button, Some(c), None, mappings),
        &required,
    ));
    let mut blocks = capture_tabs(h, video, msg!("Attach files"));
    blocks.extend(right);
    Layout {
        accepts_input: false,
        columns: crate::GRID_COLUMNS,
        id: String::new(),
        name: tpl.name.clone(),
        blocks,
    }
}

/// The CargoFrame bug report (debug mode): the GitHub issue's title starts with where it was,
/// as CargoFrame's issues are titled; its description says what was on screen and on which
/// computer; its labels start with what it is about.
fn debug_report(mut b: Block) -> Block {
    match (b.id.as_str(), &mut b.kind) {
        ("title", BlockKind::Text(tb)) => tb.default_text = "{cargoframe.where} - ".into(),
        ("description", BlockKind::Text(tb)) => {
            // what a developer asks first, filled in; then the two lines the person writes
            let rows: [(&str, &str); 12] = [
                (msg!("Where"), "{cargoframe.where}"),
                (msg!("In focus"), "{cargoframe.focus}"),
                (msg!("Layout"), "{cargoframe.layout}"),
                (msg!("Block"), "{cargoframe.block}"),
                (msg!("Guide"), "{cargoframe.guide}"),
                (msg!("Data rules"), "{cargoframe.rules}"),
                (msg!("System"), "{system.os}"),
                (msg!("Processor"), "{system.cpu}"),
                (msg!("Memory"), "{system.ram}"),
                (msg!("Graphics"), "{system.gpu}"),
                (msg!("Graphics driver"), "{system.gpu_driver}"),
                (msg!("Screens"), "{system.screens}"),
            ];
            let table: String = rows
                .iter()
                .map(|(label, value)| format!("| {} | {value} |\n", t(label)))
                .collect();
            tb.default_text = format!(
                "{}\n\n**{}**\n\n**{}**\n\n| {} |\n| --- |\n| {{capture.screenshot}} |\n\n\
                 **CargoFrame {{cargoframe.version}}**\n\n| {} | {} |\n| --- | --- |\n{table}",
                t(SEEN_IN),
                t("What happened:"),
                t("What was expected:"),
                t("Screenshot"),
                t("Detail"),
                t("Value"),
            )
        }
        ("labels", BlockKind::Tags(tags)) => {
            // the version too, so the issues of a release are found together
            tags.tags = vec![
                "bug".into(),
                "{app.exe}".into(),
                "{cargoframe.page}".into(),
                "{cargoframe.version}".into(),
            ];
        }
        _ => {}
    }
    b
}

#[cfg(test)]
mod pack_tests {
    use super::*;
    use crate::validate::{validate, ConnectionInfo, ConnectionKind, ConnectionState, Registry};
    use crate::Capabilities;

    struct One;
    impl Registry for One {
        fn connection(&self, id: &str) -> Option<ConnectionInfo> {
            (id == "gl").then(|| ConnectionInfo {
                kind: ConnectionKind::Pack,
                state: ConnectionState::Connected,
                capabilities: Capabilities::for_kind(ConnectionKind::Github, false),
            })
        }
        fn rule_exists(&self, _id: &str) -> bool {
            false
        }
        fn is_known_variable(&self, _name: &str) -> bool {
            true
        }
    }

    #[test]
    fn a_pack_template_is_a_valid_layout_for_its_connection() {
        let tpl = PackTemplate {
            name: "GitLab issue".into(),
            button: "Send to GitLab".into(),
            blocks: vec![
                PackBlock {
                    field: "project".into(),
                    kind: "list".into(),
                    label: "Project".into(),
                    list: "projects".into(),
                    required: true,
                    ..Default::default()
                },
                PackBlock {
                    field: "issue".into(),
                    kind: "optional_list".into(),
                    label: "Issue".into(),
                    list: "issues".into(),
                    ..Default::default()
                },
                PackBlock {
                    field: "title".into(),
                    kind: "line".into(),
                    label: "Title".into(),
                    default_text: "{app.title}".into(),
                    mode: Some(UpdateMode::Skip),
                    required: true,
                    ..Default::default()
                },
                PackBlock {
                    field: "labels".into(),
                    kind: "tags".into(),
                    label: "Labels".into(),
                    list: "labels".into(),
                    mode: Some(UpdateMode::Add),
                    ..Default::default()
                },
                PackBlock {
                    field: "description".into(),
                    kind: "report".into(),
                    label: "Description".into(),
                    mode: Some(UpdateMode::Append),
                    ..Default::default()
                },
            ],
        };
        for video in [false, true] {
            let l = from_pack(&tpl, "gl", video);
            let problems = validate(&l, &One);
            assert!(
                problems
                    .iter()
                    .all(|p| p.severity != crate::validate::Severity::Error),
                "{problems:?}"
            );
            let send = l.blocks.iter().find(|b| b.id == "send").unwrap();
            assert_eq!(send.rect.y, 7);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::validate::{
        sharing_mode, sharing_state, validate, Code, ConnectionInfo, ConnectionState, Registry,
        SharingMode, SharingState,
    };
    use std::collections::BTreeSet;

    struct One(ConnectionKind, ConnectionState);
    impl Registry for One {
        fn connection(&self, id: &str) -> Option<ConnectionInfo> {
            (id == "c").then_some(ConnectionInfo {
                // A Custom API carries what its request describes: this one describes everything.
                capabilities: if self.0 == ConnectionKind::CustomApi {
                    crate::capabilities::Capabilities::custom(crate::capabilities::CustomShape {
                        has_body: true,
                        screenshot_field: true,
                        files_field: true,
                        has_lists: true,
                    })
                } else {
                    crate::capabilities::Capabilities::for_kind(self.0, true)
                },
                ..ConnectionInfo::new(self.0, self.1)
            })
        }
        fn rule_exists(&self, _: &str) -> bool {
            false
        }
        fn is_known_variable(&self, name: &str) -> bool {
            [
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
            ]
            .contains(&name)
                // the computer's details, and debug mode's values (the app knows each one)
                || name.starts_with("system.")
                || name.starts_with("cargoframe.")
        }
    }

    #[test]
    fn keys_are_unique_and_every_kind_of_destination_has_a_starting_point() {
        let keys: BTreeSet<_> = TEMPLATES.iter().map(|t| t.key).collect();
        assert_eq!(keys.len(), TEMPLATES.len());
        for kind in [
            ConnectionKind::Jira,
            ConnectionKind::Google,
            ConnectionKind::Reddit,
            ConnectionKind::Claude,
            ConnectionKind::Slack,
            ConnectionKind::Discord,
            ConnectionKind::Teams,
            ConnectionKind::CustomApi,
            ConnectionKind::X,
            ConnectionKind::Bluesky,
            ConnectionKind::Instagram,
            ConnectionKind::Github,
        ] {
            assert!(
                TEMPLATES.iter().any(|t| t.service == Some(kind)),
                "{kind:?} has no template"
            );
        }
        assert!(TEMPLATES.iter().any(|t| t.service.is_none()));
    }

    #[test]
    fn every_service_template_is_clean_for_a_signed_in_connection_and_ready_to_send() {
        for t in TEMPLATES.iter().filter(|t| t.service.is_some()) {
            let kind = t.service.unwrap();
            let reg = One(kind, ConnectionState::Connected);
            let l = build(t.key, Some("c")).unwrap_or_else(|| panic!("{} did not build", t.key));
            assert_eq!(l.name, t.name);
            assert!(!l.blocks.is_empty());
            let issues = validate(&l, &reg);
            assert!(issues.is_empty(), "{}: {issues:?}", t.key);
            assert_eq!(
                sharing_mode(&l, "send", &reg),
                SharingMode::Send,
                "{}",
                t.key
            );
            assert_eq!(
                sharing_state(&l, "send", &reg),
                SharingState::Ready,
                "{}",
                t.key
            );
            // A picture, or a recording (with the screenshot taken from it when the template
            // has tabs), one sharing button, and the button is named for the connection.
            let count = |video: bool| {
                l.blocks
                    .iter()
                    .filter(|b| match b.kind {
                        BlockKind::Video(_) => video,
                        BlockKind::Screenshot(_) => !video,
                        _ => false,
                    })
                    .count()
            };
            let tabbed = l
                .blocks
                .iter()
                .any(|b| matches!(b.kind, BlockKind::Tabs(_)));
            let (videos, pictures) = (count(true), count(false));
            match (t.key.ends_with("-video"), tabbed) {
                (true, true) => assert_eq!((videos, pictures), (1, 1), "{}", t.key),
                (true, false) => panic!("{}: a recording without its screenshot", t.key),
                (false, _) => assert_eq!((videos, pictures), (0, 1), "{}", t.key),
            }
            let BlockKind::SharingButton(b) = &l.block("send").unwrap().kind else {
                panic!("{}: no button", t.key);
            };
            assert_eq!(b.connection_id.as_deref(), Some("c"));
            // Every dropdown that fetches a list asks the same connection.
            for blk in &l.blocks {
                if let BlockKind::Dropdown(DropdownBlock {
                    source: DropdownSource::WebApi { connection_id, .. },
                    ..
                }) = &blk.kind
                {
                    assert_eq!(connection_id, "c", "{}", t.key);
                }
            }
        }
    }

    #[test]
    fn a_template_for_a_recording_records_the_window_in_focus_beside_its_screenshot() {
        for t in TEMPLATES.iter().filter(|t| t.key.ends_with("-video")) {
            let l = build(t.key, Some("c")).unwrap();
            let Some(BlockKind::Video(v)) = l.block("clip").map(|b| &b.kind) else {
                panic!("{}: no recording", t.key)
            };
            assert_eq!(v.subject, VideoSubject::FocusedWindow, "{}", t.key);
            assert!(v.screenshot_at_end, "{}", t.key);
            assert!(l.block("shot").is_some(), "{}: no screenshot", t.key);
            // the connection takes a video
            if let Some(kind) = t.service {
                let caps = crate::capabilities::Capabilities::for_kind(kind, true);
                assert_ne!(
                    caps.video.support,
                    crate::capabilities::Support::No,
                    "{}",
                    t.key
                );
            }
        }
    }

    #[test]
    fn a_report_shows_the_recording_and_the_screenshot_in_a_table_and_says_where_it_was_seen() {
        let default =
            |key: &str, id: &str| match &build(key, Some("c")).unwrap().block(id).unwrap().kind {
                BlockKind::Text(tb) => tb.default_text.clone(),
                _ => panic!("{key}: {id} is not a text"),
            };
        let d = default("jira-video", "description");
        assert!(d.starts_with("Seen in `{app.exe}`"), "{d}");
        assert!(d.ends_with("| Recording | Screenshot |\n| --- | --- |\n| {capture.recording} | {capture.screenshot} |"), "{d}");
        let d = default("github-issue", "description");
        assert!(
            d.ends_with("| Screenshot |\n| --- |\n| {capture.screenshot} |"),
            "{d}"
        );
    }

    #[test]
    fn create_or_update_keeps_the_title_adds_below_and_adds_labels_and_says_what_must_be_filled() {
        for (key, title, body) in [
            ("jira-ticket", "summary", "description"),
            ("jira-video", "summary", "description"),
            ("github-issue", "title", "body"),
            ("github-video", "title", "body"),
        ] {
            let l = build(key, Some("c")).unwrap();
            let BlockKind::SharingButton(b) = &l.block("send").unwrap().kind else {
                panic!("{key}: no button")
            };
            // one button that creates or updates, named for where it sends
            let send = if key.starts_with("jira") {
                "Send to Jira"
            } else {
                "Send to GitHub"
            };
            assert_eq!(b.label, send, "{key}");
            let how = |f: &str| {
                b.mappings
                    .iter()
                    .find(|m| m.field == f)
                    .and_then(|m| m.update)
            };
            assert_eq!(how(title), Some(UpdateMode::Skip), "{key}");
            assert_eq!(how(body), Some(UpdateMode::Append), "{key}");
            assert_eq!(how("labels"), Some(UpdateMode::Add), "{key}");
            assert!(b.mappings.iter().any(|m| m.field == "comment"), "{key}");
            if key.starts_with("jira") {
                // a new ticket is yours unless someone else is picked; an update keeps its assignee
                let Some(BlockKind::Dropdown(a)) = l.block("assignee").map(|b| &b.kind) else {
                    panic!("{key}: no assignee")
                };
                assert!(!a.remember, "{key}: starts on Me each time");
                assert!(
                    // people who can be assigned in the project picked, not anyone on the site
                    matches!(&a.source, DropdownSource::WebApi { options_id, .. } if options_id == "assignable_users")
                );
                // the computer's details go in Jira's Environment field, not in the description
                assert!(b.mappings.iter().any(|m| m.field == "environment"
                    && matches!(&m.source, ValueSource::Fixed(e) if e.contains("{system.gpu_driver}"))));
                assert_eq!(how("assignee"), Some(UpdateMode::Skip), "{key}");
            }
            // no issue picked is a new one: the list may stay empty
            let Some(BlockKind::Dropdown(d)) = l.block("issue").map(|b| &b.kind) else {
                panic!("{key}: no issue list")
            };
            assert!(d.optional, "{key}");
            assert!(!b.required.is_empty(), "{key}");
            for r in &b.required {
                assert!(l.block(r).is_some(), "{key}: {r}");
            }
        }
    }

    #[test]
    fn a_window_with_much_to_fill_holds_the_capture_and_the_logs_in_tabs() {
        let names = |l: &Layout| match &l.block("capture").map(|b| &b.kind) {
            Some(BlockKind::Tabs(t)) => t
                .tabs
                .iter()
                .map(|t| (t.name.clone(), t.blocks.clone()))
                .collect::<Vec<_>>(),
            _ => vec![],
        };
        let tab = |n: &str, ids: &[&str]| {
            (
                n.to_string(),
                ids.iter().map(|s| s.to_string()).collect::<Vec<_>>(),
            )
        };
        for key in [
            "local-capture",
            "jira-ticket",
            "github-issue",
            "google-drive",
            "slack-message",
            "discord-message",
            "claude-ask",
        ] {
            let l = build(key, Some("c")).unwrap();
            assert_eq!(
                names(&l),
                vec![tab("Screenshot", &["shot"]), tab("Logs", &["files", "log"])],
                "{key}"
            );
            // the picture fills its tab
            assert_eq!(
                l.block("shot").unwrap().rect,
                l.block("capture").unwrap().rect
            );
        }
        for key in [
            "local-video",
            "jira-video",
            "github-video",
            "google-drive-video",
            "slack-video",
            "discord-video",
        ] {
            let l = build(key, Some("c")).unwrap();
            assert_eq!(
                names(&l),
                vec![
                    tab("Recording", &["clip"]),
                    tab("Screenshot", &["shot"]),
                    tab("Logs", &["files", "log"])
                ],
                "{key}"
            );
            // the screenshot tab starts with the picture taken when the recording ends
            assert!(matches!(
                l.block("clip").unwrap().kind,
                BlockKind::Video(VideoBlock {
                    screenshot_at_end: true,
                    ..
                })
            ));
        }
        // a window with little to fill keeps it all in view
        for key in ["x-post", "reddit-post", "teams-message"] {
            assert!(
                build(key, Some("c")).unwrap().block("capture").is_none(),
                "{key}"
            );
        }
    }

    #[test]
    fn a_connection_that_is_not_signed_in_yet_only_warns() {
        for t in TEMPLATES.iter().filter(|t| t.service.is_some()) {
            let reg = One(t.service.unwrap(), ConnectionState::Disconnected);
            let l = build(t.key, Some("c")).unwrap();
            assert_eq!(sharing_mode(&l, "send", &reg), SharingMode::SaveLocally);
        }
    }

    #[test]
    fn each_tracker_template_sends_the_basics_its_service_asks_for() {
        // what each template's button sends, by field (0.9.4)
        let fields = |key: &str| -> Vec<String> {
            let l = build(key, Some("c")).unwrap();
            l.blocks
                .iter()
                .filter_map(|b| match &b.kind {
                    BlockKind::SharingButton(s) => Some(s.mappings.iter().map(|m| m.field.clone())),
                    _ => None,
                })
                .flatten()
                .collect()
        };
        let jira = fields("jira-ticket");
        for f in [
            "project",
            "issue",
            "assignee",
            "priority",
            "team",
            "components",
            "summary",
            "description",
            "labels",
            "comment",
            "environment",
        ] {
            assert!(jira.iter().any(|x| x == f), "Jira sends no {f}");
        }
        let github = fields("github-issue");
        for f in [
            "issue",
            "title",
            "labels",
            "assignees",
            "milestone",
            "body",
            "comment",
        ] {
            assert!(github.iter().any(|x| x == f), "GitHub sends no {f}");
        }
        assert!(fields("reddit-post").iter().any(|f| f == "flair_id"));
        // a report asks what a developer asks first, and says where it was seen
        let r = report(false);
        for part in [
            "Steps to reproduce",
            "Expected",
            "Actual",
            "{app.link}",
            "{capture.screenshot}",
        ] {
            assert!(r.contains(part), "{part} missing from {r}");
        }
        // the environment says what the program and the computer are, each line dropped when unknown
        let e = environment();
        for v in [
            "{app.version}",
            "{app.window}",
            "{capture.datetime}",
            "{system.language}",
            "{system.gpu_driver}",
        ] {
            assert!(e.contains(v), "{v} missing");
        }
    }

    #[test]
    fn the_local_template_needs_no_connection_and_saves_locally() {
        let l = build("local-capture", None).unwrap();
        let reg = One(ConnectionKind::Jira, ConnectionState::Connected);
        let codes: Vec<Code> = validate(&l, &reg).iter().map(|i| i.code).collect();
        assert_eq!(
            codes,
            [Code::NoConnection],
            "only the reminder that it saves locally"
        );
        assert_eq!(sharing_mode(&l, "send", &reg), SharingMode::SaveLocally);
        // A connection handed to it is ignored: it is not built for one.
        assert_eq!(build("local-capture", Some("c")), Some(l));
    }

    #[test]
    fn a_service_template_needs_a_connection_and_unknown_keys_give_nothing() {
        assert!(build("jira-ticket", None).is_none());
        assert!(build("jira-ticket", Some("  ")).is_none());
        assert!(build("nope", Some("c")).is_none());
        assert!(info("nope").is_none());
    }

    #[test]
    fn a_template_survives_being_written_as_a_layout_file() {
        for t in TEMPLATES {
            let l = build(t.key, Some("c")).unwrap();
            let json = serde_json::to_string(&l).unwrap();
            assert_eq!(
                serde_json::from_str::<Layout>(&json).unwrap(),
                l,
                "{}",
                t.key
            );
        }
    }

    #[test]
    fn the_cargoframe_bug_report_is_the_github_issue_titled_where_it_was() {
        let l = build("cargoframe-report", Some("c")).unwrap();
        let issue = build("github-issue", Some("c")).unwrap();
        // the same blocks, so the two cannot drift apart
        let ids = |l: &Layout| l.blocks.iter().map(|b| b.id.clone()).collect::<Vec<_>>();
        assert_eq!(ids(&l), ids(&issue));
        let text = |id: &str| match &l.blocks.iter().find(|b| b.id == id).unwrap().kind {
            BlockKind::Text(t) => t.default_text.clone(),
            _ => panic!("{id} is not a text"),
        };
        assert_eq!(text("title"), "{cargoframe.where} - ");
        let d = text("description");
        for value in [
            "{cargoframe.focus}",
            "{capture.screenshot}",
            "{cargoframe.version}",
            "{system.gpu_driver}",
            "{system.screens}",
        ] {
            assert!(d.contains(value), "{value} missing from {d}");
        }
        // a table the formatted box and GitHub show: a header, its line, one row per detail
        assert!(d.contains("| Detail | Value |\n| --- | --- |\n| Where | {cargoframe.where} |"));
        let BlockKind::Tags(tags) = &l.blocks.iter().find(|b| b.id == "labels").unwrap().kind
        else {
            panic!("no labels");
        };
        assert_eq!(
            tags.tags,
            [
                "bug",
                "{app.exe}",
                "{cargoframe.page}",
                "{cargoframe.version}"
            ]
        );
        assert_eq!(l.name, "CargoFrame bug report");
    }
}

//! What each destination can take, in one table.
//!
//! The builder greys out what a button cannot send and says why, the capture window marks which
//! blocks each button sends, and the share itself skips what has no place at the destination.
//! All three read the table below, so they cannot disagree.
//!
//! Six things are described: free text (a message, a description, a post body), dropdown
//! choices (picked from the service's own lists), the screenshot, the video, the ticked files,
//! and links written in the text. Every entry is `Yes`, `Limited` or `No`, with one line saying how or why,
//! in words for the person.

use crate::validate::ConnectionKind;
use cargoframe_i18n::msg;
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Support {
    Yes,
    /// Works, with a catch the note explains.
    Limited,
    No,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Capability {
    pub support: Support,
    /// One short line: how it is used, or why it cannot be. Written in English; sent translated.
    #[serde(serialize_with = "translated")]
    pub note: &'static str,
}

fn translated<S: serde::Serializer>(note: &&'static str, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_str(cargoframe_i18n::t(note))
}

impl Capability {
    pub const fn yes(note: &'static str) -> Self {
        Self {
            support: Support::Yes,
            note,
        }
    }
    pub const fn limited(note: &'static str) -> Self {
        Self {
            support: Support::Limited,
            note,
        }
    }
    pub const fn no(note: &'static str) -> Self {
        Self {
            support: Support::No,
            note,
        }
    }
    /// Can anything at all be sent?
    pub fn works(&self) -> bool {
        self.support != Support::No
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Capabilities {
    pub text: Capability,
    pub dropdown: Capability,
    pub screenshot: Capability,
    /// The screen recording a video trigger makes.
    pub video: Capability,
    pub files: Capability,
    pub link: Capability,
}

/// How a Custom API connection is set up, which decides what it can carry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CustomShape {
    /// The request has a body that can hold text.
    pub has_body: bool,
    /// The request is multipart and names a field for the screenshot.
    pub screenshot_field: bool,
    /// The request is multipart and names a field for the zip of files.
    pub files_field: bool,
    /// The connection defines at least one list.
    pub has_lists: bool,
}

impl Capabilities {
    /// The table for a kind of connection. `windows` matters for Claude only: pasting files into
    /// another program is done on Windows; elsewhere only the message goes.
    pub fn for_kind(kind: ConnectionKind, windows: bool) -> Self {
        match kind {
            ConnectionKind::Jira => Self {
                text: Capability::yes(msg!("Becomes the issue summary and description")),
                dropdown: Capability::yes(msg!("Priority, labels, components and more come from your Jira")),
                screenshot: Capability::yes(msg!("Attached to the issue")),
                video: Capability::limited(msg!("Attached to the issue, within your Jira's attachment size limit")),
                files: Capability::yes(msg!("Attached to the issue as one zip")),
                link: Capability::yes(msg!("Links use Jira wiki style: [word|https://…]")),
            },
            ConnectionKind::Google => Self {
                text: Capability::limited(msg!("Goes into the spreadsheet columns you map, as plain text")),
                dropdown: Capability::limited(msg!("Only the Drive folder has a list to pick from")),
                screenshot: Capability::yes(msg!("Uploaded to Drive, with a link in the row")),
                video: Capability::yes(msg!("Uploaded to Drive, with a link in the row")),
                files: Capability::yes(msg!("Uploaded to Drive as one zip, with a link in the row")),
                link: Capability::limited(msg!("Addresses stay plain text in a cell")),
            },
            ConnectionKind::Reddit => Self {
                text: Capability::yes(msg!("Becomes the post title and text")),
                dropdown: Capability::yes(msg!("The subreddit and flair come from your Reddit")),
                screenshot: Capability::yes(msg!("Posted as an image post")),
                video: Capability::no(msg!("Reddit video posts are not supported yet")),
                files: Capability::no(msg!("Reddit cannot take files on a post")),
                link: Capability::yes(msg!("The post text understands Markdown links; the Link field makes a link post")),
            },
            ConnectionKind::Claude if windows => Self {
                text: Capability::yes(msg!("The prompt and title are typed into the chat")),
                dropdown: Capability::limited(msg!("Only the chat to open can be picked")),
                screenshot: Capability::yes(msg!("Pasted into the chat as a picture")),
                video: Capability::no(msg!("Claude cannot watch a video")),
                files: Capability::yes(msg!("Pasted into the chat as files (20 at most, 30 MB each), or as text")),
                link: Capability::yes(msg!("Addresses are typed into the message as written")),
            },
            ConnectionKind::Claude => Self {
                text: Capability::yes(msg!("The prompt and title are typed into the chat")),
                dropdown: Capability::limited(msg!("Only the chat to open can be picked")),
                screenshot: Capability::no(msg!("Pasting a picture into another program works on Windows only for now")),
                video: Capability::no(msg!("Claude cannot watch a video")),
                files: Capability::limited(msg!("Pasting files works on Windows only for now; text files can go inside the message")),
                link: Capability::yes(msg!("Addresses are typed into the message as written")),
            },
            ConnectionKind::Slack => Self {
                text: Capability::yes(msg!("Posted as the message (or the comment on the files)")),
                dropdown: Capability::limited(msg!("Only the channel has a list to pick from")),
                screenshot: Capability::yes(msg!("Uploaded to the channel as a picture")),
                video: Capability::yes(msg!("Uploaded to the channel as a video")),
                files: Capability::yes(msg!("Uploaded to the channel as one zip")),
                link: Capability::yes(msg!("Addresses turn into links by themselves; <, > and & are shown as typed")),
            },
            ConnectionKind::Discord => Self {
                text: Capability::yes(msg!("Posted as the message, up to 2000 characters (a forum post's title is the name)")),
                dropdown: Capability::limited(msg!("The channel (or forum) and an existing thread can be picked")),
                screenshot: Capability::yes(msg!("Attached to the message")),
                video: Capability::limited(msg!("Attached to the message, within the server's upload limit (often 10 MB)")),
                files: Capability::limited(msg!("Attached as one zip, within the server's upload limit")),
                link: Capability::yes(msg!("Addresses and [word](https://…) links are shown as links")),
            },
            ConnectionKind::Teams => Self {
                text: Capability::yes(msg!("Posted as the message (a new channel post uses the title as its headline)")),
                dropdown: Capability::limited(msg!("Your chats and channels can be picked; a thread is chosen by its link")),
                screenshot: Capability::yes(msg!("Shown inside the message")),
                video: Capability::limited(msg!("Put in the channel's Files and attached (250 MB at most); in a chat, put in your OneDrive and linked")),
                files: Capability::limited(msg!("Put in the channel's Files and attached as one zip; in a chat, put in your OneDrive and linked")),
                link: Capability::yes(msg!("Addresses are shown as typed and Teams links them by itself; markup is shown as text")),
            },
            ConnectionKind::X => Self {
                text: Capability::limited(msg!("Posted as the post, at most 280 characters; formatting is shown as plain text")),
                dropdown: Capability::no(msg!("X has no lists to pick from")),
                screenshot: Capability::yes(msg!("Attached to the post, made smaller when over 5 MB")),
                video: Capability::limited(msg!("Posted as the post's video instead of the screenshot (a post holds one or the other); 512 MB at most")),
                files: Capability::no(msg!("X cannot take files")),
                link: Capability::yes(msg!("Addresses become links by themselves")),
            },
            ConnectionKind::Bluesky => Self {
                text: Capability::limited(msg!("Posted as the post, at most 300 characters; formatting is shown as plain text")),
                dropdown: Capability::no(msg!("Bluesky has no lists to pick from")),
                screenshot: Capability::yes(msg!("Attached to the post, made smaller when over 1 MB")),
                video: Capability::limited(msg!("Posted as the post's video instead of the screenshot (a post holds one or the other); 100 MB at most")),
                files: Capability::no(msg!("Bluesky cannot take files")),
                link: Capability::yes(msg!("Addresses in the text are marked as links")),
            },
            ConnectionKind::Instagram => Self {
                text: Capability::limited(msg!("The caption, at most 2,200 characters; formatting is shown as plain text")),
                dropdown: Capability::no(msg!("Instagram has no lists to pick from")),
                screenshot: Capability::yes(msg!("The post's picture, put on your picture server first, as a JPEG")),
                video: Capability::limited(msg!("Posted as a reel instead of the screenshot, put on your picture server first; 3 seconds to 15 minutes")),
                files: Capability::no(msg!("Instagram cannot take files")),
                link: Capability::limited(msg!("Addresses are shown as text: Instagram captions have no links")),
            },
            ConnectionKind::Github => Self::github(true),
            ConnectionKind::Notion => Self {
                text: Capability::yes(msg!("The page's title, its text in Notion's blocks, and the database's properties")),
                dropdown: Capability::yes(msg!("The database, a page, and the database's tags come from your Notion")),
                screenshot: Capability::yes(msg!("Shown in the page")),
                video: Capability::limited(msg!("Shown in the page, 20 MB at most")),
                files: Capability::limited(msg!("Attached to the page as one zip, 20 MB at most")),
                link: Capability::yes(msg!("[word](https://…) links are shown as links")),
            },
            ConnectionKind::CustomApi => Self::custom(CustomShape::default()),
            // a downloaded connector says what it takes; without it, nothing can be sent
            ConnectionKind::Pack => Self::not_installed(),
        }
    }

    /// A downloaded connector that is not on this computer (any more).
    pub fn not_installed() -> Self {
        let no = Capability::no(msg!(
            "This connector is not installed: download it again in Connections"
        ));
        Self {
            text: no,
            dropdown: no,
            screenshot: no,
            video: no,
            files: no,
            link: no,
        }
    }

    /// GitHub: `files` says whether pictures and files go in a branch of the repository (its API
    /// cannot attach them to an issue) or are not sent.
    pub fn github(files: bool) -> Self {
        let off = msg!("Not sent: the connection sends text only (its pictures setting is off)");
        Self {
            text: Capability::yes(msg!(
                "The issue's title and description, in GitHub's Markdown"
            )),
            dropdown: Capability::yes(msg!(
                "The repository, labels, people, milestone and an open issue come from GitHub"
            )),
            screenshot: if files {
                Capability::yes(msg!(
                    "Put in the repository's attachments branch and shown in the issue"
                ))
            } else {
                Capability::no(off)
            },
            video: if files {
                Capability::limited(msg!(
                    "Put in the attachments branch and linked from the issue, up to 100 MB"
                ))
            } else {
                Capability::no(off)
            },
            files: if files {
                Capability::limited(msg!(
                    "One zip in the attachments branch, linked from the issue, up to 100 MB"
                ))
            } else {
                Capability::no(off)
            },
            link: Capability::yes(msg!(
                "Addresses and [word](https://…) links are shown as links"
            )),
        }
    }

    /// A Custom API connection can carry what its request describes, and nothing else.
    pub fn custom(shape: CustomShape) -> Self {
        Self {
            text: if shape.has_body {
                Capability::yes(msg!(
                    "Placed in the request where you write {{prompt}} or {{field}}"
                ))
            } else {
                Capability::no(msg!("This request has no body to put text in"))
            },
            dropdown: if shape.has_lists {
                Capability::yes(msg!("The lists you set up on the connection"))
            } else {
                Capability::no(msg!("This connection has no lists to pick from"))
            },
            screenshot: if shape.screenshot_field {
                Capability::yes(msg!("Sent in the multipart field you named"))
            } else {
                Capability::no(msg!(
                    "The request has no multipart field for the screenshot"
                ))
            },
            video: Capability::no(msg!("A Custom API connection cannot send a video yet")),
            files: if shape.files_field {
                Capability::yes(msg!("Sent as one zip in the multipart field you named"))
            } else {
                Capability::no(msg!("The request has no multipart field for files"))
            },
            link: Capability::limited(msg!("Sent as written; the service decides what it shows")),
        }
    }

    /// Saving a zip on this computer keeps everything.
    pub fn local() -> Self {
        Self {
            text: Capability::yes(msg!("Kept in share.json inside the zip")),
            dropdown: Capability::yes(msg!("The choices are kept in share.json inside the zip")),
            screenshot: Capability::yes(msg!("Kept as screenshot.png inside the zip")),
            video: Capability::yes(msg!("Kept as recording.mp4 inside the zip")),
            files: Capability::yes(msg!("Kept in the zip's files folder")),
            link: Capability::yes(msg!("Kept as written")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KINDS: [ConnectionKind; 12] = [
        ConnectionKind::Github,
        ConnectionKind::X,
        ConnectionKind::Bluesky,
        ConnectionKind::Instagram,
        ConnectionKind::Jira,
        ConnectionKind::Google,
        ConnectionKind::Reddit,
        ConnectionKind::Claude,
        ConnectionKind::Slack,
        ConnectionKind::Discord,
        ConnectionKind::Teams,
        ConnectionKind::CustomApi,
    ];

    #[test]
    fn every_entry_says_something() {
        for kind in KINDS {
            for windows in [true, false] {
                let c = Capabilities::for_kind(kind, windows);
                for cap in [c.text, c.dropdown, c.screenshot, c.video, c.files, c.link] {
                    assert!(!cap.note.trim().is_empty(), "{kind:?}");
                }
            }
        }
    }

    #[test]
    fn reddit_cannot_take_files_and_jira_can() {
        assert!(!Capabilities::for_kind(ConnectionKind::Reddit, true)
            .files
            .works());
        assert!(Capabilities::for_kind(ConnectionKind::Jira, true)
            .files
            .works());
    }

    #[test]
    fn claude_pastes_pictures_and_files_on_windows_only() {
        let win = Capabilities::for_kind(ConnectionKind::Claude, true);
        assert_eq!(win.screenshot.support, Support::Yes);
        assert_eq!(win.files.support, Support::Yes);
        let other = Capabilities::for_kind(ConnectionKind::Claude, false);
        assert_eq!(other.screenshot.support, Support::No);
        // Files stay "limited": a text file can still go inside the message.
        assert_eq!(other.files.support, Support::Limited);
        assert!(other.text.works());
    }

    #[test]
    fn a_custom_api_carries_what_its_request_describes() {
        let bare = Capabilities::for_kind(ConnectionKind::CustomApi, true);
        assert!(!bare.text.works() && !bare.screenshot.works() && !bare.files.works());
        assert!(!bare.dropdown.works());

        let full = Capabilities::custom(CustomShape {
            has_body: true,
            screenshot_field: true,
            files_field: true,
            has_lists: true,
        });
        assert!(full.text.works() && full.screenshot.works() && full.files.works());
        assert!(full.dropdown.works());

        let json_only = Capabilities::custom(CustomShape {
            has_body: true,
            ..CustomShape::default()
        });
        assert!(json_only.text.works());
        assert!(!json_only.screenshot.works() && !json_only.files.works());
    }

    #[test]
    fn saving_locally_keeps_everything() {
        let c = Capabilities::local();
        assert!([c.text, c.dropdown, c.screenshot, c.video, c.files, c.link]
            .iter()
            .all(|cap| cap.support == Support::Yes));
    }

    #[test]
    fn a_video_goes_where_a_file_can_be_uploaded_and_nowhere_else() {
        let video = |k| Capabilities::for_kind(k, true).video.support;
        assert_eq!(video(ConnectionKind::Slack), Support::Yes);
        assert_eq!(video(ConnectionKind::Google), Support::Yes);
        assert_eq!(video(ConnectionKind::Jira), Support::Limited);
        assert_eq!(video(ConnectionKind::Discord), Support::Limited);
        // 0.8.0: a post's video, a reel, a file in the channel
        for limited in [
            ConnectionKind::Teams,
            ConnectionKind::X,
            ConnectionKind::Bluesky,
            ConnectionKind::Instagram,
        ] {
            assert_eq!(video(limited), Support::Limited, "{limited:?}");
        }
        for no in [
            ConnectionKind::Reddit,
            ConnectionKind::Claude,
            ConnectionKind::CustomApi,
        ] {
            assert_eq!(video(no), Support::No, "{no:?}");
        }
        // Claude cannot watch one, on Windows or elsewhere
        assert_eq!(
            Capabilities::for_kind(ConnectionKind::Claude, false)
                .video
                .support,
            Support::No
        );
    }

    #[test]
    fn serialises_in_snake_case_for_the_interface() {
        let json =
            serde_json::to_value(Capabilities::for_kind(ConnectionKind::Reddit, true)).unwrap();
        assert_eq!(json["files"]["support"], "no");
        assert_eq!(json["screenshot"]["support"], "yes");
        assert_eq!(json["video"]["support"], "no");
    }
}

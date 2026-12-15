# Connectors: how each one flows, and what to improve

_Version 0.3.0. Proposals for review; "Started" and "Done" items are in the program._

The goal for every service is the same: set up in a few clicks with a guide, pick *where to post* in one box that
goes as deep as the service does, and send without surprises (sizes, required fields, formatting handled for you).

## For every connector

| # | Improvement | Why | State |
|---|-------------|-----|-------|
| 1 | One build switch per service | A company can ship an installer without the services it does not use; their code is not in the program | Started |
| 2 | Pictures made to fit each service's size limit | No failed share because a 4K screenshot is too big | Started (X, Bluesky, Instagram) |
| 3 | A "where to post" path for every service with places (the Discord path, extended) | One box instead of several dropdowns; the last place is remembered | Discord done; others below |
| 4 | Extra fields reworked as *Fill fields* (Settings, Layouts, Fill fields): steps that fill a field on each share, from values found in files; a block is sent in a field from the sharing button only | One place for each: what a block sends, what fills a field by itself | Done (0.3.0) |
| 5 | Required fields asked by the service shown in the layout before the first send | No "field X is required" error after pressing the button | Done (0.8.0): each connector marks what it refuses to send without (`FieldSpec::required`: Slack, Discord and Teams channel, Reddit's subreddit, Jira's project and issue type); the window asks Jira's `createmeta` for the issue type picked and Reddit's `post_requirements` for the subreddit picked, and greys the button while one is not sent |
| 6 | Company sign-in (OAuth with the company's identity provider) | No personal tokens to paste in a large company | Done (0.8.0) for Jira Data Center (an incoming application link, PKCE) and the Custom API (OAuth 2.0 in the browser, or client credentials). Jira Cloud: a single app published by the project would be needed (Atlassian's policy); not built |
| 7 | Other programs fill a layout (`cargoframe open`) | A company tool can open CargoFrame with its own data in the blocks | Done (0.8.0): text boxes, dropdowns, tags, files (`--file`), layouts that record; a test's own picture (`--picture`, 0.9.4) |
| 8 | Tables and code blocks written the service's way | A repro table or a stack trace reads well in Jira, Teams, GitHub and Reddit; aligned lines in a code block where there are no tables | Done (0.3.0) |
| 9 | The screenshot and the recording placed in the text (`{{capture.screenshot}}`, `{{capture.recording}}`) | A *Repro / Highlight* table with the video and the picture side by side, not two attachments at the end | Done (0.3.0): Jira, GitHub, Teams (picture); proposed: Slack and Discord cannot place files in text |
| 10 | Tags sent where each service keeps them | Jira and GitHub labels, hashtags on X, Bluesky and Instagram, a tags line in Slack, Teams and Discord | Done (0.4.0); proposed: Discord forum tags (by the forum's ids), Reddit flair from a tag |

## Per connector

| Service | How it flows today | Proposed next |
|---------|--------------------|---------------|
| **GitHub** (new) | A fine-grained token; repository, labels, assignees, milestone and open-issue lists; a new issue, or an update of an open one (each field replaced, added below, added to or left; a comment; a 👍) (0.7.1); pictures and files in a branch of the repository, shown in the issue | Issue templates and forms of the repository; projects (boards); sign in with a GitHub App so no token is pasted |
| **Jira** | Address, e-mail and API token (or a personal access token); project, issue type, priority lists; people and teams searched by name (0.7.2: *Me* first); a new issue, or an update of a recent one (each field replaced, added below, added to, counted up or left; a comment; a vote) (0.7.1) | Path: project, then *New issue* or an existing issue searched by summary (the Discord thread step); Jira Cloud sign-in through one app published by the project (needs a decision, see decisions) |
| **Google** | Your own OAuth client; Drive folder list; optional Sheets row | Path: Drive folder, then sub-folder; for Sheets, spreadsheet then tab; a short guide for making the OAuth client |
| **Slack** | Bot token from an app you make; channel list; thread by pasted link | A *Create the app* link with the permissions filled in (Slack app manifest), so setup is one click and a paste; path: channel, then recent threads |
| **Discord** | Webhook per channel, or a bot; one path down to threads | Name a channel from its webhook by itself; forum tags as a list |
| **Reddit** | Your own app; subreddit and flair lists; what the subreddit requires (a flair, a text) said before sending (0.8.0) | Title length checked as you type |
| **Teams** | Your own Entra app; chats and channels; thread by link; the recording and the files in the channel's Files, attached (in a chat: your OneDrive, linked) (0.8.0) | Path: team, channel, then recent posts; an upload session for files over 250 MB; an admin-consent link to hand to IT |
| **Claude** | Opens a chat and pastes | Pick a Claude project for new chats |
| **Custom API** | Address, sign-in (a key, or OAuth 2.0 with your own provider: in the browser or client credentials, 0.8.0), request template | A *Show the request* preview before sending; import from a `curl` line |
| **X** | Your own X app (Native App, no secret), sign in in the browser; text (280 characters) and the screenshot, picture description; the recording as the post's video through the chunked upload (0.8.0) | Reply to one of your recent posts (path step) |
| **Bluesky** | Handle and an app password, nothing to register; text (300 characters), the screenshot, picture description, links marked; the recording through Bluesky's video service (0.8.0) | Reply in one of your threads; sign in with Bluesky's OAuth when it is common |
| **Instagram** | Professional account; token from the Meta app dashboard; the picture, or the recording as a reel (0.8.0), is put on your own picture server first, then published | A list of common picture servers (S3-compatible, Azure, Bunny) with their address shapes filled in; reels through Meta's resumable upload, with no picture server; several pictures (carousel) |

## What the new connectors cannot do, and why

- **Instagram takes pictures only from a public web address.** Meta's API has no upload for pictures. CargoFrame
  will not run a public server on people's computers, so the picture goes to a server the person or company
  already owns. Without one, Instagram cannot be used from CargoFrame.
- **X posting needs your own developer app** and may be charged by X per post.
- **GitHub cannot attach a file to an issue** through its API. CargoFrame puts the picture and the zip in a branch of
  the repository (`cargoframe-attachments`, made from the main branch the first time) and shows them in the issue; the
  connection can also send text only.
- **Formatting** (bold, lists) is shown as plain text on X, Bluesky and Instagram: they have none.
- **Pictures in the text** need a service that shows an attached file inside its text: Jira (`!name|width=100%!`, across the text's width), GitHub (a link
  from the attachments branch) and Teams (an inline picture). Slack, Discord, Reddit and Google attach the files after
  the text, so the two values are left out of their text.
- **A post holds a video or pictures, not both** on X, Bluesky and Instagram: a recording goes as the video (a reel on Instagram), and the window says the screenshot was left out.

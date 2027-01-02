# Design

CargoFrame 0.9.5. What the app **is**, what it **does**, how it is **used** and how it is **built**, in that order.
How to make it step by step is in the [development plan](development-plan.md); why each choice was made is in
[decisions.md](decisions.md); what has been verified on real machines is in [status.md](status.md).

**Contents:** [1. What it is](#1-what-it-is) · [2. What it does](#2-what-it-does) · [3. How it is used](#3-how-it-is-used) ·
[4. How it is built](#4-how-it-is-built) · [5. For companies](#5-for-companies) · [6. Branding](#6-branding) ·
[7. Known limits](#7-known-limits) · [8. Ideas for the future](#8-ideas-for-the-future)

---

## 1. What it is

A tray program for **Windows 11 and Linux**. A shortcut captures the program in focus (a screenshot or a recording),
finds that program's project folder, reads the few values the person asked for, and opens **one window** to check
everything and send it to a web service with **one button**. Nothing is sent without that button.

It is **free and open source**: MIT OR Apache-2.0, at the user's choice, asking only that the source be named
([NOTICE](../NOTICE)); the name and logo stay with the official copy ([trademarks](trademarks.md)).

### Four rules

| Rule | In practice |
|------|-------------|
| **Cheap while idle** | The always-on process is tray-only: no web view, under 40 MB. Windows load on demand |
| **Easy for the person** | Every setup step has a button, a link or a short in-app guide. Nothing is edited by hand, and each thing is set in one place |
| **Little to maintain** | One place for each thing: one list of templates, one list of "get a token" links, one file per setting, one HTTP client. A service that changes breaks one folder |
| **Fit for a large company** | Per-user install without an administrator, builds without unused services, works behind the company's proxy and certificates, other programs can hand it data |

### Everything it does, at a glance

| Area | What it does | Where it is set |
|------|--------------|-----------------|
| **Capture** | Screenshot of the program in focus, the screen under the mouse or all screens; menus and tooltips included | Shortcuts |
| **Recording** | The last seconds (15 by default, 30 at most), sound, a red outline and dot while recording, continuous recording, a window followed when it moves, the keys pressed and the time over the clip | Recording; the Video block |
| **Context** | The program's project folder; values selected once in a log and read again in every capture; values made from other values; the computer's details (`{system.gpu_driver}`, `{system.language}`…); the program's version and window size (`{app.version}`, `{app.window}`); the time with its zone (`{capture.datetime}`, `{capture.utc}`); the page or chat shown (`{app.url}`, `{app.link}`: browsers, Discord and Slack on Windows, Teams everywhere) | Data parsing |
| **The window** | Screenshot editor and *Read text*; video trim, crop and marks; formatted text with tables; dropdowns filled by the service; files; tags; log viewer by words or time; tabs | Layouts |
| **Sending** | 27 services, none installed at first: 13 of the program's own to install, 14 to download (connector packs), and a local zip; create or update an issue field by field; comment, vote; required fields named before sending; up to five buttons, each to one place or several | Connections; Layouts |
| **Never lost** | Retries, then a zip in a safe folder; every send safe to repeat | Files & backup |
| **Setting up** | Tour, guides, search, templates, export and import, one-button install of the apps it uses | Settings |
| **Other tools** | `cargoframe open` fills a layout; data rules read another tool's files; the custom API receives reports ([customizing](customizing.md)) | Shortcuts; Layouts |
| **Companies** | Per-user install, builds with only some services or with connectors ready to use, the services each person may install, a catalog of the company's own, the system's proxy and certificates | At build time; `policy.json` |
| **Languages** | English, French, Spanish, Italian, German | Preferences |
| **Its own bugs** | Debug mode: a capture of CargoFrame fills where it was and attaches its state; *Check this PC* | System |

### The concepts

```mermaid
flowchart LR
    T[Shortcut<br><i>keys, or the tray menu</i>] -- opens --> L[Layout<br><i>the window</i>]
    L -- holds --> B[Blocks<br><i>Screenshot · Video · Text<br>Dropdown · Files</i>]
    L -- holds --> S[Sharing buttons<br><i>up to 5</i>]
    S -- send through --> C[Connection<br><i>a signed-in service</i>]
    R[Data rule<br><i>values from a file found</i>] -- fills --> B
    X[Field fill<br><i>e.g. add a Jira label</i>] -- fills a field of --> C
    R -. its values .-> X
    TP[Template] -. saved as .-> L
```

| Concept | One line | Stored as |
|---------|----------|-----------|
| **Shortcut** | Keys (or none: the tray menu only) and the layout they open; for a screenshot, what it shows (program, screen, all screens). Keys are Ctrl, Alt, Shift or Win with up to three other keys, any of them (or F1–F24, Pause or a media key alone), named by their place on the keyboard. Called a trigger in the code and the files | `triggers/<id>.json` |
| **Layout** | Blocks on a 12-column grid. A **Video** block makes a press record; otherwise it takes a screenshot | `layouts/<id>.json` |
| **Block** | Screenshot, Video, Text, Dropdown, Files, or a sharing button | inside its layout |
| **Connection** | A service and its settings; tokens live in the system credential store | `connections/<id>.json` |
| **Data rule** | "If this file is found: add it to the files, read these values" (a value may be made of parts found one after the other, joined; beside the values CargoFrame fills in itself: the capture's, the program's, and the computer's, `{system.os}`, `{system.cpu}`, `{system.ram}`, `{system.gpu}`, `{system.gpu_driver}`, `{system.screens}`, `{system.computer}`), each value used in text as `{<key>}`. The same key can be read by the rules of several files: the newest file's value wins, or every different value | `rules/<id>.json` |
| **Field fill** | One field of a service and the steps that fill it on each share ("if `{gpu}` is found, add `gpu-{gpu}`"); also describes a custom field (its kind, its list) | `infotypes/<id>.json` |
| **Template** | A ready-made layout per service, never stored until saved. Most hold the capture in a Tabs block: Screenshot and Logs (the files and a log viewer), with Recording first for a recording (the time of each moment shown over it, the log starting on the lines written while it recorded). Every connection that takes a video has a recording variant, and a template's recording is of the **window in focus**. A report's starting text says where it was seen with the values (`{app.exe}`, `{project.name}`, `{capture.date}`, `{capture.time}`) and the page as a link, then, for every issue tracker (Jira, GitHub, the packs' `report`), *Steps to reproduce*, *Expected* and *Actual* to fill in and a table with the recording beside the screenshot. Each template sends the basics of its service: Jira its path, assignee, priority, team, components, labels and Environment; GitHub labels, assignees and milestone; Reddit the flair; the packs their assignees, priorities and milestones (0.9.4). The Jira and GitHub templates (*Jira ticket*, *Jira ticket with recording*, *GitHub issue*, *GitHub issue with recording*) create or update with one button, *Send to Jira* / *Send to GitHub*: an optional issue list, empty for a new one; a new Jira ticket is assigned to you unless someone else is picked. Titles and links are one-line boxes, and X, Bluesky and Instagram posts have a Hashtags block | in the code |

---

## 2. What it does

### One press, from shortcut to sent

```mermaid
sequenceDiagram
    actor P as Person
    participant T as Tray program
    participant W as CargoFrame window
    participant S as Service
    P->>T: presses a shortcut
    T->>T: which program is in focus?
    alt layout has a Video block
        T->>T: record (press again to stop, last seconds kept)
    else
        T->>T: take a screenshot
    end
    T->>T: climb to the project folder, run the data rules
    T->>W: open the window with everything filled in
    P->>W: draws, types, picks where to post, ticks
    P->>W: presses a sharing button
    W->>S: send (retries with backoff)
    alt it still fails
        W->>P: keeps a zip and says where
    else
        W->>P: link to what was made
    end
```

| Step | What happens | Code |
|------|--------------|------|
| Capture | Windows (a copy of the desktop, so menus are in the picture), X11, Wayland (see below). With no window in focus, the screen under the mouse. While recording, a red outline and a blinking dot say so (never in the recording itself), and a change of focus is followed: the program used longest names the capture | `core/capture`, `core/indicator`, `app/src/watch.rs` |
| Project folder | Climb the program's path to a folder with the program's name, else one folder above. Nothing outside it is read | `core/context` |
| Data parsing | If a file named like this is found (newest, or all): add it to the Files blocks, read values. A value is made by **selecting it in a file** (`Find::Pick`): in the lines with a text (the label just before the selection, or every line), right after it or from the start of the line, up to a text (the next sign, a space) or the end of the line; the most recent line, the first or all. A file is read as text, whatever its kind. A file saved before 0.5.0 is read as today's: a value found between two texts or as the line holding a text becomes a selection; one found another way (after a name, a JSON or XML key, a regular expression, a detail of the file) is kept, marked *select it again*, and gives nothing until it is. **The same value in several files**: each file's rule reads it with the same key; the newest file (by its change time) wins, or every different value, the newest first; a value no file has is empty, or the text it says. A value can also be **made from other values**: choices tried from the top (`{stream}_{change}_{shelf}_{config}`, else without the shelf), with conditions when needed | `core/rules` |
| Window | One serializable view of the session; the web view only draws it. A value a text names and the capture does not have is simply left out of it (a name that exists nowhere is the layout's warning, in the builder) | `core/window`, `ui/src/capture` |
| Share | The blocks the button says must be filled are checked first (the window greys the button and lists them; the share checks again). Then one `Payload` from the ticked blocks (picture, still, video, files zip, texts, choices, and for each field what it does to an issue that is there), handed to the connector | `app/src/share/` |
| Fallback | Retry with backoff; then a zip of everything is kept. A button with no connection is **Save locally**, and so is one whose list for a field the service requires came back empty (a Discord bot in no server); a list the service searches, empty until typed, never is | `core/safe`, `core/bundle` |

### Where it sends

One connector per service in `core/connectors/src/<service>`, all answering the same questions (describe, status,
connect, test, list options, send), so the share flow never names a service.

**Lists that come after a choice.** A service says which of its lists come after which fields
(`ListSpec::after`): Jira's issue types after the project, its components and versions after the project and the
issue type, the people who can be assigned and the tickets to update after the project; Reddit's flairs after the
subreddit. In the window, such a list says *Choose "Project"
first* and is greyed until the block a sharing button sends in that field has a choice, then lists only what that
choice offers (the project's own issue types: `issue_types:OOP`, read from `/rest/api/2/project/OOP`), and is
asked again when it changes; a choice that the new list does not hold is dropped. A layout that writes the value
itself (`components:OOP`) waits for nothing. Every list a service sends starts on the last choice made in it, kept
as soon as it is made, not only once a share went out.

**What a service needs is known before sending.** Each connector marks the fields it refuses to send without
(`FieldSpec::required`): the channel of Slack, Discord and Teams (unless a thread link says it; not for Discord with
a single webhook), Reddit's subreddit, Jira's project and issue type (unless an issue is picked to update). A button
that sends none of them is an error in the builder, which marks them *(required)* in its field list; a block that
sends one and is still empty is named under the button in the window (*"Channel" is needed: fill "Where to post"*),
the button stays grey, and the share checks again. What a choice needs is asked of the service as the person picks:
Jira's create screen for the issue type (below), Reddit's `post_requirements` for the subreddit (a flair, a text).

| Service | Sign-in | What it sends | Video |
|---------|---------|---------------|:-----:|
| Jira Cloud / Server | E-mail and API token / personal access token | A new issue, or an update of one (each field as its mapping says, a comment, a vote), with the picture, still, video and files; people and teams searched by name | ✓ |
| GitHub / Enterprise Server | A fine-grained token for the repository | A new issue, or an update of one (each field as its mapping says, a comment, a 👍); the picture, video and zip go in a branch of the repository and are shown or linked in it, because GitHub's API cannot attach files | ✓ |
| Google | OAuth with the person's own Desktop client | A Drive upload, optional Sheets row | ✓ |
| Slack | Bot token (`xoxb-`) | A message with files, in a channel or thread | ✓ |
| Discord | A webhook link per channel (a bot token as a last resort) | A message, a new forum post, a reply in a thread | ✓ |
| Teams | OAuth through the person's own Entra app | A message with the picture inside; the recording and the zip go in the channel's Files and are attached (in a chat: the person's OneDrive, linked) | ✓ |
| Reddit | OAuth with the person's own app | A post with the picture | |
| Claude | None: opens a chat and pastes | The picture, files and prompt, into the desktop app or the browser | |
| X | OAuth (PKCE), the person's own Native App | Text (280 characters) and the screenshot, made smaller to fit, or the recording as the post's video (chunked upload, then X's processing waited for) | ✓ |
| Bluesky | Handle and an app password | Text (300 characters), the screenshot or the recording (through Bluesky's video service), links marked | ✓ |
| Instagram | Meta token; a picture server the person owns | A post with a caption, or a reel of the recording; the picture or video is hosted first, because Instagram fetches from a web address | ✓ |
| Notion | An internal integration's secret (no app to register) | A page in a database, or inside a page: its title, the tags and any property named like a field (select, status, URL, number, date, checkbox…), the text as Notion blocks, the screenshot, recording and zip shown in it (Notion's file uploads, 20 MB each), the computer's details folded under *Environment* | ✓ |
| Custom API | Header or token | Any HTTPS endpoint, with the fields you define | |

**Downloaded connectors** (connector packs, 0.8.3): services described as data in the repository's `connectors/`
folder, run by one engine, listed in a signed catalog and downloaded when the person picks one
([connector-packs.md](connector-packs.md)). *New connection* lists the ones on the computer with the built-in
services in one list, and asks for the catalog when it is opened. A build can come with some installed (`CF_PACKS`,
[customizing](customizing.md)); the official builds come with none. The program's own services are to become packs
one by one ([decisions](decisions.md)). Each has its card (its own settings,
its sign-in), its guide, its template, its translations.

| Service | Sign-in | What it sends | Video |
|---------|---------|---------------|:-----:|
| GitLab | Personal access token (`api`) | An issue, or an update of one; the files uploaded to the project and shown in it; a comment, a 👍 | ✓ |
| Azure DevOps Boards | Personal access token, or Microsoft Entra ID in the browser | A work item (a Bug's Repro Steps and System Info filled), or an update of one; the files attached; a comment | ✓ |
| Linear | Personal API key | An issue, or an update of one; the files uploaded through Linear's signed addresses and shown in it | ✓ |
| Trello | API key and token | A card (the screenshot as its cover), or an update of one; the files attached | ✓ |
| Asana | Personal access token | A task in a project and section, or an update of one; the files attached | ✓ |
| monday.com | Personal API token | An item with its status, an update with the text; the files in the board's file column | ✓ |
| Confluence | A Jira connection's sign-in, an API token, or a personal access token | A page (the screenshot shown in it), or a section added to one; labels; the files attached | ✓ |
| Mattermost | Personal access token | A message in a channel or thread, with the files | ✓ |
| Telegram | A bot's token | The screenshot with the text, the recording, the zip, in a chat, a group's topic or a channel | ✓ |
| Mastodon | In the browser (CargoFrame registers itself with the server), or an access token | A post with the screenshot and its description, or the recording | ✓ |
| ClickUp | Personal API token | A task in a list, or an update of one; the files attached | ✓ |
| YouTrack | Permanent token | An issue (the screenshot shown in it), or an update of one; tags; the files attached | ✓ |
| Zendesk | E-mail and API token | A ticket, or a comment on one (public or internal); the files attached | ✓ |
| Threads | Meta access token; a picture server the person owns | A post with the screenshot or the recording, hosted first | ✓ |

<details>
<summary><b>Creating or updating an issue (Jira, GitHub)</b></summary>

The `issue` field picks an issue that is there; left empty, a new one is made. For an update, each mapping of the
sharing button says what its value does (`InfoMapping.update`, set in the builder beside where the block goes):

| Choice | Does | Offered for |
|--------|------|-------------|
| Replace it | The field becomes the value | every field (the default) |
| Add below what is there | The value under the field's text, a blank line between (the title: after it) | text blocks |
| Add the first line below | Only the value's first line, the same way | text blocks |
| Add to the list | Keeps what is there and adds (labels, components, versions, assignees) | lists |
| Count up by the value | A number field plus the value (1 when empty) | text blocks on a custom field |
| Fill it only if it is empty | The value goes in only when the issue's field holds nothing (#126) | every field |
| Leave it as it is | The field is not touched | every field |

A `comment` field adds a comment, on the new issue or on the one updated. *Vote* (Jira) and *👍* (GitHub) can go
with an update; one the service refuses (Jira refuses a vote on your own issue) is said, not a failure. The connector
reads the issue once, and only the fields that are added to, counted or filled only if empty, then sends one `PUT` (Jira, with `update`
operations for lists) or `PATCH` (GitHub, with the labels and assignees added by their own call); the share's
progress records it, so a retry does not add the text twice. A layout saved before 0.7.1 says none of this, and does
what it did: the description becomes a comment on the issue picked.

**What Jira requires for an issue type.** For a new issue, the window asks Jira which fields its create screen requires for
the issue type picked in the project picked (`createmeta`, through the button: the list `required:PROJ/10001`),
less those with a default value and those a field fill sets. A required field no block sends, or sent by a block
still empty, is named beside the button, which stays grey until it is: *Jira needs "Component/s" for this issue
type, and no block sends it*. The summary is never missing (the window's title when nothing else). An issue picked
to update, or a Jira that cannot say, holds nothing back. The builder warns about a text, dropdown or tags block
that no sharing button sends, since what is put in it goes nowhere.

**The Jira ticket template, in Jira's order.** One dropdown holds the path (#136), on one row, its steps side by
side (#145): the project, then its issue type, then the parent the new ticket goes under (*No parent* first; the level above the issue type: an epic for a story, a
story for a sub-task; yours first, then the open ones of the project; a key can be typed, `parents:OOP/10001`). Then
what lives in the project, each list waiting for it: the *Ticket to update* (the project's tickets: yours, assigned to you or looked at lately
first; typing a key, `OOP-12` or `12`, or words searches the whole project), the assignee (who can be assigned
there, *Me* first) beside the priority, the team beside the components (0.9.4), then the summary, the description
(where it was seen, the page as a link when there is one, then *Steps to reproduce*, *Expected*, *Actual*), the labels
and a comment. The computer's details (program and its version, window, project, page, when with the time zone,
system, language, processor, memory, graphics card and driver, screens) go in Jira's own **Environment** field, one
line each, a line left out when its value is not found. Only the path where the ticket goes is in order (project, issue type, parent),
each step starting on the last one used after the same choices; nothing else waits. A separate *Parent issue*
dropdown (the `parents` list, after the project and the issue type) still works, the team picked listed first.

**The parent (#140).** The parents list starts on *No parent*, then *New parent issue*, then the parents: yours
first, then the project's open ones, or only yours when the layout asks (*Lists* in the builder: the list's
`scopes`, asked as `parents:OOP/10001?@scope=mine`). *New parent issue* (`@new`) makes the parent before the ticket:
the first issue type one level above it (an epic for a story, a standard type for a sub-task), named as typed in the
box under the choice (`@new:<name>`, #146) or else with the ticket's summary, with the ticket's assignee, team and
components and a description saying it was made with the ticket, what its screen refuses left out; its key is kept in the share's progress,
so a retry makes it once, and it is never remembered as a choice. On a ticket that is there, no parent is made.
A value Jira refuses for a field the ticket can do without, which its create screen does not tell (a parent its plan
does not allow, Jira Free: *You need to have Premium subscription to set parent to a work item of this type*, #153; a
component the project does not have, 0.9.3), is left out of a new ticket and of an update: the rest goes, and the
window says which field and why, naming the new parent when one was made. Only a refused project, issue type, summary
or description fails the share.
A sub-task's parent is one level above it, and Jira's create screen says when one is required.

**Jira pictures on an update.** Jira shows `!name!` from the first attachment of that name, so before an update the
ticket's attachments are read and a picture whose name is taken is sent as `screenshot-2.png`, `-3`…, the text
pointing to it (#135). The names are kept in the share's progress: a share tried again uses the same ones.

**Similar open tickets.** A list can be narrowed by what the window holds without waiting for it
(`ListSpec::filters`): the window asks for it again as `<list>?@labels=crash,gpu;components=10001` a moment after
those blocks change, and lists what comes back first. *Ticket to update* is narrowed by the issue type, labels,
components and versions the button would send: Jira's open tickets of the project that have them all (each list
field by any of its values) come first, under *Similar open tickets*, then the person's recent ones. GitHub's
*Issue to update* does the same with the labels picked, and searches the repository by number or words.

A field the project's create screen does not show (a team-managed project
often has no Environment or Priority) is left out and the ticket made anyway, the person told which; what the
Environment held goes below the description.

**People and teams on a large site.** Jira takes a range of users first and only then keeps those who can be
assigned, so a page of 50 can come back nearly empty on a site of thousands: the widest range Jira allows is asked
(1000), the first 50 found kept. With nothing typed, *Anyone* lists *Me* alone. Teams are searched through
Atlassian's own Team field, found by its exact type (a Tempo or plugin "team" field is not it); several words
typed find a team whose name has them all, in any order.

</details>

<details>
<summary><b>The page or chat shown</b></summary>

`{app.url}` is the address of what the program in focus shows, and `{app.link}` the window's title as a link to it,
written `[title](address)`: the formatted text sends it as each service writes a link (Jira `[title|address]`, Slack
`<address|title>`, Teams a link, GitHub, Discord and Reddit as written, X, Bluesky and Instagram `title (address)`).
Without an address the link is the title alone. It is read only for a layout that uses one of the two values, and
for at most 0.8 s (`core/capture/src/address.rs`):

| Program in focus | Where the address comes from |
|------------------|------------------------------|
| A browser (Chrome, Edge, Firefox, Brave, Opera, Vivaldi) | Its address bar, through UI Automation (Windows). Chrome's hidden `https://` is put back; a search being typed or a browser's own page gives nothing |
| An app built on a web page (Discord, Slack…) | The address of that page, which its document gives UI Automation (Windows): `https://discord.com/channels/…/…` is the channel in focus. Only a full `https://` address that names what is shown is kept |
| Teams (the app, or Teams in a browser) | Teams' page is the same for every chat, so the link is asked of a signed-in Teams connection: the chat whose topic or people, or the channel whose name and team, the window names (Microsoft Graph's `webUrl`, at most 3 s). What it names: its title, then (Windows) the chat selected in its list and its headings, read through UI Automation, for a title that says only *Chat* (`address::shown_names`, 0.9.4). A group without a topic is matched by its people's first names. Without a Teams connection, or when none matches, the window says the link was left out and why; the builder says it under a text that uses the link. Works on Linux too, from the title |

Linux gives no accessibility interface of other programs to an ordinary one: there, only Teams (through its
connection) gives a link.

</details>

<details>
<summary><b>Lists the service searches (people, teams, labels, components)</b></summary>

A list too long to send whole is one the connector marks as searched (`ListSpec::search`). The window's dropdown,
and a Tags block's list, asks again as the person types (after a quarter-second pause, as `<list>?<typed>`; those answers are not kept in the
list cache), shows what came back as it is (a person found by e-mail too), and keeps the choice listed while other
names are searched. Jira's: `users` (anyone, *Me* first: `@me`, the person signed in, put in when the ticket is made),
`assignable_users` (who can be assigned in a project; without a key, everyone), and `teams` (through the Team
field's own search: its value is the team's id), `labels` and `components` (a project's, by name; before a project
is chosen, the site's), and *Values of a Jira field*: the builder lists the site's own fields by name
(`fields`, searched as typed: Platform, Severity, a second labels field…), and the block then offers what Jira
suggests for that field (`suggestions:customfield_10050`) and sends it in that field, a select as its option, several
as a list, a person by account (#115, #116). A list read for a project picks the project by name the same way
(`ListSpec::param_from`); a key can still be typed. The rest are read whole, every page: Jira's
projects, GitHub's repositories, labels and people (ten pages of 100), Slack's channels, Reddit's subreddits. Nothing
of a list is kept on the computer but the last five choices of each block. The builder's Assignee of the Jira
templates starts on *Me* each time.

**A block sends what its list is for.** A dropdown or Tags block whose list is the one list of a field of the
service is sent in that field by its button without a mapping (Jira's Teams in its Team field, Components in
Components), unless the button sends it elsewhere or *Not sent* is chosen for it (kept as a mapping to no field). The
builder says so under it. Jira's Team field (the team's id itself, #121) and a custom field that holds several words are sent as Jira
describes them (`/rest/api/2/field`), by their key, with nothing to set up.

</details>

<details>
<summary><b>Debug mode: CargoFrame reporting a problem in itself</b></summary>

Off by default (*System*). While it is on, each window says what it shows when something changes (a click, the
focus, the window coming forward), read from the page itself: its title, the tabs open, the section and the control
in focus, the guide and its step, the layout and the block (`ui/src/lib/debugView.ts`); nothing is sent while it is
off, and a window open when the mode changes follows at once (the `debug-changed` event). A capture whose program in
focus is this CargoFrame (its process, so the form of its path does not matter) gets `{cargoframe.where}` (window - page - tab - section,
as the issues are titled), `.window`, `.page`, `.tab`, `.section`, `.focus`, `.guide`, `.layout`, `.block`, `.rules`
and `.version` (a dash for what was not on screen), and its first Files block the layout on screen as saved, the data
rules, the settings and the last 256 KB of the log, ticked (`app/src/debug.rs`). The template *CargoFrame bug
report* (GitHub, offered in debug mode only) is the GitHub issue with its title, description and labels made from
them: a title that starts with `{cargoframe.where} - `, a description with *What happened* and *What was expected*,
the screenshot, and a table of where it was, what was in focus, the layout, the block, the guide, the data rules,
the system, processor, memory, graphics card and driver, and screens; labels `bug`, the program, the page and the
version. A capture of another program with this layout still says where it was seen: `{cargoframe.where}` is
then the program and its window (`ms-teams.exe - Chat | Microsoft Teams`) and `{cargoframe.version}` the version;
the rest, about CargoFrame's own windows, is empty. Setting it up is one button under the switch, *Set up the bug report*: the layout for the GitHub connection
(the only one, or the one chosen) and the shortcut *Report a CargoFrame problem* on Ctrl+Alt+Shift+F12 (F11, F10 when
another shortcut has it), both kept as they are when pressed again. `{system.…}` and `{cargoframe.…}` are written in
the short form like the capture's own values (`core/context/src/template.rs` lists the groups).

**Check this PC**, under the switch, tries on the PC itself what CI cannot: the computer's details, a
screenshot of every screen, the apps CargoFrame uses, a 3-second recording, the sign-in entry, the credential store
(a token kept and read back), the shortcuts, the settings folder and the web view, each timed, with a mark (works,
works with something to know, does not work). The report is kept in the log folder (`pc-check.md`), and the next bug
report attaches it (`app/src/pc_check.rs`).

</details>

<details>
<summary><b>Formatting, tables and pictures in the text</b></summary>

A Text block that is a service's message is written with a few marks (`**bold**`, `` `code` ``, `> quote`, `- list`,
code blocks between ```` ``` ```` and tables as `| a | b |`), and `core/connectors/src/richtext.rs` writes them the way
each service wants: Jira wiki markup, HTML for Teams, Slack's mrkdwn, Markdown for Discord, Reddit and GitHub. A table
becomes a Jira or HTML table, a Markdown one, or aligned lines in a code block where the service has no tables
(Slack, Discord). In the window and in the builder a table is a grid to type in, with ＋ for a row or a column and ×
to take one out: every column and every row has one, the header row too (the next row takes its place), and the last
one left takes the table out of the text. A table's cells are `tw-cell`, and only cells of the box's own tables count
as cells (the window's layout has cells of its own). A paste comes in as plain text, through the paste event.

**The marks are never shown** (#167): the box draws bold, italic, underline and code with their `**`, `*`, `__` and
backticks kept in the text but hidden, and the caret never goes inside them (`pointAt` steps to the side that is
shown). Deleting and typing over a selection are done on the text, not by the browser (`deleteIn`): the hidden marks
are stepped over, a mark goes with its last letter, a mark cut in two keeps its ends, a value goes whole. **Enter**
(`newLine`, #174) puts the break outside a mark at its first or last letter, and inside one closes it before the break
and opens it again after, the spaces at the break outside, so the words keep their formatting on both lines; a list
or quote goes on after it. What is sent is the same text with its marks.

**How a value is written.** `{name}`: `{map}` is the value `map` read from files, `{app.exe}` a value of the capture.
A file written before 0.9.4 (`{{rule.map}}`, `{{app.exe}}`) is rewritten that way when it is read, its old file kept
beside it, and so is an older export when it is imported (`template::modernize`, #178); a custom API's body keeps
its double braces (`{{map}}`), single ones being JSON's. Single braces stay as written when what is inside cannot be a value,
so Jira's own `{code}`, `{noformat}`, `{quote}`, `{color:red}`, `{panel}` and the like, numbers like `{0}`, JSON and
names with spaces are left alone; a value cannot be named like one of Jira's (`core/context/src/template.rs`). Values
are filled in once and never read again, so a value holding braces stays as it is. A custom API's body reads only
`{{name}}`, as JSON is full of braces. In the builder, typing `{` offers the values, and *Values* shows a text as the
last capture fills it in.

`{capture.screenshot}` and `{capture.recording}` put the picture or the recording **where they are in the text**
instead of as attachments at the end: Jira (`!name|width=100%!`: the file attached once, shown across the
width of the text, in a table cell too), GitHub (the picture shown from the
attachments branch) and Teams (the picture, inline). The builder offers a *Repro | Highlight* table with both. Other
services leave the two out of the text and attach the files as before.

</details>

<details>
<summary><b>Tags</b></summary>

A Tags block holds up to 25 tags (`core/layout` `split_tags`: commas, semicolons and new lines separate them, each is
kept once, case aside, at most 100 characters). It starts with the tags of its list in the layout, where an entry such
as `{gpu}` or `gpu-{gpu}` gives a tag only when the value is found and `{platforms}` gives one tag per part. The window
offers the last five used in the block and, when the block names a list of a connection (Jira's labels, components
or versions, a repository's labels; a list that needs a project key takes it in the builder), opens that list on a
click to pick several, narrowed while typing; a list the service searches (Jira's labels and components) is asked again as it is
typed, with the project chosen. A sharing button sends them in a field, as several values: labels for Jira
and GitHub, `hashtags` for X, Bluesky and Instagram (added at the end of the post, the text cut first so they stay),
`tags` for Slack, Teams and Discord (a last line, `**Tags:**` followed by each in code marks). The Jira and GitHub
templates start with a Labels block. `cargoframe open --set labels=crash,gpu` fills it from another program.

</details>

<details>
<summary><b>How "where to post" works</b></summary>

One dropdown per connection, as a **path**: server, category (optional), channel or forum, then a **thread or post**
inside it (*New* first, then the ones used before, the listed ones, or a pasted link). Long lists are searched. The
window starts on the last path used and lists the last five (values and labels only, kept per layout and block).
Discord webhooks cannot list threads, so a thread reply goes through the webhook of the thread's own channel.

A path has as many steps as the service offers (`DropdownBlock.deeper`, a list since 0.9.3; a file from before has
one step written on its own and is read as a list of one). The connector says what is inside each list
(`InsideSpec`: the next list, the field it fills, its name; whether it may be left empty is that list's own, below):
Discord's channels go on to their threads; Jira's projects to their issue types, and those to the parents
(#136). In the builder, *Go on to the …* turns on each step after the one before. In the window each step appears
once the one before has a choice, asked as `<list>:<choices so far between />`; a step that must be chosen starts on
its first entry, one that may stay empty on its entry for nothing, and a step left empty ends the path. Each step
fills its field by itself and counts as sending it (Jira's issue type), and remembers its last choices under the
choices before it. A step chosen again starts the steps after it over (#145). The steps sit side by side, each at
least 150 pixels wide, wrapping when the block is too narrow; the layout's `stacked` (*Steps one under the other*)
puts them one under the other, each a row of height (`ui/src/capture/blocks/DropdownBlock.svelte`).

**Whether a list may be left empty** is the list's own (`ListSpec::none`, its entry for nothing; `free`, whether
something typed is kept; `scopes`, the narrower lists a layout may ask for; `helper`, a list only there to pick another
list's value, Jira's fields, which the builder never offers for a block), the same for a step of a path and a
dropdown of its own: *No parent*, *No team*, *Default priority*, *New ticket*, *New message or post*. A block the
layout makes optional (*Allow no choice*) shows *None* and keeps what is pasted. The window's view carries it
(`DropdownState::none`, `free`), and such a dropdown starts empty unless the builder set a choice. A second dropdown
for a list the path already holds, with a value of its own or not (`issue_types:OOP` beside the project's path), is
refused in the builder and named in the window; the path stays, whichever block comes first (#141).

**A list's name** is short and plain, the same in every connector and pack (*Issues*, *Parent issues*, *People*,
*Labels*, #147); how it is searched is not in it: the builder says under *List* when the service searches it as it is
typed (`ListSpec::search`).

</details>

<details>
<summary><b>On Wayland</b></summary>

Wayland lets no program listen to keys, read the screen or ask which window is in focus, so CargoFrame goes through
the desktop for each. The program checks which desktop it is on and picks the way by itself.

| Desktop | Shortcut | Window in focus | Screenshot | Recording | Paste into Claude |
|---------|----------|-----------------|------------|-----------|-------------------|
| **GNOME** | Written into GNOME's keyboard settings (Custom Shortcuts) | XWayland programs only | Portal | Portal + GStreamer | Message left on the clipboard |
| **KDE Plasma** | The portal's shortcut service (KDE asks once) | A short KWin script | Portal | Portal + GStreamer | Message left on the clipboard |
| **sway** | Bound live over sway's IPC | sway's IPC | `grim`, else portal | Portal + GStreamer | `wtype` |
| **Hyprland** | Bound live over Hyprland's IPC | Hyprland's IPC | `grim`, else portal | Portal + GStreamer | `wtype` |
| **Others** | Settings shows the command to add | XWayland programs only | Portal | Portal + GStreamer | Message left on the clipboard |

- **Shortcut.** The desktop runs `cargoframe open --trigger <id>`, and the running copy takes it over. CargoFrame only
  changes the shortcuts it made (GNOME: the ones under `cargoframe-`); uninstalling removes them. A shortcut is what
  the desktop takes: modifiers and one key (a combination of more keys is refused with that reason).
- **Focus.** Window places are scaled from the desktop's logical pixels to the picture (scaled screens). Without a
  focused window the whole screen is captured, and the window says why.
- **Recording.** The portal shares a screen (the desktop may ask which, once: the choice is remembered), GStreamer reads
  it (`pipewiresrc`), and ffmpeg records it as on other systems. The window in focus is cut out when it is on that screen.
- **What it needs** is listed on the System page: the desktop portal (or `grim`), GStreamer with its PipeWire plugin
  for video, and `wtype` on sway and Hyprland.

</details>

<details>
<summary><b>Video</b></summary>

`core/video` runs **ffmpeg** (the one optional program) into a ring of short segments, so the last seconds are kept
(15 by default, at the screen's own height unless *Largest height* says otherwise). **What it costs the program being recorded** is kept low by default: on Windows the graphics card's
copy of the screen (Desktop Duplication) is used for the main screen, and GDI (which copies the screen slowly through
the processor) only for what that copy cannot see (another screen, the whole desktop of several screens) or when it
fails; a hardware encoder (NVIDIA, Intel, AMD; VAAPI on Linux) is used when it encodes a test picture on this PC, x264
otherwise; the picture is converted once, to the format the encoder takes; ffmpeg runs below normal priority, so a
busy computer drops a frame of the clip rather than slowing the program. What ffmpeg refuses as it starts (a capture,
an encoder, a sound device) is swapped for GDI, software or no sound, and the recording goes on. What ffmpeg can do is
asked once per ffmpeg (and in the background after start when a shortcut records), so a recording starts at once. On
Wayland the shared screen is made smaller by GStreamer before it reaches ffmpeg. The window plays the clip, trims it, crops it (drag a frame, then *Confirm*, as for a screenshot)
and draws marks on it with the screenshot's tools (pen, square, circle, arrow, text; colour and size); ffmpeg cuts the
export and lays the marks over it.

While recording, a red outline around what is recorded and a red dot blinking once a second (in the corner chosen in
*Recording*) say so. They are drawn by the system itself, not a web page: on Windows they are left out of every screen
capture, on X11 they sit outside the recorded window; Wayland gives no way to draw them. If the focus moves to
another program during the recording, the program used longest names the capture and its project folder is the one
read; the window says which programs were used. Sound: on Linux PulseAudio's monitor of the default output; on Windows WASAPI loopback (everything played, or
only the program in focus) fed to ffmpeg locally, and the microphone heard by CargoFrame itself and fed the same way
(0.9.5, #204): ffmpeg's DirectShow would hold it alone, so typing by voice and the recording share one open
microphone (`cargoframe_voice::tap`), each hearing all of it; turning typing by voice on or off never touches the
recording. Linux shares its microphone already, so ffmpeg asks PulseAudio for it. A missing device is left out and
the notification says why.

**Continuous recording** (*Recording*, off by default): holding any shortcut for two seconds asks to record all the
time; holding one again stops. While it runs, a press of a video shortcut opens that shortcut's window with the last
seconds, copied from the ring while ffmpeg goes on, and the recording carries on; any other shortcut does what it
always does. The whole screen is recorded, so the focus can move: the red outline follows the window in focus, and a
layout that records the window in focus opens cropped to the one in focus the longest in the clip (the person can
change or remove the crop). With the setting on, a shortcut acts when it is let go, so a hold can be told from a
press; the tray menu starts and stops it too, which is the way on Wayland (the desktop does not say when a key is
let go).

**Keys pressed** (a switch on the Video block, off by default): while it records, the keyboard is asked fifty times a
second which keys are down (no hook into other programs), and the presses are kept in memory with their time. Keys
close together make one line ("hello ⏎", "Ctrl+S") shown from each press until 1.5 s after the last; the window plays
them over the clip where the person drags them, and the share lays them over the sent picture at the same times
(black letters, white outline). Not on Wayland, which does not show other programs' keys.

**The time** of each moment, on the computer's clock (2026-11-12 14:03:27), is shown over a recording when the Video
block says (*Time* above it hides it or shows it again; the window offers Time only then, #166), moved and taken off
like the keys, and is sent the same way.
A **Log viewer** reads the time each line was written and can keep the lines written during the recording (a few
seconds either side), around a screenshot, or between two times (typed, or *Start here* and *End here* on a line
picked); times without a zone are the computer's, or UTC when the block says (Unreal Engine's logs). The time is found
by itself; for a log that writes it its own way, the person **selects the time in a line**, as with a value, and the
format is worked out from it (`2026.11.18-14.32.05:123` gives `YYYY.MM.DD-HH.mm.ss:SSS`; day and month in the order
they can only be in, or as the computer writes them) and checked against the selection. A format can also be written
(`[YYYY-MM-DD HH:mm]`, `MM_DD_HH_mm_ss`; `#` for a counter), set by a data rule for the file it finds ("if Game.log is
found, its times are `[YYYY_MM_DD] HH:mm -`") or by the block; the last one used for a file of that name comes back
next time. **While the clip plays**, the lines follow it: those written up to the moment shown, the newest coming in
at the bottom as it plays (a switch turns it off).

**Several screens:** a recording is kept to about the main screen's pixels (between 720p and 4K, 1440p
when the main screen is not known), at most 3840 × 2160, its shape kept, never enlarged, with the cheaper bilinear
scaler: one scale filter does the height setting and these limits (`recorder::fit_filter`). Three 1080p screens
(5760 × 1080, more than hardware encoders and Windows' own player take) are recorded at about 3324 × 622, so a slow
PC keeps up.

**A window that is moved** (*Recording*, off by default): a recorded region cannot move, so with this on the screen
the window is on is recorded and the window's place is noted ten times a second; the clip opens cropped to the window
and the crop slides with it, in the window and in the sent clip. A crop set by hand stays put; *Follow window* follows
again. The screens are read every five seconds, and the red outline is hidden while the window moves and drawn again
once it is still (a quarter of a second), so following costs little beyond the larger picture to encode.

**ffmpeg** can be downloaded from *System*: the build ffmpeg.org links to (BtbN on GitHub, GPL, the newest
release branch for Windows or Linux), checked against the checksums published beside it, unpacked into CargoFrame's
own folder (`tools/ffmpeg`, no administrator) and used before any other ffmpeg. The line offers the newer build when
there is one.

**Saving in Settings** is automatic everywhere a change is made in place (layouts, shortcuts, connections,
preferences, recording, files): nothing says *Saved* or *No problems*; a save that fails is tried twice more
(`write_atomic`: a file held a moment by an antivirus or the indexer) and only then said, where it happened (#171).

**Shortcuts of any keys:** the system shortcut library (`global-hotkey`) takes modifiers and one key it
knows; a shortcut it can take still goes through it. Any other (several keys, the number pad, `<>`, media and
browser keys…) is watched by CargoFrame: `core/keys` reads the keys' state every 25 ms (`GetAsyncKeyState`, or the X
keymap) on a thread that exists only while such a shortcut does, and fires once when the last key goes down with
the modifiers it does not name up.

</details>

---

## 3. How it is used

### From install to first share

```mermaid
flowchart LR
    I[Install<br><i>one button</i>] --> R[Tour of CargoFrame<br><i>starts by itself,<br>can be skipped</i>]
    R --> C[New connection<br><i>or Save locally</i>]
    C --> L[Layout from<br>a template]
    L --> T[Shortcut:<br>keys + layout]
    T --> P([Press it anywhere])
```

### The Settings window

The first start of a version by the person (a new install, or an update; not a start at sign-in or by another
program, which stays in the tray) opens Settings on the **tour of CargoFrame**: one look at
each page, in the order a capture goes through them, then what can be turned on or off (the recording sign, the
notifications, the safe folder, export and import, the language, updates). *Skip the tour* ends it; *Guides* starts it
again. The window has a minimum size so a page never scrolls sideways (a long line of a file scrolls in its own box,
and names too long are cut with an ellipsis). Each page has an icon in the sidebar, and a plain arrow at its foot
folds it to those icons (0.9.5, #184, #185, #200): centred, a line in place of each group's name so every icon stays at
its height, the logo alone at the top, a magnifier for the search, and at the foot the arrow (pointing right now)
above an open book for the guides; each of the three unfolds it (their names on hover). Unfolded, the arrow is its
own line (*Fold the sidebar*) above *Guides*, which carries the same book. No strip is kept on the sidebar's right
for a scroll bar; a thin one comes over its edge when the window is too short (#199).

The sidebar follows that order, under a **search** box (Ctrl+F): while it has words, the sidebar lists only the pages
and settings that have them (a click opens the page and lights the setting up), and the sections of the page shown
that do not are greyed out; × clears it. Each thing is set on one page only; **Guides** at the bottom walk through any setup by
opening the page, outlining the field and saying in one sentence what goes in it. One of them, *Connect a service*,
shows where the services are; each service's own guide is the *Guide* button of its connection's card, which opens
the card and walks through what that service needs.

| Group | Page | What it holds |
|-------|------|---------------|
| Get started | **Connections** | Two tabs. *Connections*: a card per service captures go to, with its logo, its accounts as tabs (#101), and on its right *Edit* and *Test* (or *Sign in*) while closed, then **＋** (another account, once the one being added is saved with a name) and *Guide* in *Edit*'s place, *Test* and *Sign out* while open (#103); *Edit* opens the account shown in place, its settings and its token or sign-in saved as they are typed, *Done* (with *Saved as you type* beside it) or a click elsewhere closing it, *Delete* at the other end of that row removing that account, or the card with its last; *Guide* walks through that service's setup on the card (Claude's card holds its pinned chats). *New connection* (the page opens on it when there is none): your own API on one line, a search and a sort (favourites, name A–Z or Z–A, installed or not first), then one list that scrolls in its box, like a store (#99): every service with its logo (a pack's icon; for the program's own, a file in `ui/src/assets/services/`, none in the repository, else its initial in its colour, #104), none installed in a new copy, the program's own with *Install* (recorded in `general.json`; one with an account counts as installed) and the connectors to download, asked for when the tab opens, with *Download* or *Update*; each with a star, how many accounts use it, and *Uninstall* (a service of the program's own once it has no account; not a pack the build came with, *Comes with this copy*); what the organisation does not allow is left out, and a list that cannot be had says why, with *Try again*. Picking one opens its card in the first tab, or a new tab of its card when it has an account |
| Captures | **Layouts** | The window a capture opens, block by block. Its name, *Save as copy*, *Delete*, the shortcuts that use it and a gear (how other programs fill it: the whole `cargoframe open` call for this layout, every block by its id, #172) share one line; under it, only what is wrong with the layout (nothing when nothing is, #171). The blocks to add are one line of chips over the grid (#170). Every change is saved as it is made, with no button: after a short pause, and at once when the person leaves the layout in any way (another layout, another page, the window); a layout with no name says so and waits for one; a template becomes the person's own layout at its first change, where they are; the organisation's layout is saved only as a copy. Ctrl+Z and Ctrl+Shift+Z (or the two arrows that start the grid's toolbar) go back and forth through its last 50 changes, kept per layout while Settings is open; in a box being typed in, Ctrl+Z is the box's. Picking a block changes nothing in it (a list without its value is shown, never written). (Copy, Paste, Duplicate and Delete over the grid, or Ctrl+C, Ctrl+V, Ctrl+D and Delete on the block clicked; a copy can go in another layout while Settings is open; a tab locked in the Tabs block's properties (a lock beside each tab's name there) keeps its blocks where they are and takes none, and is greyed on the grid while still opening), on a grid of 12 columns or more (up to 24: *Columns ＋* adds one on the side and the window opens wider), and what each sharing button sends (for Jira and GitHub, what each block does to an issue that is there, and a vote or 👍; for every button, the blocks that must be filled before sharing), with a *Fill fields* tab (steps that fill a field of the service on each share); a Tabs block holds 2 to 5 tabs (its names stick out of the side chosen, a click opens one, a block dropped inside goes in the tab open, and the grip at its top right picks and moves it even when a block fills the tab); a Text block's starting text is written with every value listed on its right, searchable, the most used first |
| | **Shortcuts** | *Add a shortcut* on the title's line, the new one's form at the top and each shortcut edited in its own card (#110, #111), saved as it is changed (a new one once it has a name) and closed with *Done* (#173); the keys and the layout each opens (held together in the box: Ctrl, Alt, Shift or Win with up to three others, any of them; the box says when a key cannot be used); what a press makes (a screenshot of the program, the screen or all screens, or a recording) |
| | **Data parsing** | Two tabs. *Values*: each value with where it is read, how, what the last capture gave and the layouts using it; *New value: select it in a file* shows the last capture's text files (or ones opened or dropped on it; a tab's × closes it, and what is opened or closed stays so until Settings closes), a search like Ctrl+F, and turns a click or a drag into a way to find it again (grips at the selection's ends widen or narrow it; *＋ Add a next part* joins a text found after it, such as a stream and its encoder a few lines below), with what each file gives (the panel beside the file always stays in sight); a value opens to its files (the newest or all; empty or a text when none has it), and values *made from other values*; *Filled in by CargoFrame* lists the capture's, the program's and the computer's values (`{system.os}`, `{system.gpu_driver}`…) with what they are here. *Files*: the files read (one dropped on the page starts a new value in it), each added to the window's files or not, with its lines' time format and its values |
| | **Recording** | What shows on screen while recording (the outline and dot), how long a clip is, continuous recording, following a window that is moved, where ffmpeg is, capture and compression (Automatic picks the cheapest that works), a 5-second test |
| CargoFrame | **Preferences** | Language (its dropdown on the title's line; the computer's by default; English, French, Spanish, Italian, German), appearance (theme, accent colour, *Backgrounds* in five steps from *Softest*, flat, to *Deepest*, the page and the wells well apart from the sections, 0.9.5, #193; *Small animations*, on unless turned off or the system asks for less motion, #194), *Typing by voice* (its switch on the title's line, nothing else shown while off, #189; the microphone, the computer's default or another, #188; *Reduce background noise*, on by default, #196; the model that listens with *Download* and *Remove*, like a connector, named by what it is for: *Fast*, *Balanced*, *Accurate*, #191; the language spoken, the windows' by default, another, or guessed; writing it in English; #182), notifications (each kind on or off, with a link to the recording sign), starting with the computer (the person's own sign-in entry; an older copy the machine starts instead is named, with *Stop the older copy*) |
| | **Files & backup** | When a share fails (the folder for saved zips, retries), export and import of layouts, values, field fills and connections (a connection without its token or sign-in, which stay in the password store, nor who signs in: no e-mail, handle, personal key a pack marks `personal`, signing header or credentials in an address, 0.9.4; the import takes it without them and asks for yours; and deleting the items ticked, after naming them and the shortcuts they leave with no layout), what is kept on this computer (clear each kind, forget the remembered choices) and *Reset CargoFrame* |
| | **System** | The apps CargoFrame uses on this computer (ffmpeg, sound output, Claude app, `xdotool`) with one install button (the sidebar shows how many are missing) and ffmpeg's own *Download* / *Update* button, updates and the version (checked against the installer under either of its names, once a day after a day has passed when that is on), the license with a link to the source, *Performance* (windows kept ready first, then which windows hold memory and the last timings, each green within its target, orange over it, red over five times it, in the accent colour when it has none), *Debug mode* (off: see *Debug mode* in §2; with it, *Set up the bug report* and *Check this PC*) |

| Connections | Layout builder | Shortcut |
|:---:|:---:|:---:|
| <img alt="Connections page" src="images/connections.png" width="280"> | <img alt="Layout builder" src="images/layout-builder.png" width="280"> | <img alt="Shortcut form" src="images/trigger-form.png" width="280"> |

### The CargoFrame window

| Element | Behaviour |
|---------|-----------|
| **Screenshot** | Its tools are a row of icons above the picture: select, crop, pen, square, circle, arrow, text (bold, italic, on a box; click a text to change it), hide; colour and size. The layout can turn any of them off (*Tools in the window*), and they are then not shown. *Select* picks a mark already drawn: a dashed frame with a dot at each corner; dragging inside moves it, a corner stretches it, with Ctrl held it keeps its shape (a text grows with its height; a line keeps its thickness); the arrows move it, Delete removes it, a double-click on a text writes in it. A move, a stretch, a removal and a text changed are each one step for undo. *Hide* pixelates the part dragged over from the picture itself, with blocks of at least five strokes and a third of the part's smaller side, so nothing finer than a block is left in the file sent. *Read text*: drag over text on the picture, the lines found are marked; copy them all or click the ones to copy, *Hide them* (each line its own mark, one undo each), or *Try again* to read it another way |
| **Video** | Its tools are a row of icons above the picture, like the screenshot's: crop (drag a frame, *Apply crop*), marks drawn with the screenshot's tools (*Select* among them, the same), the keys pressed (dragged where they go, × takes them off, the keyboard icon brings them back), the time of each moment (the clock), *Follow window* when the window was moved, *Take screenshot*, *Reset edits*; each icon is named on hover. Under the picture: the trim handles and what is kept. *Also take a screenshot when the recording ends* is set in the layout, and so is each tool offered (*Tools in the window*: crop, each mark tool, keys, time, follow window, take screenshot; keys and time only when the Video block shows them, #166) |
| **Text** | A box with formatting has **Value** beside its buttons (#168): a search of this capture's values (what each is, as Settings describes it, and what it is here), the one picked put in the text as it is; the screenshot or the recording by its place (`{{capture.screenshot}}`), shown in the box by its name as one piece and placed there when sent. A *Screenshot name* or *Recording name* block names the picture or the clip, wherever it goes (`{capture.date}_{project.name}_Screenshot` → `2026-12-08_Game_Screenshot.png`; a sign a file name cannot hold becomes `-`; empty: `screenshot.png`), and a *Zip name* block the zip saved here. A box that is a service's message (set in the builder, *Sent in*) shows its formatting as it looks: bold, italic, underline, code, quote, lists, code blocks and tables as grids, with buttons and shortcuts limited to what those services show; values (`{map}`) filled in, a value not found left out. The box keeps at least one line; *One line high* keeps it at that |
| **Dropdown** | Lists from the service, remembers the last five (from the moment one is chosen); starts on the last one used, else on the choice the builder's *Starts on* picked from the list (#122), else on the first; one that may be left empty (its list says so, *No parent*, or the layout makes it optional, *None*) shows that entry first and starts on it; the service's own groups stay beside *Recently used*; a list that comes after another choice waits for it; "where to post" is a path, its steps side by side; a choice that makes something new (*New parent issue*) has a box for its name under it |
| **Files** | The project folder's files, or the subfolders of it the block names (several, separated by commas: `logs, build/out`); the ones matching the block's patterns (like `*.log`) are ticked in advance. **＋** adds files by hand: each is copied into the capture at once, listed under `added/` and ticked |
| **Tags** | Like Jira's labels: chips with ×, Enter or a comma adds one, at most 25. Started from the layout's list (each entry may use a value, left out when it is not found), the last five used offered under the box. With a list of the service (labels, components, versions), clicking the box opens it over the blocks below: several are picked one after the other (by name), typing narrows it, the arrows and Enter pick. Sent in a field that takes several values |
| **Log viewer** | A file the window offers, line by line: a search keeps the lines with its words (case aside, marked), a line picked is shown whole to copy, *Copy all* copies what is shown; the expand icon opens it large, in the middle of the window over a dimmed one (the cross, Escape or a click outside closes it). It has no background of its own until opened large. Large files show their last 4 MB. A button at the start of the search row turns it from the text search (shown first) to a time search (its icon is the search it turns to: a clock, then a magnifier) that keeps the lines written during the recording, around the capture, or between two times (typed, or set from a line picked: *Start here*, *End here*; UTC when the block says); the time of each line is found by itself, or read the way a time **selected in a line** is written (the format is worked out from it; selected in the text search, it is offered), or a format written by hand (behind the button that shows how times are read), set by a data rule for its file, by the block, or last used for a file of that name; both keep applying, and the button shows a dot while the other one is on. While the clip plays, the lines written up to the moment shown are shown, the newest coming in at the bottom. Nothing of it is sent |
| **Tabs** | Like a binder: the names on the top (or the bottom, left or right), the blocks of the open tab under them. A click (or the arrow keys) opens a tab; the blocks of the others are only hidden, so what is typed or edited in them stays and is sent. A tab's name lights up while a hovered button sends something in it. Each tab has its own rows, so a tall block in one leaves no gap in another; the block is as tall as its tallest tab (#144) |
| **Sharing buttons** | Up to five, in the service's colour; a button can send to several places (#134), set in its tabs in the builder (**+** adds one, **✕** removes it; each has its own *Share to*, fields and fill fields), shown as one button with a dot for each other place, sending to each in turn, with a box under each block per place; a new press sends only the places that did not go; a button with blocks that must be filled stays grey, the header's line saying what is missing (#150) and its tooltip too; a label too long for its button is cut with an ellipsis and is whole on hover. One dot per button at the end of each block's first row (its title, or its tools) says which button sends it: full = sent, an empty ring in the button's colour = left out (a click switches it), dashed = cannot take it, an outer ring = required, a number when two buttons go to the same kind of service. A block with no first row has them on its top edge. Hovering a button or a dot rings what each block it sends holds: the picture of a screenshot or a recording, the box of a text, not the block's title or tools |

<img alt="The CargoFrame window with a recording" src="images/capture-recording.png" width="640">

**The header's line** (#137) says what the window does and what came of it, beside the title, in place of the bar
the bottom of the window had: before a share, what must be done first (*Write the prompt first.*), or what holds a
button back (*“Summary” needs a value*, its warning icon listing everything missing per button, #150); while sharing, a
spinner and a short text (*Preparing what is sent…*, *Sending to Jira… (1/2)*); then the result, with an error icon
for what did not go and a success icon for what went (nothing sent: only the error; all sent: the success; some:
the text, the error, then the success), and *Open* when one link was made. A click on an icon shows the details
across the header (each place, its message or link, where the copy went, *Reconnect…*, *Close*); a click anywhere
else or Escape hides them. On a narrow window the line goes under the title (`ui/src/capture/ShareStatus.svelte`).
A text longer than the line is cut there, never making the window wider: the details hold it whole (#153).
The icons, here and on the chips, are solid (a filled circle, a bold mark) and pop in, unless the system asks for
less motion (`StatusMark.svelte`, #148).
A button set to *Open what was made* opens each link once everything went, then closes the window when it is set to.

**A block shown only for some choices** (0.9.3): a text, dropdown, tags, files or log block can be shown only while a
dropdown holds one of some values (`Block::shown_when`, *Shown* in the builder): a Components box for each Jira
project, each with its own list and starting tags. Its choices are picked from that dropdown's list (for a path, its
first step: the project) and shown on the block in the grid. Hidden, it is not drawn, needed or sent: the window takes
it out of what its buttons check (`ui/src/lib/shown.ts`), and the share out of its copy of the layout
(`Layout::hidden`, `Layout::without`), so a box for another project never holds a share back. A row only hidden
blocks hold takes no room, unless a block shown beside it has no other row; boxes never shown together may each
send the same field, and two dropdowns never shown together may choose from the same list. Blocks are never laid
over each other for this: each has its cells.

**A larger window** gives the extra height to what can use it: the boxes of text, the picture or recording, the
files and the log. A row that holds a one-line block (a dropdown, a one-line text, tags, a sharing button) keeps its
height, so no gap opens under it in a full-screen window (`ui/src/capture/rows.ts`, `rowGrowth`), and grows to what
the block holds: tags on several lines, the last tags used under the box (#120, #124). Each row's least height is
held by an invisible strut, so a row is the larger of the two, and a window too small for them all scrolls. A block's
title is one line, cut with an ellipsis (#127), and only a label: a click on it opens nothing, only the block's own
box does (#151). Blocks are 8 pixels apart (#149).

**Typing by voice** (0.9.5, #182): with it on in Preferences and a model downloaded, the header has a microphone
button beside the title, where it stays whatever the header's line says (#192; Ctrl+Shift+Space too). It is one
button for every CargoFrame window (#201): on in one, on in all. One thread in the program hears the microphone and
sends each thing said to the window in use (the one in focus, else the one last used), which puts it in its field
last clicked; with no CargoFrame window open the microphone is closed until one opens (`app/src/voice.rs`, `run`). On, the window hears the microphone and, each time something has been said and a
pause follows, puts it in the field last clicked: the words at a text box's cursor (a formatted box too), the closest
choice of a dropdown (written in a sentence, spelled a little differently, or with other accents), the closest tags
of the service's list, or tags as said (*bug, frontend and urgent* is three) when the block has no list; nothing
when no choice is close, the header saying so. The field's choices are given to the model as words it may hear, so
it spells them as the list does. The button turns off when clicked again, or when the window closes or hides.
The sound is heard by whisper.cpp on the computer (`core/voice`), kept in memory until the pause, and dropped as
text; the model loads as the person starts speaking and is let go three minutes after its last use. It is quick
(#190): the microphone stays open while the button is on (nothing said between two sentences is lost, no time goes
into opening it again); a short thing said is heard in a window of its own length, not whisper's 30 s; one pass,
no retry at a higher temperature, on half the processor's threads (up to eight); a pause of 0.7 s ends what is said,
and after four seconds a third of a second does, so a long sentence is written phrase by phrase. The background
noise is taken out before the sound is measured or heard (RNNoise, #196), and a run of words written again and
again is kept once.

Pressing a shortcut while a window is open opens another one (up to ten). *Pause shortcuts* in the tray turns them all
off without deleting anything.

---

## 4. How it is built

```mermaid
flowchart TB
    subgraph Tray["Tray program (Rust, Tauri 2) — always on, no web view"]
        SC[Shortcuts and tray] --> TR[Shortcut runs]
        TR --> CAP[Capture and recording]
        TR --> SES[Session view]
        SH[Share] --> CON[Connectors]
        SEC[(Credential store)]
    end
    subgraph Web["Windows on demand (Svelte 5)"]
        SET[settings.html]
        CW[capture.html]
    end
    subgraph Files["Settings folder"]
        J[(One JSON file per item)]
    end
    SES --> CW
    CW -- commands --> SH
    SET -- commands --> J
    CON --> NET[One HTTP client] --> SVC([Services])
    CON --> SEC
    CLI[cargoframe open] -. single instance .-> TR
```

| Piece | Where | Job |
|-------|-------|-----|
| Tray program | `app/` | Tray, shortcuts, windows on demand, commands, secrets, `cargoframe open` |
| Windows | `ui/` | `settings.html` and `capture.html`, built once, loaded on demand |
| Logic | `core/*` (20 crates) | Everything testable without a display: capture rules, layout, config, rules, connectors, net, video, update, voice (the microphone and whisper.cpp)… |
| Languages | `core/i18n`, `ui/src/lib/i18n` | English in the code; a pack per language (French, Spanish, Italian, German) mapping each English text to its translation, for the program and for the windows. `t()` in both, checked by `scripts/i18n/check.mjs` on every push ([languages](i18n.md)) |
| Installers | `installers/` | Windows NSIS (one button), Linux AppImage and `install.sh` |
| CI | `.github/` | Linux on pull requests; Windows and Linux on `main`; installers; release draft; security audit |

Side effects (files, secrets, network, clock) sit behind traits, so tests use a mock server and an in-memory secret
store. `unsafe` is forbidden outside the platform crates. The modules, one by one: [development plan](development-plan.md#7-modules);
how to change it (remove a service, plug it into another tool, add a sign-in, hide values): [customizing](customizing.md)
and [AGENTS.md](../AGENTS.md).

<details>
<summary><b>Settings on disk</b></summary>

`%AppData%\CargoFrame` or `~/.config/CargoFrame`: `general.json`, `safe.json`, `video.json`, and the folders
`triggers/`, `connections/`, `rules/`, `infotypes/`, `layouts/`. Every file has a `schema_version`, is checked when read,
and is migrated with a backup. **Secrets are never in these files**: they are in the system credential store.
`app/src/cleanup.rs` is the only code that deletes, and only inside CargoFrame's own folders.

</details>

<details>
<summary><b>Safety, performance, testing</b></summary>

| Area | Short version | Detail |
|------|---------------|--------|
| Safety | No telemetry. Secrets only in the credential store. Files read only inside the project folder where a rule allows. Every request is HTTPS to an address the person set. Text from a screen or file never reaches a command line | [security.md](security.md) |
| Performance | Tray-only under 40 MB; capture under 150 ms; each window under 250 KB of script. Three memory modes: balanced, low memory, always warm | [performance.md](performance.md) |
| Testing | Rust unit and integration tests, connectors against mock servers; UI tests on an in-memory backend; every page and the CargoFrame window opened in Chrome, small and large, light and dark, failing when something sticks out of its box or breaks a WCAG 2.1 A or AA rule (the overflow check, with axe); the copies of Rust lists in the window compared; a real capture on a virtual X11 screen; installer install, upgrade, uninstall and click test; guides checked against real fields | [development plan](development-plan.md#9-quality-tests-gates-budgets) |

</details>

---

## 5. For companies

Meant for companies of thousands of people.

| Need | How | State |
|------|-----|-------|
| Only the services a company uses | One Cargo feature per connector; `set CF_SERVICES=jira,teams` before `scripts\windows\build.cmd`. The code is not in the program; forms, templates and guides are hidden; a saved connection of a missing kind shows "not in this copy". `services` in `policy.json` hides the others from *New connection* | Built |
| Connectors of its own | A catalog the company hosts and signs (`connector_catalog`, `catalog_keys`), or none (`"none"`); `CF_PACKS=…` puts packs into its build, installed from the first start | Built |
| Other programs hand data in | `cargoframe open --trigger <id> --set <block>=<text> --file <path> --picture <png>` reaches the running copy through the single-instance channel (same user, no network port), runs the shortcut, fills text boxes, dropdowns and tags, adds the files to the first Files block, ticked, and takes the picture (a PNG, a test runner's own) as the screenshot: reports from automated tests ([customizing](customizing.md#reports-from-automated-tests)). A layout that records starts recording and is filled when it stops. Only layouts with *Other programs can fill this layout* (the gear beside the layout's name, which shows the whole call); nothing is sent until the person presses a button. At most 50 values of 20,000 characters, 20 files and one picture; the log records counts only | Built |
| Install and update centrally | Silent per-user install (`/S`, `/NOSTARTUP`); the update check can be off | Built |
| The company's network | The system certificate store and proxy setting | Built |
| The company's sign-in | OAuth with the company's identity provider: Teams with Entra; Jira Data Center through an incoming application link (OAuth 2.0 with PKCE, `WRITE`); the Custom API with OAuth 2.0 in the browser (PKCE) or client credentials (a service account). Jira Cloud stays on API tokens: Atlassian asks tools not to make each customer register an OAuth app ([decisions](decisions.md)) | Built (Jira Cloud: see decisions) |
| Set up for everyone | A read-only managed folder (`%ProgramData%\CargoFrame\managed`, `/etc/cargoframe/managed`, or `CARGOFRAME_MANAGED`) with the same JSON files plus `policy.json` (the services allowed, the update check, debug mode, whether people add their own connections). Managed items win over the person's own, show *Set by your organisation* and cannot be edited or deleted; tokens stay each person's own. [Recipe](customizing.md#10-set-up-every-computer-at-once) | Built |
| Accessible without thinking | Labels on every control, full keyboard use, visible focus, reduced motion, checked contrast, one obvious button per screen; the Settings sidebar folds to its icons | Built; every view passes axe's WCAG 2.1 A and AA rules in light and dark (0.9.4) |

---

## 6. Branding

<img alt="CargoFrame stylescape: logo, colours, type, mark, destination buttons and the four main screens" src="images/stylescape.png" width="900">

The mark is **Convoy**: three frames moving right, the lead one carrying an arrow. The frames are the captures, the
convoy is what travels with them, the arrow is the sharing.

| Element | Rule |
|---------|------|
| **Mark** | Flat shape and colour only: no tile, gradient or shadow. Light drawing on light surfaces, dark on dark. Below 48 px the small drawing, never the full one scaled down |
| **In the app** | Frames take the text colour, the arrow the **accent** colour, so the logo follows theme and accent |
| **Fixed surfaces** | Program icon and installer: grey frames `#8B8A84`, blue arrow `#4F8EE0`. The installer's icon is the same mark turned a quarter clockwise, so the arrow points down |
| **Name** | *Cargo* Manrope 800 + *Frame* Manrope 500, one word, letter-spacing -0.02em; outlined in the SVGs |
| **Colours** | Ink `#1F1E1D` / page `#F5F4EE` (light), reversed in dark; accent `#4F8EE0`, changeable with a contrast warning. The accent marks what can be acted on: primary buttons, the + of each block to add, ticks, the choice made, and the border of a button, field, chip or block under the pointer (#194). Layers: the page, the sections on it, rows inside them, and wells below them (`--sunken`: the layout builder's grid). One look for every window (`ui/src/lib/theme.ts`, 0.9.5): the theme, the accent and the backgrounds' depth are worked out together from one palette, and the quiet text and the accent's text are made readable (4.5:1) on whatever the backgrounds became |
| **Destinations** | Each service has its own colour on its button and its dots, never the only signal: the label always says where, and a dot is full or empty |
| **Brand kit** | `assets/brand/`: the icon and the logo in a light, a dark and a self-adapting drawing (`convoy-icon.svg`, `convoy-logo.svg` follow the system's theme), the small icon in light and dark, the two static drawings the program icons are rendered from, and the tray's two layers |

| Icon | Small icon | Program icon | Installer icon | Tray |
|:---:|:---:|:---:|:---:|:---:|
| <img alt="Icon" src="../assets/brand/convoy-icon-light.svg" height="56"> | <img alt="Small icon" src="../assets/brand/convoy-icon-small-light.svg" height="32"> | <img alt="Program icon" src="../app/icons/128x128.png" height="56"> | <img alt="Installer icon" src="images/installer-icon.png" height="56"> | <img alt="Tray frames" src="../app/icons/tray-frames.png" height="24"> <img alt="Tray arrow" src="../app/icons/tray-arrow.png" height="24"> |

| Preferences | System |
|:---:|:---:|
| <img alt="Settings, Preferences" src="images/preferences.png" width="420"> | <img alt="Settings, System" src="images/settings-dark.png" width="420"> |
| **The window, light** | **The window, dark** |
| <img alt="Capture window, light" src="images/capture-light.png" width="420"> | <img alt="Capture window, dark" src="images/capture-dark.png" width="420"> |

Sources: `assets/brand/` (SVG), `app/icons/` (drawn by `scripts/dev/render-icons.mjs`), `ui/src/lib/tokens.css`
(colours), `Logo.svelte` (the mark in the app). Screenshots come from the demo data (`npm run dev` in `ui/`).

---

## 7. Known limits

- What has been tried on real machines and accounts, and what has not: [status.md](status.md).
- Systems: Windows 11, and x64 Linux (Ubuntu, Linux Mint and the like) on X11 or Wayland. SteamOS in Desktop Mode is
  KDE Plasma on Wayland; its Game Mode (gamescope) has no tray, portal shortcuts or desktop to capture, so CargoFrame
  does not run there. macOS is not built yet (§8).
- The installer and the program are not signed yet: free signing by SignPath Foundation is applied for
  ([code signing policy](code-signing-policy.md)).
- Wayland: GNOME tells no program which Wayland window is in focus (XWayland programs are found), and GNOME and KDE
  let no program press keys, so a Claude message is left on the clipboard. Verified on a headless sway desktop (also
  run as a GNOME-like desktop); real GNOME, KDE and Hyprland sessions are still to be tried.
- X, Bluesky and Instagram take plain text and a screenshot or a recording, never both in one post: a recording goes as the video. Instagram needs a picture server the person owns, for reels too.
- Teams files need the `Files.ReadWrite.All` permission: a connection signed in before 0.8.0 posts without them until it signs in again. In a chat, files go in the person's OneDrive with a link the organisation can open (or only the person, where the organisation forbids such links).
- GitHub's API cannot attach a file to an issue: pictures and files go in a branch of the repository (or are left out),
  so the token needs Contents write as well as Issues.
- Text colour is not offered: only Jira and Teams could show it.
- *Read text* uses Windows' own reader (in the languages of the person's profile); on Linux it needs `tesseract`
  installed, and reads English unless more of its languages are installed.
- The recording sign cannot be drawn on Wayland; on X11 a full-screen recording can include it.
- Pictures in the text: Jira, GitHub and Teams (the recording in Jira and GitHub only).
- Tags: Jira and GitHub labels (Jira labels cannot hold spaces: a space becomes `-`), hashtags at the end of a post on
  X, Bluesky (marked as tags) and Instagram, a last *Tags:* line on Slack, Teams and Discord. Discord forum tags and
  Reddit flairs are not set from them.
- Tabs hold blocks one level deep (no tabs inside tabs), 2 to 5 of them. *− Tab* removes the last tab with its blocks;
  with two left, the tabs go and the first tab's blocks stay (#129).
- On Windows the graphics card's capture sees the main screen only: a window on another screen, or the whole desktop
  of several screens, is recorded with GDI, which costs the processor more. The speed numbers of each kind of PC are
  still to be measured on real machines.
- Continuous recording cannot tell a held shortcut on Wayland: the tray menu starts and stops it there. It stops by
  itself after 12 hours.
- The keys pressed and following a moved window: Windows and X11, not Wayland. A key tapped faster than the keyboard is
  looked at (20 ms) can be missed on X11. Every key typed while recording shows, passwords too.
- Shortcuts of more than one key besides the modifiers are watched by CargoFrame (Windows, X11): a key tapped faster
  than 25 ms can be missed, and the keys still reach the program in use. On Wayland a shortcut is modifiers and one key.
- Teams in Jira are found through the Team field's search (Jira's own suggestions) and sent as the team's id: both
  tried on a real Jira Cloud (#121); Data Center is still to be tried.
- The computer's details on Windows come from the registry as Device Manager shows them; a graphics card with no
  driver installed is listed by Windows' fallback name.
- Starting at sign-in is the person's own entry. A second entry that starts CargoFrame again hands over to the copy
  running, which opens nothing and names the other program in its log. An entry in the machine's list that starts an older copy is removed
  when Windows allows it; otherwise Preferences names it and *Stop the older copy* asks an administrator (tried on
  the CI's Windows build only, not yet on a real PC).
- An update of an issue changes the fields the layout maps; Jira fields with their own update operations beyond lists
  (worklogs, links) are not offered.
- Notion takes files of 20 MB at most (one single upload; the multi-part upload needs a paid workspace): a larger
  recording or zip is left out and said. A new page holds at most 100 blocks of text.
- `{app.url}` of an app built on a web page (Discord, Slack) is read on Windows only; on Linux only Teams gives a
  link (through its connection).
- The program's own services are code, so *Install* only adds them to the list; they become connector packs one by
  one ([development plan](development-plan.md#15-backlog)). The 14 packs are tried against mock servers, not yet
  against real accounts.
- Next for the connectors: [connectors.md](connectors.md).

---

## 8. Ideas for the future

What could come next, small and big, each kept to the four rules above: cheap while idle, easy, little to maintain,
fit for a company. Two more hold for every idea: **nothing leaves the computer without the button**, and **anything
an AI writes is a suggestion the person sees and edits**, never sent on its own. The order and sizes are in the
[development plan's backlog](development-plan.md#15-backlog).

### With an AI, off by default

| Idea | What it does | How it stays safe |
|------|--------------|-------------------|
| **Write the report** | Suggests the title, the steps to reproduce and a short summary from the picture, the text read on it (*Read text*), the keys pressed in the recording and the values found in the logs; the person keeps, edits or drops each | Runs on the computer first: Windows' own on-device AI where the PC has it, or a local model the person installs; a cloud model only through a connection the person adds, called when they press *Suggest* |
| **Read the log for them** | Picks the lines that matter around the moment of the capture (errors, the last map loaded, a crash) and quotes them in the description | The lines are already on the computer; only what the person keeps is sent |
| **Find it before filing it** | Turns the capture into a search of the tracker's open tickets, and says "this looks like PROJ-123" with a *Comment there instead* button | Uses the tracker's own search, as *Similar open tickets* does today for Jira, GitHub and the trackers of the connector packs |
| **Label and route** | Proposes the component, labels and priority from the team's past choices for similar reports | A proposal in the dropdowns, never a change made alone |
| **Hide what should not be seen** | Finds e-mail addresses, tokens, names and customer data on the picture and in the logs, and blurs or removes them in one click | On the computer only; it can be the person's last check before sending |
| **Say it in another language** | Writes the report in the team's language as well as the person's | A second text block, kept apart |

### Without an AI

| Idea | Size | What it brings |
|------|:----:|----------------|
| **Layout packs** from the same signed catalog: a team's window, ready for everyone | Medium | Set up once for a whole team |
| **The program's own services as packs**, so every service is installed, fixed and updated from the store | Medium each | One way for every service; less code in the program |
| **macOS** | Large | The last desktop people ask for |
| **A crash caught by itself**: when a watched program closes unexpectedly, offer a report with the last seconds and its log | Medium | The moment a bug is clearest |
| **Shared drafts**: a report kept on the computer and finished later, or handed to a colleague as a file | Small | Reports interrupted by a meeting are not lost |

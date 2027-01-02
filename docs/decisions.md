# Decisions

The full plan lives in the Claude Docs document "CargoFrame – Development Plan (Windows 11 &
Linux)". This file keeps the decisions that shape the code, plus where the project brief changed
the plan.

## Product

- **Platforms (v1).** Windows 11 and Linux (GNOME and KDE, Wayland and X11), x64 only.
- **Triggers and layouts.** Several triggers, each with its own shortcut, capture mode and its
  own layout. Sharing one layout between triggers is a later option.
- **Fresh install is empty.** No connections, rules, triggers or layouts. An empty layout opens
  an empty window with a hint and an "Edit layout" button.
- **Nothing leaves without a click.** No telemetry, no automatic upload.
- **Run on sign-in** is on by default in the installer.

## Destinations

- **v1:** Jira (reference destination), Google (Drive, Sheets), Reddit, Claude, Custom API.
- **Claude is a one-way share target.** There is no chat inside CargoFrame and no API key. A share
  opens a chat by link and pastes the capture into its window (see "Sending into a Claude chat"
  below). The dropdown lists pinned
  chats, then recent chats, then "New chat"; the person pastes a chat link once to pin it. The
  prompt is a text block with the **Prompt** role, bound to the sharing button; the button stays
  disabled until one is bound. An AI provider interface stays open for later.
- **v1.1:** Instagram (needs a public image URL and JPEG conversion), BlueSky and Twitter/X.
- **Notion (0.8.1) signs in with an internal integration's secret**, as GitHub takes a token: a public OAuth
  integration would have to be registered and reviewed by Notion for CargoFrame, or by each company for itself, for
  no gain to a person who can make an integration in a minute. Files go through Notion's file uploads (single part,
  20 MB); a larger file is left out and said rather than split, as the multi-part upload needs a paid workspace.
- **The page an app shows (0.8.1)** is read from its web document through UI Automation (Discord, Slack); Teams'
  document is the same for every chat, so its link comes from Graph through the person's Teams connection, matched
  by the window's title. Nothing new is sent: the requests are the ones the Teams lists already make.
- **Only the path is ordered (0.8.1).** Lists wait for the choices that say *where* a ticket goes (Jira: the
  project, then the issue type); everything else is available at once, and narrows instead of waiting: the tickets
  to update list the similar open ones by the labels and components picked (`ListSpec::filters`).

## Architecture

- One Rust core, Tauri 2, Svelte UI. The always-on process is tray-only with no webview; the
  Settings and CargoFrame windows are created on demand.
- Logic lives in small crates under `core/` that know nothing about Tauri or windows, so it is
  tested without a display. Side effects (files, the secret store, network, the clock) sit behind
  traits and are injected; tests use a local mock server and an in-memory secret store.
- Secrets live in the OS credential store, never in config files, logs or zips.
- Install paths: program in `%LocalAppData%\CargoFrame`, settings in `%AppData%\CargoFrame`
  (Linux: `~/.local/share/CargoFrame`, `~/.config/CargoFrame`). Local data (logs, kept zips) sits in a `data` subfolder of the program folder, so "delete my data" never touches the program.

## Memory, speed and security (Phase 5)

- **Memory modes** (Settings, General, Performance, Memory). *Low memory* destroys a window when it is closed.
  *Balanced* (default) hides it and destroys it after 5 minutes unless it was opened again.
  *Always warm* only ever hides it. The tray-only process never holds a web view. Measured on a
  virtual display: reopening a kept window 36 ms, a cold one 823 ms.
- **Performance budgets are gates, not hopes.** Each budget in `docs/performance.md` has a check
  in CI. A gate fails at budget +20%. Shared runners are slower, so their timing gates run at
  twice the budget (`CARGOFRAME_PERF_SCALE=2`). A budget changes only by changing the plan first.
- **Memory is judged on anonymous memory on Linux.** The resident set counts shared libraries
  that the toolkit maps for every program; the 40 MB budget still has to be confirmed on a
  reference machine (spike S6).
- **One HTTP client, redirects checked by us.** Every hop must be https (plain http only between
  this computer's own test servers), may not go from https to http, may not carry a user name,
  and may not take `Authorization`, `Proxy-Authorization` or `Cookie` to another site. At most 5
  hops. A Custom API connection follows none: a redirect is reported as an error, so its key
  can never be sent to a place the person did not name.
- **The CargoFrame window is the less trusted window.** It gets no settings, secrets or
  connection commands, and a share uses what the backend holds for that capture, not what the
  window sends. Tests fail if the content security policy or the permissions are loosened.
- **Timings stay local.** The program times its own shortcut-to-window path and shows the last
  numbers in Settings. They are plain milliseconds in memory and the log, never sent anywhere.
- **Releases are drafts.** Pushing a tag `vX.Y.Z` (the same as the version in `Cargo.toml`)
  builds both installers, runs their smoke tests, and creates a **draft** GitHub release with
  checksums. Nothing is published until the owner opens the draft and publishes it. The
  in-app updater stays off while the repository is private.

## Changes from the project brief

The Project description added requirements the first plan did not spell out. They are adopted
as follows.

| From the brief | How it is handled |
|----------------|-------------------|
| Capture the program in focus; fall back to the current or full display | Capture modes: active window, monitor under cursor, full screen, region. On Wayland "active window" may be impossible (spike S3). |
| Take the program's file path and climb to the folder with the same name; if none, use the folder above | Implemented and tested: `core/context/src/climb.rs`. "The folder above" is read as the program's own folder (its parent). The result is available as `{{project.folder}}`. |
| Read and parse some files, gather specific data | Data rules (Phase 3); only allow-listed paths, read-only (`core/context/src/glob.rs`). |
| Basic screenshot editing: crop, drawing, circle/square, text, colour | Added to the CargoFrame window in Phase 2/3. The editor works on the full-resolution capture and exports a flattened PNG when sharing. |
| Files found in the folder, shown with preselected options | Files block with `include` and `preselect` patterns relative to the project folder. |
| Each log action and each web API setup is its own file | Adopted: one JSON file per trigger, connection, data rule, info type and layout (see below). "Log action" is read as **data rule**; tell us if you meant something else. |
| Destinations: Jira, Reddit, Twitter, Claude, BlueSky | Jira, Reddit, Claude in v1. **Twitter/X and BlueSky are v1.1** (decided 2026-10-23). Custom API can cover either sooner when the API allows it. |

## Configuration files

```
%AppData%\CargoFrame\
  general.json          theme, run on startup, memory mode
  safe.json             safe settings
  triggers\<id>.json
  connections\<id>.json     secrets are NOT stored here
  rules\<id>.json           data rules
  infotypes\<id>.json
  layouts\<id>.json
```

Every file carries `schema_version`, is validated on load, and is migrated with a backup when the
version changes. One file per item keeps them easy to edit by hand, to share, and to review in
version control.

## Built-in variables (proposed)

Available to `{{...}}` in text blocks, prompts and info types, next to `{{rule.<id>}}` values:
`project.folder`, `project.name`, `app.exe`, `app.title`, `capture.date`, `capture.time`.

## Settings update (after the first run of V1)

Requested by the owner after trying the app; each point and how it was read:

- **Settings order.** General first, then Connections, Triggers, Data rules, Info types, Layouts.
  The old *Safe* page is gone: its options live in General, under **Safety** (what happens when a
  share fails, *Folder for saved zips*, *Retries*), placed between Startup and Performance. A
  link to the old page still lands on General. *Memory* and the last measured timings are one
  **Performance** block; *Updates* and *Files* stay separate.
- **"Active connection".** A button has one when the connection it names exists and is signed in.
  An expired sign-in still counts, because the service may accept a retry and the failure screen
  offers Reconnect. A button with no connection chosen, a deleted connection, or a connection
  that is not signed in **saves locally**.
- **Save locally.** The button says "Save locally" and needs *Folder for saved zips*; with the
  folder empty or unwritable it stays disabled and says why. It writes the same zip a failed
  share keeps (screenshot, description, ticked files, manifest; never secrets) and sends nothing.
  Two saves in the same second never overwrite each other.
- **Default layouts are templates.** Eight built-in, read-only templates (a local save, Jira bug,
  Jira comment, Drive upload, Sheet row, Reddit post, Claude prompt, Custom API) are offered per
  connection. Opening one makes an unsaved layout; saving it, or pressing *Save as copy* on any
  layout, writes a **new file** and never touches the template or the original.
- **Plain text and log files in data rules.** A new *Text or log file* format with short
  instructions (`line`, `lines`, `head`, `tail`, `contains`, `after`, `level`) instead of regular
  expressions; colour codes are removed, big logs are read from the start or the end only.
- **Export and import.** One JSON file holds any mix of layouts, data rules and info types.
  Connections, secrets, triggers and shortcuts are never exported. Import is two steps: a preview
  (new / already here / cannot be imported, with notes such as a missing connection), then a
  choice per item: leave mine, replace mine, or import as a copy. Data rules cannot be imported as
  a copy because layouts refer to them by id. Every imported item passes the same checks as one
  typed into Settings.

## Feedback round 1: sending into a Claude chat (3 Nov 2026)

- **One click, everything at once.** The Share button of a Claude connection opens the chat (a new
  one, or the pinned chat), waits until the Claude window is really in front, then pastes the
  screenshot and the ticked files as files, pastes the message (title, prompt, the captured
  window's name, the file names) and presses Enter. There is no "Copy prompt" step any more. A
  link cannot carry any of this: Claude's own documentation only lets a link open a chat, with a
  short text for a new one.
- **It types into another program, so it checks first.** Nothing is pasted until the window in
  front is the Claude app or a known browser showing a Claude page; a terminal titled "claude" is
  never typed into. Before every paste and before Enter the window in front is looked at again and
  has to be the same window. Click away and it stops, and Enter is never pressed into the wrong
  place. It cannot see inside Claude, so it waits instead: for the chat to load, and for the
  uploads to finish (more time for bigger files). Both waits can be lengthened per connection.
- **Failures are not retried.** A hand-over that failed half way would paste twice if repeated, so
  the failure kind is "Not delivered", never retried. The share is kept as a zip like any failed
  share.
- **Capture folder.** Files that must exist on disk (the screenshot as shown, edited or not, and
  the ticked files, copied as they are when the button is pressed) live in a folder of their own
  under CargoFrame's data folder. It is made the first time a destination needs it, deleted when
  the capture window closes, and anything a crash leaves behind is swept at start-up and every
  hour. Only folders carrying CargoFrame's marker file are ever deleted.
- **Limits.** Claude takes at most 20 files (the screenshot is one) of 30 MB each in one message;
  CargoFrame says so before sending instead of letting the chat refuse.
- **Linux.** Needs X11 and `xdotool`; files cannot be pasted from CargoFrame there yet, so only
  the message goes, with a note. Wayland offers no way to press keys in another program.
- **Later (Phase 9).** Per-button rules for what goes to Claude, with a live "will send" line.

## Phase 8: the capture workspace (3 Nov 2026)

Items 8, 14, 15 and 17 of the owner's feedback of 2 Nov 2026.

- **Files are copied when the capture opens (item 8).** The files that are ticked in advance are
  copied into the capture folder in the background as soon as the window opens, so the share
  button has nothing left to do but send. A share that is pressed while the copying runs waits
  for it. What is sent is the files **as they were at capture time**; a zip kept after a failed
  send holds the same copies. Limits: 30 MB per file and 200 MB in total for the advance copies; a
  file above them is not copied ahead and is read from the project when the button is pressed,
  as before (so it is the one kind of file that can differ from capture time), and the usual
  zip limits then apply to it. The capture folder is still deleted when the window
  closes, and a start-up sweep (no age limit, since no window can exist yet) removes whatever a
  crash left; the hourly sweep keeps the two-minute grace for windows that are opening.
- **"Look in" for the Files block (item 17).** A Files block looks in any mix of: the project
  folder (the default, unchanged), the program's folder, and one, two or three folders above the
  program, each optionally narrowed to a named subfolder such as `logs`. A subfolder must be a
  plain relative folder: absolute paths, drive letters and `..` are refused when the layout is
  saved. A folder that does not exist (a program only two levels deep has no "three above") is
  skipped, not an error. The builder shows how many files each choice finds, using the folders of
  the last capture.
- **One root for file names.** Every file path shown, ticked or sent is relative to the highest
  folder any Files block of the layout looks in (the project folder when none looks higher).
  Two folders can hold a file of the same relative name only if they are different folders, so
  names do not collide; each read still goes through the same "stays inside the root" check as
  before.
- **A text block names the screenshot and the recording too (0.9.2).** The same way as the zip: roles *Screenshot
  name* and *Recording name*, whose text (values filled in, changeable in the window) becomes the file's name with
  `.png` or `.mp4`. A role rather than a setting of the Screenshot and Video blocks: the values, their picker and the
  window's box were there already.
- **A text block can name the zip (item 15).** Role *Use as zip name*: variables are filled in,
  characters Windows or Linux would refuse are removed, `.zip` is added, the stem is cut at 80
  characters, and an empty result falls back to the default name. A zip never overwrites an
  existing one (a number is added). A layout may have **one** such block; a second is reported
  when the layout is saved.
- **Data rules can read any file (item 14).** A new format, *Any file*, gives the name, size
  (`size`, `size: human`), modified time (`modified`, `modified: date`), line count and SHA-256
  fingerprint (`sha256`, `sha256: short`) of any file, text or not. Text search gains
  `between: a | b`. *If there are several values* gains **the one at a number** (1 is the first,
  -1 the last), and a regular expression can **build its value from groups** (`$1.$2`, `${name}`,
  `$0`); naming a group the pattern does not have is an error, not an empty value. Reading text
  out of PDF and Office files stays out until someone needs it.
- **The Rules page tries the rule by itself.** The Test button is gone: 0.4 s after the last
  change the rule runs on a real file of the chosen project folder (or of the last capture) and
  shows the value or the problem, the file that was read, and its first lines. A late answer for
  an older version of the rule is dropped.

## Phase 9: what goes to Claude, and what each button can send (3 Nov 2026)

Items 1, 3 and 9 of the owner's feedback of 2 Nov 2026, and the rule from the 3 Nov test: one
click on the share button sends everything captured, with no separate "copy prompt" step.

- **One capability table per destination (item 9).** `core/layout/src/capabilities.rs` says, for
  each kind of connection, whether it can take *text*, *dropdown choices*, the *screenshot*,
  *files* and *links in text*: yes, with a catch, or no, each with one line in plain words. The
  builder, the capture window and the share itself all read this table, so they cannot disagree.
  Jira takes everything. Google takes text and links as plain text only, with one list (the Drive
  folder). Reddit takes no files. Claude on Windows takes text, picture and files (pasted into the
  chat); elsewhere only the message goes, and text files can still travel inside it. A Custom API
  can carry only what its request describes: a body for text, a multipart field for the picture
  and one for the zip, lists for dropdowns. Saving a zip on this computer keeps everything.
- **A verdict for every block of every button.** `core/layout/src/reach.rs` gives each block one of:
  *sent* (as the screenshot, the files, the prompt, the zip name, or in a named field),
  *cannot be sent* (with the reason from the table), *switched off* (by the button's send rules)
  or *not used* (nothing maps it). The interface asks the Rust code (`button_reach`) instead of
  working it out itself. The in-memory stand-in used by tests (`ui/src/lib/demoReach.ts`) copies
  the table only so the interface can be built without the app.
- **The capture window says it, block by block.** Under every block, one small pill per button in
  that button's colour: ✓ with the button's name when it sends the block, ✕ with the reason when
  it cannot. A block no button sends gets one plain "Not sent". Hovering or focusing a button
  rings the blocks it sends. The "This button does not send …" warning is shown there and no
  longer repeated in the header.
- **A live line beside the button (item 1).** "Will send: Screenshot (edited) · 3 files (12 KB) ·
  Prompt · Note", worked out from the same verdicts and the values in the window. Empty text and
  files nobody ticked are left out, as the share leaves them out. For a Claude button the line
  above it says "Opening: <chat name>" (or "a new chat"), and the result says "Opened: <chat
  name>" after a successful share, so the person sees where it went before and after.
- **Colours.** Jira blue, Google green, Reddit orange, Claude brown, Custom API violet, "this
  computer" grey. White text on each fill stays above 5:1; the outline is darker in the light theme
  and lighter in the dark one so the button reads on the page either way. Colour is never the only
  signal: every button says where it sends in its tooltip, and every mark carries a ✓ or ✕ and the
  button's name.
- **Send rules on the button.** Per button: send the screenshot (on or off), and what happens to
  the ticked files: *attach*, *write text files into the message* (Claude only), or *leave out*.
  Stored with the button as `send`, left out of the file when it is all default. The inline
  limit is 64 KB per file by default, 1 to 512 KB; a file that is bigger, or not plain text, is
  attached instead and the result says how many. A rule the destination cannot honour is greyed
  out in the builder with the reason (no picture to a request without a multipart field, no
  files to Reddit).
- **Text files inside the message (Claude).** The message holds the prompt, then one "Name: value"
  line per mapped field, then each inline file as `File name:` and a fenced block. The fence is
  longer than any run of backticks in the file, so a file that contains a fence cannot close it.
  The note under the result says how many files were written in and how many stayed attached.
- **The chat is bound without a mapping.** A layout with a Claude chat dropdown and a Claude
  button no longer needs a hand-made `chat` mapping: the button uses the dropdown. Picking a chat
  opens that chat. (The link itself, spike S8, was answered by the owner's test of 3 Nov; the
  fix lives in the one-click branch.)
- **The builder.** Select a sharing button: the panel lists what its destination can take (✓, ◐
  with a catch, ✕), what the button does with each block of the layout, and the send rules. Select
  any other block: a "Sent by" list says which buttons send it. The canvas tags every block with
  ✓ Sent, ✕ Cannot send, – Left out or – Not used for the selected button (or the only button),
  and greys the ones that cannot go. A button with no active connection is drawn in the colour
  of "this computer", as it will save a zip there.
- **Still open for the owner:** the Windows-only parts (pasting the picture and files into the
  Claude app) and the real-account runs are not exercised from the build machine; the owner's PC
  test is what closes Phase 9, as the plan says.

## Phase 10: updates (3 Nov 2026)

Item 10 of the owner's feedback: "Check for updates" asks the CargoFrame repository for the newest
release, downloads the installer, checks it, installs it and restarts.

- **Our own small updater, not the Tauri updater plugin.** The plugin needs a signing key pair
  and a signed manifest published with every release, and cannot talk to a private repository
  without a proxy in between. The release workflow already publishes the installers and
  `SHA256SUMS.txt`, so the updater uses those. `core/update` is a crate of its own with no
  Tauri in it (check, download, verify, install plan), so every step is tested without a
  network or a real installer.
- **The check.** `GET /repos/SotharL/CargoFrame/releases/latest` on `api.github.com`. Drafts and
  pre-releases are ignored, tags like `v0.2.0` are compared as versions (newer only), and the
  installer for this computer is found by name: `CargoFrame-<version>-windows-x64-setup.exe` or
  `CargoFrame-<version>-linux-x64.tar.gz`. A release without that installer, or without
  `SHA256SUMS.txt`, is "not installable" and says why.
- **The token (private repository).** Pasted in Settings, General, Updates and kept in the system
  credential store under `updates/github-token`. It is write-only from the window: the section
  only learns *whether* one is set. It goes to `api.github.com` only; the download uses the API's
  asset address with `Accept: application/octet-stream`, and the redirect to the file host drops
  the sign-in header. Public repository later: remove the token, nothing else changes.
- **The checksum is not optional.** After the download the SHA-256 is compared with the line for
  that file in `SHA256SUMS.txt`. A missing file, a missing line or a different value means the
  installer is deleted and nothing runs. There is no "install anyway".
- **Installing.** Windows: the NSIS installer runs silently (`/S /UPDATE /R`), asks the running
  CargoFrame to quit (`--quit`), keeps the settings and starts CargoFrame again. Linux: the
  archive is unpacked and `install.sh --restart` runs. If the installer does not take over within
  90 seconds, or fails to start, the section says so and shows where the checked installer is
  kept, so it can be run by hand. Downloads left by an earlier run are removed at the next start.
- **When it runs.** Only when the button "Download and install" is pressed. The daily check
  (a minute after start, then every 24 hours) is **off by default**, switched in the same section
  ("Look for a newer version once a day"); it never downloads or installs, and shows one
  notification per newer version.
- **Done when (from the plan).** Installing a newer version over an older one keeps settings,
  tried on the owner's PC. The Windows install and restart cannot be exercised on the build
  machine; the flags, the quit handshake and the plan are covered by tests, and the real run is
  the owner's check.

## Phase 11: chat connectors, Slack first (3 Nov 2026)

Item 18 of the owner's feedback: Slack, Discord and Teams. Slack is built first; Discord and Teams
follow the same shape (a connector, a row in the capability table, a template, a form).

- **A bot token you create, not a sign-in.** Following the plan's decision, Slack uses a Slack app
  in the person's own workspace: they paste the Bot User OAuth Token (`xoxb-`) once, it is kept
  in the credential store under `<connection>/token`, and the Connections form shows the five
  steps to get it (create the app, add four scopes, install, paste, invite the app to the channel).
  The scopes are `chat:write`, `files:write`, `channels:read` and `groups:read`; `chat:write.public`
  is optional and lets the app post in public channels it has not joined. Nothing is registered
  by CargoFrame, so there is no shared client secret to protect.
- **What a button can fill.** `channel` (a list of the channels the app can see, grouped public
  and private; a typed `#name` is looked up), `thread` (a message link from "Copy link", or the
  timestamp), `message` (defaults to the prompt, then the window title) and `title` (an optional
  bold first line). A thread link also names its channel, so a button may map only the thread; a
  link into a different channel than the one chosen is refused before anything is sent.
- **Files.** The screenshot and the zip of the ticked files go through Slack's current upload
  steps (ask for an address, send the bytes, share them with the message as their comment); the
  old `files.upload` is gone. With no files the message is a plain `chat.postMessage`. Each step
  is recorded, so a retry after a failed share never uploads a file twice or posts twice.
- **Text is escaped.** `&`, `<` and `>` become entities, so captured text cannot write a Slack
  command such as `<!channel>`. The cost: a person cannot write `<https://…|word>` links by hand.
  Addresses become links in Slack by themselves.
- **Failures in words.** Slack answers with HTTP 200 and `ok: false`; each code that matters
  (`invalid_auth`, `missing_scope` with the scope it needs, `channel_not_found`, `not_in_channel`,
  `is_archived`, `msg_too_long`, rate limits, Slack's own errors) is turned into a sentence and a
  failure class: a revoked token asks to reconnect, a rate limit waits, a server problem retries.
- **Colour and template.** Berry (`--kind-slack`), apart from Jira blue, Google green, Reddit
  orange, Claude brown and Custom violet. "Slack message" is a ready-made layout: screenshot,
  channel, message, optional thread link, files, a Post to Slack button.
- **Discord (same shape, a bot token).** The person creates a bot in the Developer Portal, adds it
  to their server with an invite link made from View Channels, Send Messages, Send Messages in
  Threads, Attach Files and Create Public Threads, and pastes the token (`Authorization: Bot …`).
  No privileged intents are needed: only the REST API is used, so nothing keeps a connection open.
  Fields: `channel` (text channels and forums, listed by server; `#name` is looked up, and refused
  if two servers share the name), `thread` (an active thread or forum post from a list, or a link
  from Copy Link; it overrides the channel), `message` and `title`. In a text channel the title is
  a bold first line; in a forum it is the post's name (the window title when empty).
- **Nobody is pinged.** Every Discord message says `allowed_mentions: {parse: []}`, so
  `@everyone` in a window title or a data rule stays text. The message is cut to Discord's 2000
  characters, and the result says so.
- **Retries cannot post twice.** A channel message carries a `nonce` with `enforce_nonce`: if the
  answer was lost and the share is tried again, Discord returns the first message. A forum post
  has no such protection, so, like a Reddit post, it is not retried when its outcome is unknown
  (a lost answer or a Discord server error): the result says to look in the forum.
- **Failures in words.** 401 asks for a new token; 403 is *not* treated as an expired token (on
  Discord it means a missing permission) and says which permissions to give; "too large" says the
  server's upload limit; 429 waits for the time in the header or in the answer.
- **Test connection** says who the bot is and how many servers it is in, or that it is in none
  yet, which is the usual first mistake.
- **Colour.** Discord purple `--kind-discord`, next to Slack's berry and Custom's periwinkle.
- **Teams (a Microsoft sign-in, posted as the person).** Following the plan's decision, the
  person registers an app in their own Microsoft Entra ID (free): a "Public client/native" app
  with the redirect `http://localhost`, and six delegated Graph permissions (`Chat.ReadBasic`,
  `ChatMessage.Send`, `ChannelMessage.Send`, `Team.ReadBasic.All`, `Channel.ReadBasic.All`,
  `User.Read`). They paste the Application (client) ID; there is no secret. The sign-in is the
  shared OAuth code (browser, PKCE, a one-time server on this computer) and the refresh token
  stays in the credential store (`offline_access`). Work and school accounts only: Graph does not
  let a personal account post to Teams this way. Some organisations want an administrator to
  approve the permissions; the browser page says so and the sign-in error repeats the first line
  of what Microsoft said.
- **`http://localhost`, not `127.0.0.1`.** Microsoft ignores the port of a `localhost` redirect
  but not of `127.0.0.1`, and its portal does not accept `http://127.0.0.1` at all. The shared
  OAuth code got a second spelling for this (`Redirect::Localhost`: `http://localhost:<port>`,
  answered at `/`, and a request without a code, a state or an error is not taken for the
  answer). The one-time server still listens on `127.0.0.1` only. Google and Reddit keep their
  spelling.
- **What a button can fill.** `target` (one list: the channels of the teams the person joined,
  grouped by team, then their chats grouped as direct, group and meeting chats; values are
  `channel:<team>/<channel>` and `chat:<id>`), `thread` (a "Copy link" address of a channel
  message; it names the team and channel by itself, and a different channel than `target` is
  refused), `message` and `title`. In a new channel post the title is the post's headline; in a
  chat or a reply it is a bold first line.
- **The screenshot is inside the message** (`hostedContents`). **Ticked files are not sent:** a
  Teams file is a OneDrive or SharePoint file, which needs another permission and an upload
  session. The capability table says "no" for files, the template has no files block, and a share
  that still carries a zip sends the rest and notes that the files were left out.
- **Text is escaped** (`& < > " '`) and put in `<p>` and `<br>`: a window title cannot write
  markup or an `<at>` mention.
- **A post is not retried when its outcome is unknown.** A Graph message has no key that makes a
  repeat harmless, so a lost answer or a Graph server error ends the share with "look in Teams";
  a 429 waits for `Retry-After` and tries again, because nothing was posted. Shared channels
  (from another organisation) are left out of the list.
- **The token only goes to Graph.** A "next page" link in a list that is not on the Graph address
  is not followed. Lists read at most three pages of chats (150) and forty teams.
- **Colour.** Teams blue `--kind-teams`, darker than Jira's.
- **Still to do for this phase.** "Each posts to a test workspace" on the owner's side. Slack,
  Discord and Teams have only run against mock servers. Things only a real tenant can settle: that
  Microsoft accepts the `http://localhost` redirect with the answer at `/`, that chats come back
  in a useful order (the list is sorted by name, because combining `$expand=members` with
  `$orderby` is not something the mock can prove), the largest screenshot a message takes, and
  whether the organisation's policies allow posting with these permissions.

## Phase 12: video, the parts that do not wait for spike S9 (3 Nov 2026)

Item 16 of the owner's feedback. The plan says to answer spike S9 (capture and encoding) first.
S9 needs real Windows and Linux desktops, so what could be built and proved here was built:
everything after the recorded file exists, and a recorder that works on a virtual X screen.

- **The recorder is ffmpeg, run as a child process.** It captures, encodes and writes the file;
  no picture passes through CargoFrame, so the app keeps `unsafe_code = "forbid"` and no capture
  API of any platform is called from Rust. ffmpeg is found next to the app or on the search path
  (`locate`); whether to ship it or ask the person to install it is an S9 question (recommended
  until measured: ask the person to install it, with a setting for its location).
- **The rolling buffer is a ring of one-second files, not frames in memory.** Raw frames cannot be
  kept (10 s of 1080p is 2.5 GB, of 4K 10 GB). ffmpeg writes MPEG-TS segments and a list of the
  finished ones (`-f segment`); `Ring::poll` reads the list into a `RollingBuffer`, which drops
  segments older than the window (10 s by default, 1 to 30) or over the disk budget (400 MB by
  default) and deletes their files. A recording can run for an hour and hold a few MB. A segment
  has to start on a keyframe, so the recorder asks for one every second. The clip is the window
  plus up to one segment; the editor starts the trim at the last `window` seconds.
- **Stopping saves the last second.** `Recorder::stop` writes `q` to ffmpeg's input, so it
  finishes its segment and lists it; if it has not stopped after the patience given it is killed
  and the finished segments are still used. If it dies by itself, `poll` returns its last message.
  `cancel` stops it and removes the files. Joining the segments into one MP4 is a stream copy.
- **The edit model.** Trim (start and end), one crop, and up to 50 marks. Times are on the
  uncut clip's timeline, so cutting the start never moves a mark. The crop is rounded to even
  numbers (H.264 needs them), a crop of the whole picture is no crop, a clip must stay at least
  0.5 s, a mark only in the cut part is dropped and counted, and every problem is reported in
  words, not just the first.
- **Marks are pictures the editor draws.** The editor window draws a red circle or a text on a
  transparent PNG and says where and when it shows; ffmpeg lays it over the clip (`overlay` with
  `enable='between(t,…)'`). What the person saw in the editor is what is exported, and the core
  needs no fonts or drawing code. Marks go on the uncropped picture and the crop comes last, so
  moving the crop never moves a mark.
- **Export** is H.264 in an MP4 with the index first (it plays while it downloads), `veryfast`
  at CRF 23, no sound (CargoFrame records the screen only). The run can be cancelled and has a
  time limit; a failure returns ffmpeg's last line. Every path is given as `file:<path>`, so a
  mark picture named `concat:…` or `http://…`, or a path that starts with `-`, cannot become a
  protocol or an option.
- **Capture and encoder choices are the ones S9 measures:** Linux X11 `x11grab`; Windows
  `gdigrab` and `ddagrab`; encoders x264 (ultrafast/veryfast), NVENC, QSV, AMF, Media Foundation
  and VAAPI. Frames larger than 1080 lines are scaled down before encoding by default. Which is
  the default per machine is left to S9 (then `docs/spikes.md`, now `docs/performance.md`), with `scripts/windows/s9-video.ps1`
  and `scripts/e2e/s9-video-linux.sh` to measure it.
- **Not built yet:** the video block and the "video layout", the recorder window (start, stop,
  the editor with its timeline, crop and marks), per-connection sending of a video (size limits
  differ: Discord 10 to 25 MB, Slack more, Teams needs OneDrive), Windows and Wayland capture
  results from S9, and the shortcut that starts a recording. Wayland needs the portal's PipeWire stream, which ffmpeg reads only from 7.1; S9
  says whether that route or GStreamer is needed.

### Phase 12, part 2: the Video settings page, and a test recording you can run (3 Nov 2026)

Spike S9 needs a person at a real Windows desktop, so the app now lets that person run the
important part of it without a script: Settings, Video.

- **ffmpeg is the person's to install, with a setting for where it is.** The page takes a folder
  (or the ffmpeg program itself); when a place is given it is the only place looked in, so a wrong
  folder says so instead of quietly using another ffmpeg. Empty means next to CargoFrame, then the
  search path. The message when it is missing gives `winget install Gyan.FFmpeg`. Shipping
  ffmpeg with the installer stays an S9 and licence question (recommended until measured: not).
- **"Test ffmpeg" reads what this ffmpeg has** (`-encoders`, `-devices`, `-filters`: gdigrab,
  ddagrab, x11grab; x264, NVENC, QSV, AMF, Media Foundation, VAAPI) and shows what *Automatic*
  would use. A choice this ffmpeg lacks is greyed out. An encoder being listed does not mean this
  PC can use it (no graphics card, no driver), so the page says that, and the test decides.
- **Automatic is the safest choice, not the fastest.** Windows: GDI capture (works in remote
  sessions and virtual machines, where Desktop Duplication may not) and software x264
  `ultrafast`; a build without x264 falls back to the first hardware encoder it has. Linux: x11grab
  on an X11 session, the whole screen. A Wayland session gets a plain "not supported yet"
  rather than a black recording. S9's numbers decide whether Automatic should change.
- **"Try a 5-second recording"** records with the settings in the form (saved or not), joins the
  pieces, reads the clip back with ffprobe and reports size, length, time taken and the capture
  and encoder used. A failure shows ffmpeg's last line plus a hint that fits what was tried
  (hardware encoder: choose Software; Desktop Duplication: try GDI). The clip is kept in
  `video-test/` (replaced by the next test) so the person can open it and see that it shows the
  screen; the pieces are deleted. Only one test runs at a time.
- **No console window flashes up.** CargoFrame has no console, so every ffmpeg it starts on
  Windows is started with `CREATE_NO_WINDOW`.
- **Settings:** `video.json` with capture, encoder, frames per second (5 to 60, default 30),
  seconds kept (1 to 30, default 10), and the largest height (0 or 240 to 4320, default 1080).
  Out-of-range values are refused with a sentence; the file tolerates missing and unknown fields.
- **Not verified:** the Windows paths (GDI, Desktop Duplication, the hardware encoders, the
  hidden console) have not run on a Windows machine. The Linux X11 path ran against a virtual
  screen in the tests.

### Phase 12, part 3: record until stopped, and never leave ffmpeg running (3 Nov 2026)

- **One recording at a time, owned by one service** (`Recording` in `app/src/video/`): idle,
  recording, finishing, or failed-with-a-reason. Settings, Video, "Record until I stop" starts it,
  the page watches it twice a second (time so far, how much is kept, whether the disk limit cut the
  start) and "Stop and make the clip" joins the pieces and reports the clip like the 5-second test.
  A long recording keeps only the last N seconds, so what the owner watches in Task Manager is what
  a real recording will cost. The trigger that will start the same service is not built yet.
- **ffmpeg can never be left capturing.** Dropping a `Recorder` that is still running kills ffmpeg
  and removes its pieces; CargoFrame quitting (`RunEvent::Exit`) and the Settings window closing
  cancel a running recording; and ffmpeg is given `-t 3600`, so even if CargoFrame is killed the
  leftovers stop growing after an hour. A recording started by hand stops itself after 10 minutes
  (checked while the page is open). A crash can still leave an `ffmpeg` process for up to an hour
  and its pieces in `video-test/ring`; the next start of a test replaces the folder.
- **A failure while recording is reported once, in words,** with the same hint as a failed test
  (hardware encoder: choose Software; Desktop Duplication: try GDI).

### Phase 12, part 4: can the window play the clip? (3 Nov 2026)

The editor will show the clip in the window, so whether the web view can play H.264 is a question to
answer before building it. Settings, Video, "Watch it here" sends the test clip to the page as bytes,
the page makes a blob URL and plays it in a `<video>`; if the web view cannot, it says so and points
to the video player. Expected: WebView2 on Windows plays H.264; WebKitGTK on Linux needs the
GStreamer H.264 plugins (`gst-libav` / `gst-plugins-bad`) and may not. If it cannot play it, the
editor falls back to scrubbing through still frames that ffmpeg extracts, and that is a decision for
after the owner has tried it.

- **The content security policy gains one directive, `media-src 'self' blob:`.** Nothing else
  changes: still no remote source of any kind, and a test pins the directive. The clip is sent as raw
  bytes (not JSON numbers), at most 100 MB, only by the Settings window's own permission; the CargoFrame
  window is not granted it (a test lists the video commands it must not hold).

### Phase 12, part 5: export a trimmed, cropped, marked copy of the test clip (3 Nov 2026)

Settings, Video, under a test clip: "Trim, crop and mark a copy" makes an edited copy
(`video-test/exported.mp4`) the way an edited video will be saved, so the owner can check ffmpeg's
export on Windows before the editor exists.

- **It is the real export path.** The command builds an `Edit` (start, end, crop, one mark) and calls
  the same `plan` and `run` the product will use. The start and end are seconds in the form and
  milliseconds on the wire; a crop is rounded to even sides; a cut shorter than half a second, or a
  crop outside the picture, is refused with the same sentence the product will show.
- **The test mark is drawn by ffmpeg itself** (a translucent red square from a `color` source), so
  the page needs no drawing code yet. It exercises the overlay filter graph with its time window.
  The editor will send marks it draws on a canvas instead.
- **Only the test clip, only the Settings window.** The command takes no path: it reads
  `video-test/test-clip.mp4` and writes `exported.mp4` in the same folder, so the page cannot make
  ffmpeg read or write anywhere else. It refuses while a recording is running.
- **Not built yet:** the editor itself (timeline, drawing crop and marks over the picture), the
  video block and layout, sending a video, and the shortcut that starts a recording.
- **More than one screen.** GDI (`gdigrab desktop`) records every screen as one wide picture, then scales it
  to the largest height; Desktop Duplication (`ddagrab`) records output 0, the first screen Windows lists
  (usually, not always, the main one). Choosing the screen to record is part of the trigger work that is not
  built yet, and S9 should say what each does on a two-screen PC.

### Phase 12, part 6: marks drawn by the window itself (3 Nov 2026)

The editor's marks (red circle, text) are drawn by the window on a canvas and laid over the video by
ffmpeg. This slice proves that path before the editor is built: "Mark" in the copy panel can be
*A circle and a text (drawn by this window)*.

- **The window draws a see-through PNG the size of the clip** (a circle in the middle, a text with a white
  outline at the top left, in a system font) and sends it as raw bytes (`set_video_test_mark`; checked to
  be a PNG, at most the size limit of an edited screenshot, written to `video-test/mark-drawn.png` only).
  The export then lays it at 0,0 with the same overlay filter graph, cut and crop included (the crop
  comes last, so a crop never moves a mark).
- **Checked here in a real Chromium:** the picture the page draws (1920×1080, about 86 KB) composited by
  ffmpeg over a test picture with the circle and the text placed correctly and the see-through parts
  left clear. A mark that covers the whole picture is cheap enough (tens of KB); the editor will send one
  picture per mark, sized to the mark, to keep it smaller.
- **Windows fonts are the open question:** the text uses `bold <size>px sans-serif`. The window's own font
  is drawn, so the owner should look at how the text comes out on Windows (S9 checklist).

### Phase 12, part 7: editing on the picture (3 Nov 2026)

First editor controls, inside the Video page, on the test clip: while the clip plays in the window
(after "Watch it here"), "Start here" and "End here" take the trim from where it is playing (to a tenth
of a second), and while "Crop to an area" is ticked a box is drawn on the picture with everything outside
dimmed. Drag the box to move it, its corner to resize it.

- **The crop is always in the clip's own pixels, on even numbers, inside the picture and at least 16
  pixels each way,** whatever size the clip is shown at; the numbers in the fields stay in step, and
  typing in them moves the box. The fields remain the way to do it from the keyboard.
- **Mouse events, not pointer events,** because CargoFrame is a desktop app and the tests (jsdom) can
  drive them. A touch screen is not a V1 target.
- **Checked in a real Chromium** with a real clip: the box sits where the numbers say, dims the rest, and
  follows a drag. The box and the buttons are only on the test clip, not on an exported copy.
- **Still to build for the editor:** the editor in the CargoFrame window instead of Settings, with more
  than one mark on a clip (the timeline strip is part 9, the click-to-place mark is part 8).


### Phase 12, part 8: click to place the drawn mark (3 Nov 2026)

When "Mark" is set to the window-drawn one, clicking on the picture puts the mark there: a small dot
shows the spot, and a "Mark text" field sets the words written under the circle (empty gives only the
circle). It starts in the middle of the clip.

- **The position is kept as a share of the picture (0 to 1),** so it stays right whatever size the clip
  is shown at, and is turned into the clip's own pixels only when the mark is drawn. The circle's size is
  a tenth of the shorter side, so it reads the same on a small or a large clip.
- **A click does nothing unless a drawn mark is chosen, and while "Crop to an area" is ticked,** because
  the same picture is then used to drag the crop box. Both cases are in the tests.
- **Still to check on a real PC:** that the text is drawn with a readable font on Windows (the drawing
  uses the window's own fonts, so it is part of the owner checklist in `docs/status.md`).

### Phase 12, part 9: a timeline under the picture (3 Nov 2026)

Under the playing test clip there is now a strip that stands for the whole clip: the part that will be
kept is shaded, a thin line follows the playing position, and the two ends have handles. Drag a handle to
move the start or the end; click on the strip to take the clip to that moment. The two number fields stay
and move with it, and "Start here" / "End here" still work.

- **The trim is always in tenths of a second, and at least a tenth of a second is kept,** so the start
  cannot pass the end and the end cannot come back below the start.
- **From the keyboard:** each handle is a slider; the arrow keys move it a tenth of a second, with Shift
  a second. Grabbing a handle never moves the clip (the click is not passed on to the strip).
- **Checked in a real Chromium** with a real clip: the strip fills the width, a drag moves the handles
  and the numbers, and a click on the strip seeks. Not shown on the edited copy, only on the test clip.

### Phase 12, part 10: the video block, and a trigger that makes a video (3 Nov 2026)

The data side of "a trigger that records". Nothing records yet from a trigger (that is the next part);
this part is what layouts, triggers and the sending table need to say first.

- **A trigger has a `media`: `screenshot` (the default, and what every trigger file written before
  this means) or `video`.** The Triggers page has a "Makes" choice; for a video the "Capture" choice (window,
  screen, all screens) is hidden, because the recorder follows Settings, Video. A card warns when its layout
  does not fit (a video trigger with no Video block, a screenshot trigger whose layout has only a Video block).
- **A layout has a `video` block, next to the screenshot block.** A trigger makes a screenshot or a video, so a layout
  with both gets a warning ("keep the video block in a layout of its own"); it is not an error, because
  both blocks can be there while someone is changing a layout.
- **The send rules have no new switch:** the button's "Send the screenshot" switch is the "send the capture"
  switch, and reads "Send the video" in a layout with a video block.
- **The capability table has a `video` row.** Recommended answers, from what each connector already does with
  an attachment: Slack yes; Google (Drive) yes; Jira and Discord with a catch (their attachment size limits);
  Reddit, Teams, Claude and Custom API no, each with the reason. Saving a zip keeps it as `recording.mp4`.
  These are claims about what the connectors can carry; the sending itself is part of the next parts, and
  the real posts to Slack, Discord and Jira stay on the owner's list.

### Phase 12, part 11: a trigger that records, and a capture window that plays the clip (3 Nov 2026)

A video trigger now does what its name says. These are the choices; the recommended answer was taken wherever
there was one.

- **The first press starts recording, the next press stops it** and opens the CargoFrame window with the clip.
  The shortcut is the same both times, so there is nothing to remember; the notice that appears on the first press
  says how many seconds are kept ("only the last 30 seconds").
- **A recording started by a trigger has no ten-minute limit,** because it is stopped by hand; the 30-second
  rolling buffer in Settings still decides what is kept. A recording started from Settings keeps its ten minutes.
- **The tray has "Stop recording and discard"** for when the person starts by mistake: nothing is opened, the clip is deleted.
- **A second press while a capture is open or being prepared does nothing** (as for a screenshot trigger);
  a recording that stopped by itself is reported once, and the next press starts again.
- **The clip is moved into the capture's own temporary folder,** and goes with it when the window closes
  (`recording.mp4`, deleted on drop like the screenshot). Nothing stays in the work folder.
- **The window plays the clip in a Video block** with its length, size and weight. If the window's web view
  cannot play it (H.264 on some Linux systems), the block says so and the clip is still sent.
- **It is sent through the same attachment as the picture,** named `recording.mp4`; so Slack, Discord, Jira and
  Google Drive carry it with the code they already have. The button's "send the capture" switch decides.
- **A destination that cannot take a video is not sent one,** and the reason from the capability table is shown
  in the window and in the result (Reddit, Teams, Claude, Custom API).
- **A recording over 100 MB is refused before it is read,** with the size in the message. Discord's and Jira's own
  limits are not guessed: the service answers and its answer is shown.
- **Not in this part:** editing in the capture window (trim, crop, mark are in Settings only so far), a ready-made
  layout for video, per-connection size hints. They are the next parts.

### Phase 12, part 12: ready-made layouts for a recording (3 Nov 2026)

Four starting points in the layout builder for a trigger that makes a video: **Save a recording locally**,
**Jira bug report with a recording**, **Google Drive upload of a recording** and **Slack message with a recording**.

- **Each is built from the template for a picture,** with the picture block swapped for a Video block in the
  same place and size. The two cannot drift apart: a change to the Jira bug template shows in both.
- **Discord, Reddit, Teams, Claude and Custom API have none:** Reddit, Teams, Claude and Custom API cannot take
  a video, and Discord's upload limit (often 10 MB) makes a 30-second recording a poor default. Anyone can still
  put a Video block in a Discord layout; the window says what the server answers.
- **No new validation noise:** the four are clean for a signed-in connection and ready to send, like the others.

### Phase 12, part 13: cutting the recording in the CargoFrame window (3 Nov 2026)

The first editing the CargoFrame window offers on a recording: **keep only a part of it.** Crop and marks on a
recording are still in Settings, Video only.

- **A strip under the recording** (the same one as in Settings: kept part shaded, a handle for each end, a thin
  line for the playing position, a click moves the picture there) with "Start here", "End here" and "Keep it all".
  The handles also work from the keyboard (arrows a tenth of a second, Shift a second, Home and End).
- **Playing stays inside the kept part:** it stops at the end of it and starts again from its start.
- **The window does not cut anything while the person moves the handles.** The choice travels with the share
  request (`clip_edit`) and the cut is made once, just before sending or saving, into the capture's own folder
  (`recording-edited.mp4`, deleted with the capture). The original recording is never changed, so "Keep it all"
  always works, and a share that is retried does not cut twice.
- **A cut that keeps everything is not made,** and then ffmpeg is not needed at all. A cut that cannot be made
  (ffmpeg missing, a recording ffmpeg cannot read) stops the share with the reason, and nothing is sent or saved.
- **The line beside the button says what goes:** "Video (3.0 s of 9.5 s, cut)"; the size is not shown for a cut
  because it is not known before the cut is made. The 100 MB limit applies to what is sent, after the cut.
- **Tested** with a real ffmpeg (6 s clip, 2 s kept: the zip holds a 2 s video), and with fake recordings for the
  paths that need no ffmpeg. How the strip looks in the real window, and whether a given WebView plays the
  recording at all, are owner checks.

### Phase 12, part 14: cropping the recording in the CargoFrame window (3 Nov 2026)

A **Crop** tick next to the cut buttons puts a box over the recording (80% of the picture, centred).

- **Drag the box to move it, its corner to resize it;** from the keyboard, the arrows move it (Shift: a bigger
  step) and Alt with an arrow resizes it. What is outside the box is dimmed. The box cannot leave the picture and
  is never smaller than 16 pixels.
- **While cropping, the player's own controls give way to a Play/Pause button,** because the box covers the picture
  and would swallow the clicks. Cropping off brings the controls back.
- **Sizes are kept even in the window, and made even again by the program before cutting** (the encoder needs an even
  picture): a crop of 161×101 at 41,21 comes out as 160×100 at 40,20. This is tested with a real clip.
- **The window's edit is now one thing, `clip_edit` (start, end, crop),** replacing the first version's `clip_trim`.
  "Keep it all" undoes the cut and the crop together. A crop alone is enough to make a copy; nothing changes while
  the person drags, the copy is made once when sending or saving, as for the cut.
- **The line beside the button says it:** "Video (9.5 s, cropped)", "Video (3.0 s of 9.5 s, cut and cropped)".
- **Still only in Settings, Video:** marks (a drawn circle or text) on the recording.

### Cleanup after Phase 12 (3 Nov 2026)

A pass over what is in the repository and what is no longer used, done when the video work reached the window.
Nothing here changes what the program does.

- **Branches:** everything on the stacked branches was merged to `main` in pull request #19 (3 Nov 2026), and the
  local copies were deleted. Deleting remote branches is refused from the cloud session (GitHub answers 403). The
  older merged branches have since been removed on GitHub; the fifteen below were still there when this was written.
  All of them are inside `main`, so they can be deleted on GitHub (Branches page) or from the owner's own computer
  with this one command. Only `main` should remain.

  ```
  git push origin --delete chore/remove-unused-code feat/phase12-video-editor-controls feat/phase12-video-export feat/phase12-video-layout feat/phase12-video-mark-place feat/phase12-video-marks feat/phase12-video-preview feat/phase12-video-recording feat/phase12-video-settings feat/phase12-video-templates feat/phase12-video-timeline feat/phase12-video-trigger feat/phase12-video-window-crop feat/phase12-video-window-mark feat/phase12-video-window-trim
  ```
- **Code that nothing used:** `Frame::into_rgba`, `Frame::to_png_small`, `Layout::first_free_position` (the builder page
  places new blocks itself, in `model.ts`), the Tauri command `reload_triggers` and its permission (saving or deleting
  a trigger already reloads the shortcuts in the program), and the unused dependencies `tracing` in `cargoframe-deliver`
  and `@testing-library/jest-dom`.
- **Test-only helpers are test-only:** `find_tools`, `Multipart::with_boundary` and `ClaudeConnector::on_windows` are
  compiled only for tests. `Dirs::kept_zips` was already there and is now the one place that names the "kept" folder.
- **Kept on purpose:** `scripts/windows/try-claude.cmd` (the hand-run Claude delivery test, still on the owner's list),
  `scripts/dev/check.cmd` (the same checks as `check.sh`, for Windows), and every spike script.

### Phase 12, part 15: a mark on the recording in the CargoFrame window (3 Nov 2026)

A **Mark** tick puts a red ring on the recording, with an optional text under it. With this, what the window can do
to a recording matches what it can do to a screenshot: cut, crop and mark.

- **The ring starts in the middle of the picture; click the picture to move it,** or focus it and use the arrow keys
  (Shift: a bigger step). The text is typed in a box that appears next to the tick. One mark, in red: the same ring and
  text as the Settings test (a tenth of the shorter side in radius, the text just under it, outlined in white).
- **The window draws the mark itself on a see-through picture the size of the recording** and uploads it just before
  sharing (`set_clip_mark`, a command only the CargoFrame window has, named by the capture like the edited picture);
  the program then lays it over the kept part with ffmpeg, on the uncropped picture, so a crop and a mark
  together come out as they look in the window. What is shown in the window is drawn by the same numbers, so the two match.
- **The mark shows for the whole kept part.** Marks that appear and disappear at chosen moments are not in the window
  (the program can do it; the window has no place to choose the times yet).
- **While the crop or the mark is on, the player's own controls give way to a Play/Pause button,** because the boxes
  cover the picture. "Keep it all" undoes the cut, the crop and the mark together.
- **A mark that was not uploaded** (the window closed in between, say) stops the share with "The mark was not drawn:
  try again"; nothing is sent. The line beside the button says it: "Video (3.0 s of 9.5 s, cut, cropped and marked)".
- **Tested** with a real clip and a real overlay: a red square in the corner of the mark shows as red in the first picture
  of what is sent, and is not red in the recording itself. Whether the text comes out the same on Windows fonts is an
  owner check, as for the Settings test.

### Phase 12, part 16: small things that came up (3 Nov 2026)

- **The tray's tooltip says when the screen is being recorded** by a video trigger ("CargoFrame is recording your
  screen. Press the video shortcut again to stop."), next to the notice shown when it starts and the tray entry that
  throws the recording away. A recording started from Settings keeps its own indicator on that page.
- **The tests that record a real virtual screen run one at a time** (in the program's tests and in the video
  crate's). Under a busy computer two of them had failed once each with no message: each promises the recorder
  a couple of seconds, and a recorder starved of time returns no clip. They passed alone and in loops.

- **Two tests keep the commands in step.** One (in the program) checks that every command is registered, listed in
  the build script and given to at least one window, and that a window is never given a command that does not exist.
  It found a leftover permission for a command that was removed earlier (`allow-copy-text`), now deleted. The other
  (in the page) checks that every command the page calls exists and that none is defined but never called. The page
  test reads the Rust source as text; it declares the single Node function it needs instead of pulling the Node
  types into the whole page project.

### The logo, and an accent colour you can change (3 Nov 2026)

- **The logo is the "Convoy" mark** from the owner's files: three frames moving right, the lead frame carrying an
  arrow, with the two-frame small drawing below 48 px. The eight files are in `assets/brand/` as they were drawn,
  with one change the owner asked for: the colours are the development plan's design system, not the orange and navy
  of the first files. The frames are the text colour (`#1f1e1d` on light, `#f5f4ee` on dark) and the arrow is the
  accent (`#4f8ee0`). Nothing sits behind the mark.
- **The arrow is the accent colour, and the accent is a setting** (Settings, General, Appearance): suggested colours,
  a colour picker and a typed code, with a warning when a colour is hard to see (below 3:1) on the light or the dark
  theme, and a "Reset to blue". It is saved in `general.json` as `accent` (an older file without it gets the blue, a
  value that is not a colour counts as the blue). The text on an accent button turns white when the dark text would
  read worse. It colours both windows (a capture window kept ready between captures reads it again for each capture)
  and the arrow of the tray icon.
- **The logo in the app** is one component (`Logo.svelte`) that draws the mark with the theme's text colour and the
  accent as colours, so it follows both the theme and the accent. It is in the Settings sidebar. The capture window
  has no header, because its layout is the owner's own design.
- **Icon files** (`app/icons`) are drawn from the same artwork by `scripts/dev/render-icons.mjs`, transparent, with
  the frames in a mid-grey (`#8b8a84`, between the plan's two quiet-text colours) so they show on a light and on a
  dark taskbar, and the blue arrow. This answers the open question in the brand notes about surfaces that cannot
  switch theme. The tray icon is two layers (frames, arrow) joined in the program so that the arrow takes the
  accent; the executable, installer and window icons keep the default blue.
- **Not checked on a real Windows desktop:** how the icons look in the taskbar, the tray and the installer, at 100,
  125 and 150 percent scaling, and the colour picker in WebView2.

### The capture window, after the first real use (6 Nov 2026)

The owner tried the window and listed what was awkward. Each item and what was decided:

- **The screenshot toolbar is one line.** Icon buttons only (each with a name and a tooltip). The eight colours and
  the three thicknesses moved into one small button that shows the current colour and opens a panel; undo, redo,
  reset crop and clear all became icons. A block too narrow for that wraps rather than cutting anything off.
- **The video has the playback buttons people know**, laid over the top of the picture, see-through, shown while the
  pointer is over the picture or a button has focus: play/pause, stop (back to the start of the kept part), slower,
  faster (0.25, 0.5, 1, 1.5 and 2 times), mute and volume, and full screen. A click on the picture plays or pauses,
  a double click goes full screen, and Space, K, F, M and the arrow keys work when the picture has focus. The
  browser's own bar is not used, so the recording looks the same in WebView2 and WebKitGTK.
- **The timeline is a thin track the full width of the picture** with the two cut handles, the shaded kept part and
  the playing position. "Start here" and "End here" are gone: the handles do the cutting. (The Video page in Settings,
  which tests a recording, keeps its own buttons.)
- **Crop and mark take turns.** One of them has the mouse at a time. *Crop* shows the whole picture with a box that is
  already what will be sent; *Apply crop* leaves the mode and the window then shows only the cropped part (the
  recording is laid out so the box fills the picture, and the rest is clipped), *Cancel* puts back what was there
  before, and *Edit crop* and *Reset to full capture* are there afterwards. The mark is placed in the cropped picture;
  while the box is being set it stays in view but cannot be moved. Starting one tool while the other is open ends the
  other and keeps its result. *Reset edits* undoes the cut, the crop and the mark together.
- **Not checked on a real desktop:** full screen from a page inside WebView2 and WebKitGTK, and hover on a touch screen
  (there is none: the buttons are also reachable with the keyboard).

### Which button sends what: tick boxes (6 Nov 2026)

The owner found the line of pills under every block took too much room and wanted the choice to be something to
tick, colour-coded to the button, up to five side by side, safe, and easy to find. Decisions:

- **A small row of boxes on the top edge of every block, one per sharing button.** Each box has the button's
  destination colour and a ✓ when ticked, so colour is never the only sign; two buttons to the same kind of service
  get a small 1, 2. The row sits on the edge of the block, not under it, so no layout space is used; the Logs block's
  All/None moved next to its title to make room. The old pills ("✓ Jira", "✕ reason", "Not sent") are gone.
- **The boxes start as the layout says and are the choice for this capture.** A box is ticked at the start when the
  button's rules send the block. Clearing one leaves the block out of that button's share only; ticking a block the
  button had switched off (the picture, the files) sends it this once. Nothing is saved back to the layout.
- **A box that cannot be ticked is shown dashed and says why on hover**: the destination cannot take it (the reason
  from the capability table) or the button has no field for it. **A box the button cannot work without stays ticked
  and ringed**: the prompt of an AI chat and any field that the *Destination fields* page marks as required (the app
  tells the layout checks which fields those are).
- **The sharing code decides, not the window.** The window sends the ticked block ids with the share. The Rust side
  (`cargoframe_layout::select`) refuses a box for a block the destination cannot take, a block the button has no field
  for, a block that is not in the layout, and clearing a required one, with a sentence for each; it then drops the
  cleared blocks' fields, prompt, files and picture. A Custom API whose request uses a field that was cleared is
  refused by name ("The request uses {{summary}} but nothing fills it") and the share is kept, as before.
- **Hovering or focusing a button, or one of its boxes, outlines every block that button sends.** The outline is in
  the button's colour; the layout does not move.
- **The line under a sharing button is one short line** ("Sends: Screenshot · 3 files (12 KB) · Prompt → Release
  notes") with the whole text and the note in its tooltip. A button block only one row high hides the line and says
  the same in the button's tooltip.
- **At most five sharing buttons per window.** The builder disables "Add a sharing button" at five, says why, and the
  layout check marks a sixth button as unable to send, so a hand-edited file cannot get round it.
- **In the layout builder the lines for text and dropdown blocks are now choices** (not sent, the prompt, or one of
  the destination's fields), taken from the destination's own field list so a typo cannot happen. A field another block
  already fills is shown and cannot be taken twice; a field typed by hand in "Fill the service's fields" is kept in the
  list; Claude's chat dropdown shows that it is always used. The picture and the files keep their switches under "Send
  rules". A button that only saves a zip keeps plain lines.
- **Not done:** per-block choices for several Files blocks on one button (the switch covers them all), and changing the
  choice from the block's own "Sent by" list (it stays a plain list; change it on the button).

### Several windows, the window in focus, and sound (6 Nov 2026)

The owner asked for up to ten CargoFrame windows at once, for a video to be able to record just the window in focus,
and for the video to have sound (the computer's by default, no microphone), chosen in the layout. Decisions:

- **Up to ten capture windows, each its own capture.** Pressing a shortcut while another capture is open opens a new
  window instead of replacing it (the new one is placed a little below and right of the last, so they fan out). The
  eleventh press says so in a notification and does nothing. Each window has a label (`capture`, `capture-2` …) and its
  own session, its own ticked boxes, its own edited picture and mark, and its own capture folder; closing one forgets
  only that one, and "Send" in one window never touches another. Window events (`session-changed`) are sent to one
  window, and the capability file lets `capture-*` use the same commands as `capture`. Only one capture is *started*
  at a time (the screenshot or the recording stop is quick), but any number of finished ones stay open.
- **What a video records is set in the layout's Video block,** not in a global setting, because the same person has
  a "bug clip of this window" layout and a "tour of my screen" layout. The block has two settings: **Record** (*the
  whole screen*, or *the window in focus*) and the sounds (*sound of the computer*: on / off / one device;
  *microphone*: off / on / one device). New blocks and old layouts get the screen, the computer's sound on, and no
  microphone.
- **The window in focus is the one that has the focus when the first shortcut is pressed,** as it is placed and sized
  then (the visible frame on Windows, without the invisible borders). The recording does not follow it if it moves
  or is resized. If the system does not say which window it is (Wayland, nothing focused) or it is a stub smaller than
  16 pixels, the whole screen is recorded and the notification says so. A part of the desktop is cut out by ffmpeg's
  own capture (`gdigrab -offset_x/-offset_y/-video_size`, `x11grab` with `display+x,y`); on Windows, Desktop
  Duplication only sees one screen, so a window recording uses GDI (which sees the whole desktop, any screen).
- **Sound by backend.** Linux: PulseAudio (PipeWire answers the same way): the computer's sound is
  `@DEFAULT_MONITOR@`, the microphone is `default`, and the layout can name one device (the list comes from
  `ffmpeg -sources pulse`; a name ending `.monitor` is a computer sound, the others are microphones). Windows: ffmpeg
  has no way of its own to record the sound of the computer, only DirectShow devices, so the computer's sound is
  recorded when the PC has a loopback device (*Stereo Mix*, *What U Hear*, *virtual-audio-capturer*, found by name)
  and the notification says what to turn on when it has not; the microphone is the first DirectShow microphone. A
  native Windows loopback capture is a later step and is **not** built. _(Built in the second 7 November round: see
  "What the computer plays" below. Stereo Mix is no longer needed.)_
- **Sound never costs the picture.** No sound system on Linux (checked by looking for the PulseAudio socket, because
  asking ffmpeg takes seconds), a device that is not there, or any other reason ffmpeg gives up in the first
  moments: the recording goes on without sound and the notification says why. Two sounds are mixed into one track
  (`amix`), AAC at 128 kb/s, 48 kHz stereo; a third is ignored.
- **The clip keeps its sound through the export.** The probe says whether a recording has a sound track
  (`Clip.has_audio`); the export copies it (AAC), cut with the picture, and drops it only when there is none. The
  player shows the volume and mute buttons only for a clip with sound and says "No sound" otherwise.
- **Not checked here (no audio hardware, no real desktop):** the sound devices themselves (Pulse monitor and
  microphone, Windows loopback), a window recording of a real GPU window, DPI scaling with GDI on Windows (ffmpeg's
  GDI capture may take a scaled screen at the scaled size), and ten windows on a real desktop.

### A one-button installer, and a check for the programs CargoFrame uses (6 Nov 2026)

The owner could not build the app, does not want build tools (Rust, Node, Visual Studio) on the PC for security
reasons, and asked for the tool to check that the programs it needs are installed, and for an installer that is a
single button. Decisions (taken for them, the safest option each time, while they were away):

- **Nobody has to build anything.** CI builds the Windows installer; a version tag makes a draft release with one
  Windows file, `CargoFrame-Setup.exe`, and the Linux package. The README's Windows steps start from that download.
  Building from source stays documented, for developers only.
- **The installer is one page with one button.** It says what will happen, and its button reads **Install** (or
  **Update** over an existing copy). There is no welcome, folder, shortcut or options page and no finish page; the
  progress bar closes by itself and the installer opens CargoFrame. It is still per user (no administrator password,
  everything under `%LocalAppData%` and `HKCU`). "Run CargoFrame when I sign in" is on, because CargoFrame is a tray
  program that only works while it runs; an upgrade keeps an earlier "off", Settings, General changes it, and
  `/NOSTARTUP` leaves it off for a silent install. The window installer makes no desktop shortcut (the Start menu has one; silent installs keep making one).
  `installers/windows/click-test.ps1` opens the real window on a Windows runner, presses the button and checks the
  result, with screenshots.
- **What CargoFrame itself needs is nothing but Windows 11** (the web view, WebView2, is part of it; the installer
  fetches it from Microsoft only if it is missing). **ffmpeg is the one optional program** (video); on Linux also
  `xdotool` (pasting into a Claude chat, X11) and a sound system (PulseAudio or PipeWire).
- **Settings, Setup** checks them and shows what each is for. The number of missing programs is on the tab. The
  first time CargoFrame is started by hand it opens on this page (a marker file `setup-seen` in the settings folder
  makes it once only). On Windows, one button, **Install ffmpeg**, runs
  `winget install --id Gyan.FFmpeg --exact --silent --accept-package-agreements --accept-source-agreements
  --disable-interactivity`: the arguments are fixed in the program (no text from the screen or a file reaches a
  command), the package is Windows' own catalogue entry installed per user, nothing runs as administrator, it has a 15
  minute limit, only one install runs at a time, and a failure shows winget's own message with a "Try again" button.
  When winget is missing, the page says to get "App Installer" from the Microsoft Store or to choose an ffmpeg folder
  under Video. On Linux the program never installs anything: it shows the command for the distribution (`apt`, `dnf`
  or a generic line) with a copy button, because installing needs the user's password.
- **Why winget and not a download of our own.** A download we do ourselves would mean choosing a build of ffmpeg,
  checking it ourselves and keeping the link alive; winget does that with Microsoft's catalogue, its hash check and
  its own record of what is installed, and removes it with the usual "Uninstall".
- **Computer sound on Windows** _(superseded: CargoFrame now listens to the output itself, see "What the computer
  plays" below)_. The Setup page names the default output and has a button that opens the Windows sound settings.
- **ffmpeg is found without a new PATH.** After winget installs it, the app looks in winget's links folder as well,
  so no sign-out is needed; if it still cannot find it, the message says what to do.
- **A release can be made without pushing a tag.** The release workflow can be run by hand with the tag left
  empty: it builds the tip of the chosen branch, runs the same checks (silent install, upgrade, uninstall and the
  window click test), and makes a *draft* release that points at that commit; GitHub creates the tag `v<version>`
  when the owner publishes it. Publishing starts the workflow again through the new tag, which now sees the release
  is already published and does nothing. This was added because the tool that prepared the work was not allowed to
  push tags. Running it again refreshes the same draft: the files are replaced and the draft is re-pointed at the commit just built, so publishing it never puts the tag on an older commit than the files.

### Feedback round, 7 Nov 2026: twelve changes (made while the owner was away; the safest option each time)

The owner asked for the app to be as friendly as possible **and** to need the least maintenance. Every item below was
decided with those two rules.

- **Two scroll bars on General, and the "inside" bubble.** Fixed (the page scrolls in one place); the title bubble was
  cut off and said nothing, so it is gone.
- **Setup reads the default sound output.** On Windows the page asks for the current default output device by name and
  says whether videos can include its sound (Stereo Mix or a similar loopback device must be on). It is read when the
  page opens and by *Check again*; nothing is changed on the PC. Only unit-tested and run on Windows CI; not yet seen on a real PC.
- **Connections moved under Setup.** One page, "what CargoFrame uses, then where you share to". The old address
  `connections` still lands there and scrolls to it; the tab and the guide use the same page.
- **Discord without a bot (webhooks).** The easy way is a webhook link per channel (made in the channel's settings,
  pasted once). A bot token stays as the last resort for people who want the lists. Posting **through the person's own
  Discord account** was declined: automating a user account breaks Discord's terms and can get the account closed. A
  webhook cannot list servers, channels or threads, so: the channel is one of the links the person added, a forum is
  posted to by *thread name*, an existing thread by pasting its link. Slack has no webhook mode here because a Slack
  webhook cannot attach files; Slack stays a bot token.
- **Dependent dropdowns.** A dropdown can *narrow by* another (server, then category, then channel or forum). Each level
  can be *optional* and is skipped when empty; with no server the share is saved locally. Where a service gives no list,
  the person types, searches or pastes. Set in the layout editor, per dropdown.
- **Last choices are remembered.** The last five per dropdown, newest first, the list starting on the last one used.
  Kept on this computer in the window's local storage, per layout and block: values and labels only.
- **Forum and thread names as a search.** Titles can follow a convention (`[PROJ-123] short title`), and the typed text
  searches the known threads. The Discord guide proposes the convention in one sentence.
- **A button to get the token.** Beside each sign-in field a button opens the service's own page. All the addresses are
  in one file (`ui/src/lib/connectorHelp.ts`): the one place to change when a service moves a page.
- **A local program a connector needs.** The Claude desktop app is listed on Setup and on the connection's form; on Windows
  one button installs it with winget (the same fixed command shape as ffmpeg), and the download page is always one click away.
- **Screenshot and video in one layout.** The video block has *Also take a screenshot when the recording ends*; the
  screenshot block is empty until then; the video block has a *Take screenshot* button. A still goes to Jira, Slack,
  Discord, Google and the local zip. Teams, Reddit, Claude and Custom take pictures only: there the screenshot is sent
  when the video box is unticked, and the window says so.
- **In-app guides.** A guide for each connector and for the first capture, *Data from files* and *Destination fields*,
  opened from Settings only. It goes to the right page, boxes the field in the accent colour and says one short
  sentence. The steps are data (`tours.ts`), so a guide is edited by changing text; tests fail when a step points at a
  field that no longer exists, so the guides stay true without anyone remembering to check them.
- **Discord is two files.** The bot way stays in `discord/mod.rs`; the webhook way (about 300 lines) is in `discord/webhook.rs`, so
  a change to one cannot disturb the other.
- **Kept simple on purpose:** no new settings file, no new background process, no new dependency for any of the twelve.

### Second 7 Nov 2026 round: one path to post, what the computer plays, clean-up, formatting

The owner tested the installer ("works well") and sent twelve more points plus "there is no way to reset what the
install stores". The same two rules applied: as friendly as possible, as little to maintain as possible.

- **What the computer plays (bug).** ffmpeg on Windows can only record sound *inputs* (microphones, Stereo Mix), which
  is why videos had no sound and the Windows sound settings opened on the Recording tab. Fixed at the root:
  `core/video/src/loopback.rs` asks the Windows sound system for what the speakers play (WASAPI loopback, crate
  `wasapi`) and hands the samples to ffmpeg through a local TCP feed (`pcm.rs`). The video block has **Sound from**:
  everything the computer plays (default), or the program in focus (its process and the programs it started; if it
  cannot be found, everything is recorded). No device has to be switched on. The sound button opens the **Playback**
  tab. Linux still uses PulseAudio's monitor. *Only compiled on Windows CI and tested on Linux with a fake source; it
  needs one run on a real PC.*
- **One path to post (Discord and the rest).** A layout has **one** "where to post" dropdown per connection (validation
  refuses a second). It is a path: server, then category (optional), then channel or forum. Choosing a lower level no
  longer resets a higher one; a higher one resets only what is below it.
- **Threads are the second step of the path.** After a channel or forum, a **thread or post** box offers *New message or
  post* first, the threads *used before*, and the listed ones. It is searched (lists can be long), narrowed to titles
  that contain the Title text being typed (with *Show all* to undo it), and accepts a pasted link or id. The layout
  stores this as `deeper` on the dropdown, so a connector with something "inside" a choice can use it without new UI.
- **Why thread posts failed, and what changed.** A Discord webhook posts to *its own channel*; a thread belongs to that
  channel, so a thread sent through another channel's webhook is answered "unknown channel". Thread posts now go through
  the webhook of the thread's own channel (`thread_id` on the call), and a thread link is read for both ids. This could
  not be run against real Discord here; the unit tests use a mock that behaves as the documentation says.
- **Webhooks cannot list threads.** In webhook mode the list is what was posted to before (remembered) plus a pasted
  link. A bot token lists the threads. Said on the page instead of failing quietly.
- **The last path is the default.** The last choice at every level of the path (channel and thread included) is the
  starting point of the next capture, with the last five in the list.
- **Layouts saved before still work.** A layout with a separate Channel dropdown and Thread dropdown keeps working (the
  builder shows a warning on the thread box). A second dropdown for the same list is refused when saved. Nothing is
  rewritten behind the owner's back.
- **"Show me how" links are gone; Guides stay.** One way in, in the Settings menu.
- **Data from files is a sentence.** For a text file, *Between two pieces of text* shows **Text before it, The value,
  Text after it** (empty = to the end of the line; a filled one lets the value run over lines). The search pattern is
  built from the two texts (`settings/between.ts`); the regular-expression format stays for people who want a pattern.
- **"Destination fields" became "Extra fields".** The path to post is now chosen in the layout; what is left on that page
  is boxes beyond it (Jira Priority, labels). The page, its files and its guide are kept so nothing saved breaks; only
  the words changed.
- **Setup checks show a spinner, then a tick.** The page runs the checks every time it opens; each row shows a small
  spinner on the right, then a check or a warning. Details are folded away until the row is opened.
- **Notifications can be turned off.** General has two switches: *Say when something happens* (started, recording,
  shared or saved) and *Say when something goes wrong*. Both default to on. Settings: `General.notifications`.
- **Your data.** General, *Your data* lists what CargoFrame keeps on this computer with its size: work in progress,
  kept zips, logs, downloaded updates. Each kind has a clear button. *Reset CargoFrame* deletes settings, connections,
  sign-ins and data, and keeps the program and the folder the person chose for saved zips. It only touches the two
  folders CargoFrame owns (`core` path checks in `app/src/cleanup.rs`, tested with temporary folders).
- **Text formatting, per service.** A plain-text box in the window has buttons for bold, italic, underline, code, quote,
  bulleted and numbered lists (and Ctrl+B, I, U). The text is stored in one neutral markup; each connector converts it
  when it sends (`core/connectors/src/richtext.rs`: Slack `*bold*` and `_italic_`, Jira `+underline+` and `{{code}}`,
  Teams HTML, Discord and Reddit Markdown). Only the buttons that every service the box is sent to can show are offered
  (Slack and Reddit have no underline), and a box sent only to a title gets none. A layout can switch the buttons off per
  block. **Colour is not offered**: only Jira and Teams could show it, so most services would silently drop it.
- **Kept simple on purpose:** no new settings file, no new dependency apart from `wasapi` (Windows only), no new
  background process.

### Flow review, 8 Nov 2026: Settings by content, and what a large company needs

The owner asked for duplicated features to be found, the Settings sections to be organised by what they hold, a code
review, and the app to suit companies of thousands of people (connectors that can be left out of a build, other
programs handing data to a layout, company sign-in, accessibility).

- **The sidebar is in three groups, in setup order.** *Get started* (Setup, which still holds Connections, as asked on
  7 Nov), *Captures* (Layouts, Triggers, Data from files, Extra fields, Recording) and *CargoFrame* (General, Your
  data, About). Layouts now come before Triggers because a trigger picks a layout. A new window opens on Setup.
- **General was split by content.** General keeps appearance, startup, notifications, *When sharing fails* (the old
  Safety box) and *Windows kept ready* (the memory setting). *Your data* holds what is kept, clearing, reset, and
  export and import. *About* holds the version, updates and the speed and memory numbers. An update notice opens About.
- **The second video editor is gone.** Settings, Video had its own *Record until I stop* and *Trim, crop and mark a copy*,
  written to try ffmpeg before the CargoFrame window could do it. The window does all of it now, so the page (renamed
  *Recording*) keeps ffmpeg, capture and compression, and a 5-second test. About 1,600 lines and five backend commands
  went with it. When ffmpeg is missing the page sends you to Setup, the one place that installs it.
- **Linux trusts the system's certificates.** Windows already used the operating system's store; Linux used a list built
  into the program, so a company root certificate (network inspection) broke every connector there. Both now use the
  system store (`platform-verifier` in `core/net`).
- **The CargoFrame window's commands are an exact list.** The test was a list of forbidden commands that had gaps (newer
  commands such as the reset were not on it). It now compares the window's grant with the sixteen it needs, so a new
  command can only reach that window on purpose.
- **Planned, not built in this round:** fold Extra fields into the layout's routes; let the layout alone say what a
  capture records; one Cargo feature per connector; a managed folder and `policy.json`; `cargoframe open` for other
  programs. Each is described in `design.md`, *Flow review* and *For companies*.

### Connector round, 8 Nov 2026 (on a branch, for the owner's review)

- **One Cargo feature per service**, in `core/connectors` and forwarded by the app. The settings models stay in every
  build, so a saved connection of a service left out still reads and says "not in this copy of CargoFrame" instead of
  breaking the file. The window asks the program which services it has (`app_info.connectors`) and hides the others'
  forms, templates and guides. The forms' code stays in the window (a few KB); the code that talks to the service does
  not.
- **X**: the API v2 with OAuth 2.0 PKCE and the person's own Native App, because X gives no shared app and charges per
  post. Pictures only for now (`/2/media/upload`, then `/2/tweets`); a picture description through `/2/media/metadata`.
- **Bluesky**: handle and app password, because it needs no developer app at all, the easiest setup of any service.
  The text's links are marked (facets, counted in bytes) so they show as links.
- **Instagram**: Meta's API only takes a picture from a public address. Running a public server on people's
  computers was ruled out (security, firewalls). So the picture goes to a server the person or company owns (an HTTP
  PUT with an optional key header), then Instagram is told where it is, CargoFrame waits until Instagram has fetched
  it, and publishes. The token comes from the Meta dashboard (no OAuth window to keep working) and is renewed for 60
  days at each test or post.
- **Pictures that are too big are halved until they fit** (PNG, so text stays sharp); Instagram gets a JPEG, its only
  format. One small new dependency, `jpeg-encoder`, only in builds with Instagram.
- **Plain text** for X, Bluesky and Instagram: the formatting marks are taken out (a bullet becomes "•"), and the
  window offers no formatting buttons for them.
- **Other programs fill a layout** through `cargoframe open --trigger <id> --set <block>=<text>`: the single-instance
  channel already carries a second launch's arguments to the running copy, so there is no port, no service and
  nothing new to maintain. A trigger rather than a layout is named, so the calling program is captured as with a
  shortcut. Off for every layout until switched on.
- **Fixed on the way:** saving a template said "Saved as a copy" instead of "Saved as your own layout".

### Version 0.2.0, 8 Nov 2026: the layout decides, and a window that never drew

- **A shortcut records or takes a screenshot from its layout.** The owner found the trigger's *Makes* (screenshot or
  video) redundant with the layout and easy to set wrong. Now a layout with a Video block records (a press starts, the
  next one stops) and any other takes a screenshot. The trigger keeps *Screenshot of* (the program in focus, the screen
  under the mouse, all screens), shown only for a screenshot layout. Old trigger files keep their `media` field, which
  is read but no longer used, so nothing breaks and nothing is rewritten.
- **A window whose layout had a dropdown stayed on "Loading…" (fixed).** Since the thread step of 7 Nov, the window
  binds each dropdown's second step, and the value was missing until the person chose something; Svelte refuses to
  bind a missing value to a component that has a default, so the window never drew. Every dropdown now starts with an
  empty second step. The tests of single blocks could not see it, so the end-to-end check on a virtual screen now uses a
  layout with a dropdown (it failed without the fix and passes with it), and the whole window is drawn in a test for
  each kind of layout.
- **0.2.0** gathers the flow review, the connector round (X, Bluesky, Instagram, a build switch per service,
  `cargoframe open`) and these two changes.


### Wayland, 8 Nov 2026: through the desktop, not around it

Wayland lets no program listen to keys, read the screen or ask which window is in focus. Before this, CargoFrame took
a portal screenshot of the whole screen, its shortcuts never fired (the plugin only hears X11 programs), recording was
refused and pasting into Claude failed. Each is now asked of the desktop, and the program picks the way by itself.

- **Shortcuts are handed to the desktop**, which runs `cargoframe open --trigger <id>`; the running copy takes it over
  (the same path other programs use). GNOME: custom shortcuts in its keyboard settings, because every GNOME version has
  them and its GlobalShortcuts portal only arrived in GNOME 48. sway and Hyprland: bound live over their IPC socket at
  each start, so their config files are never written. KDE and others: the portal's GlobalShortcuts. Where none of
  these exists, Settings shows the command, with a Copy button. The plugin is not used on Wayland: it would only hear
  keys pressed in XWayland programs, which looks like a bug.
- **The window in focus comes from the compositor** (sway and Hyprland sockets, a short KWin script on KDE) or, on
  GNOME and others, from XWayland's active window, which the compositor clears when a Wayland window takes the focus.
  GNOME has no way at all for Wayland windows; the window says so instead of a vague "could not be read".
- **`grim` first on wlroots desktops**: no portal round trip, and sway set up with only the wlr portal has no
  screenshot service at all (it needs the GTK portal beside it).
- **Recording goes through the portal's screen sharing and GStreamer.** ffmpeg cannot read the PipeWire stream;
  GStreamer's `pipewiresrc` can. GStreamer writes raw video to CargoFrame, which passes it to ffmpeg over a local
  connection (as the Windows sound already is), so the recorder, the ring of segments and the export stay the same.
  The node is opened by number, not through the portal's file descriptor, because handing a descriptor to a child
  process needs unsafe code; a desktop that only allows the descriptor would need that changed.
- **GNOME and KDE allow no program to press keys in another**, so a Claude share there opens the chat and leaves the
  message on the clipboard, and says to press Ctrl+V. sway and Hyprland use `wtype`.
- **Tested on a headless sway desktop** in CI (`scripts/e2e/wayland-capture.sh`), also run as a GNOME-like desktop to
  cover the XWayland focus, the portal screenshot and GNOME's settings. Real GNOME, KDE and Hyprland sessions are the
  owner's to try.

### 0.3.0, 8 Nov 2026: data from files as a flow, links in the guides, formatting you can see

- **Data from files is a flow, not a format.** A rule now reads: *If this file is found* (its name, part of it or a
  pattern; the newest, or all of them) *then* add it to the files and/or read values. A value is one of three things
  people know how to describe: what is written after a name (`GPU: RTX 4070`, `"version": "1.2"`, `name = …`), the
  text between two pieces (the end is the end of the line unless one is given), or the whole line with a word; the
  first, the last or all of them, with a text for when nothing is found. There is no format to pick: the kind of file
  is known from its name, so a JSON, YAML, TOML, INI or XML file is read by key and anything else as text, and a
  broken JSON file still gives what is written after the name. Each value is its own variable, `{{rule.<key>}}`,
  named after what the person calls it. Files found by a rule that adds them are ticked in every Files block. Rules
  made before 0.3.0 keep working as they were (one value, keyed by the rule's id) and can be made simpler in one click.
  The machine's configuration (a `system_info.txt` with `GPU:`, `CPU:`, `RAM:` lines) is the example the page leads with.
- **Guides link to the web page they talk about.** A step that used to say "the button beside it opens the page" now
  shows the page as a link in its bubble ("Create a token"), opened in the browser. The forms' buttons and the guides
  share one list of pages, so a page that moves is changed once.
- **The formatted box shows its formatting.** A Text block gets *Message of* ticks in the layout builder, one per
  sharing button to Jira, Slack, Discord, Reddit or Teams: a ticked box is that button's message (its description,
  message or text), and only then gets formatting. Before, it needed a field mapping made by hand on the button, so
  the buttons seemed not to work. The box draws bold, italic, underline, code, quotes, bullets and numbers as they
  look; the `**` of a mark show only while the cursor is at it, so they can still be typed over. The text itself stays
  the marks, so the conversion per service (`richtext.rs`) is unchanged and the box reads the marks exactly as it does.
  Shortcuts: Ctrl+B, Ctrl+I, Ctrl+U, Ctrl+E (code), Ctrl+Shift+9 (quote), Ctrl+Shift+8 (bullets), Ctrl+Shift+7
  (numbers), as in Slack and Google Docs; Enter goes on with a list and ends it on an empty item; a paste comes in as
  plain text; Ctrl+Z and Ctrl+Y undo and redo. Only the marks every ticked service can show are offered (no underline
  for Slack or Reddit). A box that is nobody's message stays a plain text area.

### 0.3.0, 9 Nov 2026: Data & fields, formatting in the layout, GitHub

- **Extra fields become *Fill fields*, beside *Read from files*.** One sidebar entry, *Data & fields*, with two tabs,
  because the second mostly uses what the first finds. A field fill is one field of a service and the steps that
  fill it on every share: *Always* or *If* a value (one read from a file, the program, the project, or the field
  itself) *is found / is not found / is / is not / contains* a text, *add* or *set* a text, *and* more. *Add* is one
  more value in a list field (a label, given once), a new line in a description, or words after a title. It applies
  in every layout that shares there, or in the ones ticked. The same file (`infotypes/<id>.json`) keeps the field's
  kind, list and *required* for a custom field, so nothing old is lost: a starting value from before is shown, and
  saved, as the step "if this field is empty, set it to …".
- **No duplicate ways to fill a field.** A block of the window is sent in a field from the sharing button (the one
  list in *What this button does with each block*); everything that is not a block is a field fill. The button's
  old list (a field from a block, a value from a file or a fixed value) is gone: a value set there before 0.3.0 is
  listed under *Fields filled on each share* with *Move to Fill fields*, which makes the same fill for that layout.
  Until moved, it is still sent as before.
- **Formatting in the layout builder.** A Text block that is a message (*Message of*) gets, in the builder, the same
  formatted box and buttons as in the capture window, so a starting text such as ``Seen in `{{app.exe}}`
  **({{project.name}})** on *{{capture.date}}*`` is written formatted once; each capture fills in the values inside
  the marks. `{{variables}}` are shown as such in the box. The ready-made layouts for Jira, GitHub, Slack, Discord and
  Teams start with that formatted line. The value-from-a-file list there offers each value (`{{rule.gpu}}`), not
  each rule.
- **GitHub connector.** A fine-grained token (Issues, and Contents for pictures), a repository (another one can be
  picked per layout), GitHub Enterprise Server by its API address. A share opens an issue (title, Markdown
  description, labels, assignees, milestone, issue type) or, with an issue number, comments on it and adds the
  labels. GitHub's API cannot attach files, so the screenshot, a recording and the zip go in a branch of the
  repository kept for them (`cargoframe-attachments`, made from the main branch the first time) under
  `cargoframe/<day>/`, and the issue shows the picture and links the files; the connection can instead send text
  only. Each file and the issue are recorded as done, so a retry never doubles them. Underline is written `<ins>`;
  quotes and lists get the empty lines GitHub needs. Two templates: *GitHub issue* and *GitHub comment on an issue*,
  and a guide.


### 0.3.0, 10 Nov 2026: the polish round

- **Fixes.** The guide menu no longer adds a second scroll bar (the sidebar scrolls on its own, the page does not).
  The layout builder gives the grid and the block settings half the width each when there is room, one below the
  other when there is not. Text on a screenshot can be typed again (a click no longer took the focus away from the
  box it had just opened) and has bold, italic and *On a box*; clicking a text brings it back to change.
- **The guides are grouped.** The usage guides come first; the ones for connecting a service sit under *Connect a
  service*, below them.
- **A sign while recording.** A red outline around what is recorded and a red dot blinking once a second (each can be
  switched off in *Recording*, the dot's corner chosen). They are native windows, not web pages, so they cost almost
  nothing: on Windows left out of every capture, so never in the recording; on X11 drawn outside the recorded window;
  on Wayland not possible. This needs `unsafe` Win32 calls, kept in one file of its own crate (`core/indicator`).
- **The recording follows the focus.** While recording, which program is in front is noted about once a second; when
  it ends, the one used longest names the capture and gives the project folder, and the window says which programs
  were used. Nothing is read from a program that was only passed through.
- **Video crop and marks like the screenshot's.** Crop is a frame dragged on the picture, then *Confirm*; the single
  ring became marks drawn with the screenshot editor's tools (pen, square, circle, arrow, text, colour, size), laid
  over the export by ffmpeg.
- **Several subfolders in a Files block**, separated by commas, with a note under the box.
- **Text sent in a field.** A Text block says in which field of each sharing button it is sent (*Sent in*: a Jira
  summary or description, a Slack message…); the formatted box follows from the field that is a message.
- **The values list.** The starting text of a Text block is written with every value listed on its right (one above
  the other when the panel is narrow): a search box, the most used first (date, time, program, project, window
  title), then the program, the project, the capture, values from files, pictures in the text and links. The quick
  buttons and the two drop downs are gone, as they listed the same values twice.
- **Tables and code blocks.** Each service that can show them gets them its own way (a Jira table and `{code}`, an
  HTML table for Teams, Markdown for GitHub and Reddit); Slack and Discord get code blocks, and a table as aligned
  lines in one. In the box a table is a grid: type in a cell, Tab to the next, ＋ for a row or a column, × at the top
  of a column or the end of a row to take it out, as in Jira. The text keeps it as `| a | b |`, so nothing else
  changes.
- **Pictures in the text.** `{{capture.screenshot}}` and `{{capture.recording}}` put the picture or the recording where
  they are in the text, for the services whose API allows it: Jira (attached once, shown with `!name|width=100%!`, even inside a
  table: a name alone is a 200 × 183 box on Cloud, so 0.9.2 shows it across the width, as tall as its shape), GitHub (from the attachments branch) and Teams (the picture). The builder offers a *Repro | Highlight* table
  with both. Elsewhere they are left out of the text and the files are attached as before, so one layout works for
  every button.
- **Read text.** A tool on the screenshot: drag over text, the lines found are marked on the picture, copy them all or
  click the ones to copy, or *Try again*, which reads it another way (larger, more contrast, black and white, and
  for tesseract another page mode). Reading is done on the computer: Windows' own reader (no download, in the
  languages of the profile) or tesseract on Linux, which the person installs; nothing is sent. A crate of its own,
  `core/ocr`, so the capture window gets one command and no new permission.
- **Wider layouts.** A layout has 12 columns unless it says more, up to 24: *Columns ＋* beside the blocks adds one on
  the right side, *−* takes the last one away while no block is in it. A layout with more columns opens a wider
  window (no wider than the screen). A layout of 12 columns is saved as before, without the count.

### 0.3.1, 10 Nov 2026: a patch

- **Fixed: a Text block's settings could not be opened in the layout builder** once a data rule read a value from a
  file. The app lists those values among its variables and the values list added them again from the rules, so the
  same value was listed twice and the panel stopped drawing. Each value is now listed once (with the name its rule
  gives it), and a test covers the variables as the app sends them. The fields a sharing button offers are also
  listed once each.

### 0.4.0, 12 Nov 2026: tags, logs, files by hand, combined values, continuous recording

- **A Tags block**, like Jira's labels. At most 25 per block (and 100 characters a tag), kept once each whatever the
  case, so a field never gets the same label twice. It starts from a list in the layout where each entry may use a
  value: `{{rule.gpu}}` tags the graphics card when it is found and gives nothing otherwise, and a value with several
  parts gives several tags. Conditional tags ("if this, tag that") come from values made from other values (below),
  so the Tags block itself stays a plain list. The last five tags used are offered under the box, kept on this
  computer like the last dropdown choices. A block can suggest a list of a connection while typing (Jira's labels,
  a repository's labels); the Jira and GitHub templates start with one.
- **Where tags go, per service.** In a field that takes several values. Jira and GitHub have *Labels*; X, Bluesky and
  Instagram get a *Hashtags* field (added at the end, the text cut first so they stay; Bluesky marks them as tags);
  Slack, Teams and Discord get a *Tags* field, written as a last line. Discord forum tags need the forum's own ids and
  Reddit has one flair, so neither is set from tags yet.
- **A log viewer block.** It reads only a file the capture offers (found by a Files block or added by hand), from the
  capture's copy when there is one, and only the last 4 MB of a larger file. The search keeps the lines with all its
  words, case aside, and marks them; the last 2,000 matching lines are drawn. Nothing of it is sent: copying is the
  way out. It has no sharing boxes.
- **Files added by hand.** The ＋ of a Files block picks files with the system's dialog. Each is copied into the
  capture's own folder at once and listed under `added/`: everything that reads a ticked file finds that copy first,
  so a file chosen anywhere on the computer is never read from there again, and a share checks that a ticked file is
  one the capture offered, as before. 50 MB at most per file.
- **Values made from other values.** Data from files had one value per thing found. A value can now be made of others,
  with choices tried from the top: with no condition a choice fits when every value it names is found, so
  `{{rule.stream}}_{{rule.change}}_{{rule.shelf}}_{{rule.config}}` then `{{rule.stream}}_{{rule.change}}_{{rule.config}}`
  covers "with a shelf, else without" without a condition; conditions (is found, is not found, is, is not, contains)
  are there when needed. They are made after every file is read, with every value the capture knows, in order, so one
  can use another. A rule of only such values reads no file.
- **Continuous recording** (off by default). Holding a shortcut for two seconds asks to record all the time; holding
  one again stops. A press of a video shortcut then hands out the last seconds: the finished one-second pieces are
  copied while ffmpeg goes on (at most a second is not in it yet) and joined into a clip the window opens. Any other
  shortcut does what it always does, and each opens its own layout, whatever started the recording. With the setting
  on, shortcuts act when let go; with it off nothing changes and a press acts at once. Wayland does not say when a key
  is let go, so the tray menu starts and stops it there (and everywhere).
- **The focus in a continuous recording.** A window's place and size can change while it runs, and pieces of
  different sizes cannot be joined without encoding again, so the whole screen is recorded. The red outline follows
  the window in focus, and a layout that records the window in focus opens cropped to the one in focus the longest in
  the clip, a crop the person can change or take away. The program in focus the longest gives the data, as for any
  recording.
- **The sharing boxes and the ring.** The boxes of the sharing buttons start at the block's top-right corner, their top
  on the block's top; the ring of the hovered button goes around what the block holds, not its title.
- **The keys pressed, over a recording** (a switch on the Video block, off by default). While it records, a thread
  looks at the keyboard fifty times a second, the way the system answers "is this key down" (`GetAsyncKeyState` on
  Windows, `QueryKeymap` on X11), not with a hook into other programs' input; presses stay in memory with their time,
  as long as the recording keeps pictures. Keys pressed close together make one line ("hello ⏎", "Ctrl+S"), shown from
  each press until 1.5 s after the last. The window plays them over the clip where the person puts them (or takes them
  off); for the share it draws each line as a picture, all the same size, black with a white outline, and ffmpeg lays
  them over the sent picture at their times from one list (`concat`), after the crop, so they stay where they were
  put. Wayland does not let a program see other programs' keys: the recording says so and goes on. Every key shows,
  passwords too, and the switch says it.
- **A window that is moved** (*Settings, Recording*, off by default). A recording of a region cannot move, so with
  this on the whole screen is recorded and where the window is gets noted ten times a second (`WindowPlace`, one
  connection kept, the window asked by its own id, so another window taking the focus changes nothing). The clip opens
  cropped to it and the crop slides from place to place as it plays and in the sent clip (a sum of ramps ffmpeg works
  out for each frame). It costs a larger picture to encode, hence the switch. A crop set by hand stops following;
  *Follow window* brings it back. The same places serve a continuous recording that has the setting on. Recordings
  made smaller (the height setting) now crop at that scale too: the crop to the window in focus was off on screens
  taller than the setting.
- **Text blocks keep one line.** In a short window a block's share of the height could leave its box a few pixels high;
  the box now keeps at least one line (the block scrolls instead), and *One line high* keeps it at exactly that.
- **Searching the settings.** A box above Setup (Ctrl+F). While it has words, the sidebar lists only the pages and
  settings that have them, and the sections of the page shown that do not are greyed out rather than hidden, so
  nothing moves under the mouse; a result opens its page and lights the setting up. What can be found is a list
  (`settings/search.ts`) checked against the pages' own section titles and `data-tour` names, so it cannot point at
  something that was renamed; the page shown is also matched by what it says on screen.
- **Tidying, kept to safe steps.** Slack, Teams and Discord share one function for the words of a message; the tests of
  `share.rs` and `session.rs` moved to files of their own (3,000 lines); the trigger code reads the recording settings
  in one place; an unused style went.

### 0.4.1, 12 Nov 2026: the time of a recording, and the log lines written then

- **The time over a recording.** The capture now notes when it was made, and a recording when its clip starts on the
  computer's clock (the moment it was handed out, less its length and the part a continuous recording had not
  finished). The window shows the time of each moment over the clip (2026-11-12 14:03:27, the way logs write it), shown
  or hidden with *Time* under the recording, moved and taken off like the keys; the Video block can start with it
  shown. The share sends it the same way as the keys: one line per second, drawn as pictures by the window, laid over
  the sent picture by ffmpeg. Both now go through one command (`set_clip_layer`, with each line's time), so a text over a
  clip is one thing however many there are.
- **Log lines by time.** The log viewer reads the time at the start of each line (ISO dates with or without a zone,
  `2026/11/12 14:03:27,123`, Unreal Engine's `[2026.11.12-14.03.27:123]`, syslog's `Nov 12 14:03:27`, or the time
  alone on the capture's day); a line without one (the rest of a message, a stack trace) has the time of the line
  before. One row holds both searches: one button at its start turns it from the words (shown first) to the time,
  its icon being the search it turns to (a clock, then a magnifier); both keep applying, and a dot on the button says
  when the one not shown is on. The time search keeps the lines written *during the recording* (5 s either
  side, as the program's clock and the recording may not agree to the second), *around the capture* for a screenshot
  (the minute before), or *between* two times typed (a block can start on the recording; the row still opens on the
  words). Times without a zone are the computer's own, or UTC when the block or the person says (Unreal Engine writes
  UTC by default). A file whose lines carry no time it can read says so and shows every line; nothing else is guessed
  (a day written 12/11/2026 could be either way round, so it is not read).
- **Time formats the person writes.** Found by itself, the time missed logs that write it their own way, and logs
  differ too much for any list of formats to be enough. So the time search has a box to write the format the way the
  log does: `[YYYY-MM-DD HH:mm]`, `MM_DD_HH_mm_ss`, `[YYYY_MM_DD] HH:mm -`, `[#][YYYY.MM.DD-HH.mm.ss:SSS]` (`#` is any
  number, a counter or a frame; `*` is anything). The letters are those of the usual date formats (`YYYY MM DD HH mm ss
  SSS`, `MMM`, `hh` with `A`, `Z`, `X` for seconds since 1970); everything else is matched as written, a space matches
  any run of spaces, and other lowercase letters are themselves, so a format reads like the line. Only the time needs
  writing; what it leaves out is filled from the capture (the day, the year), and a line written to the minute covers
  its whole minute. The box shows what a time looks like in the format as it is written, or what is wrong with it.
- **Who sets the format.** In order: a data rule for the file it finds (*In a log viewer, its lines' time looks like*,
  so "if Game.log is found, its times are `[YYYY_MM_DD] HH:mm -`" needs nothing from the person; such a rule may read
  no value at all), the log viewer block, then the last format used for a file of that name, kept on this computer;
  empty, the time is found by itself. The last five formats used are offered in the box, with common ones (Unreal
  Engine, ISO, syslog). *Your data, Forget* forgets them with the other remembered choices.


### 0.4.1, 13 Nov 2026: the layout round, and tabs

- **Rows that hold one line.** A one-line Text block with its title above was still cut in a short window: the
  window's grid gave each row the same share of the height. Each row is now at least as high as the blocks in it
  need to show one line (a title and a line, a toolbar too when there is one; a block over several rows shares its
  need between them), and what is left is shared out (`capture/rows.ts`, with tests).
- **A long label stays in its button.** The label of a sharing button is cut with an ellipsis and is whole in the
  tooltip, first, before where it sends: a button never grows or shows scroll bars.
- **The log viewer.** No background of its own (only the lines' box); opened large it sits in the middle of the
  window over a dimmed one, so a picked line is never under the edge, and it closes with its cross, Escape or a click
  outside. *Open large* and *Close* became an expand icon and a cross.
- **The ring goes round the picture.** A hovered button rings what each block holds; for the screenshot and the
  recording that is now the picture itself, drawn over its edge, not the block with its tools and trim strip.
- **One place for the tools.** The recording's tools moved above the picture, like the screenshot's, as icons named
  on hover (crop, mark, keys, time, follow, take screenshot, reset); the trim strip and what is kept stay under it.
  Letting each person choose top or bottom was weighed and left out: one place is easier to learn and to keep.
  The icons are one list (`lib/icons.ts`, drawn by `Icon.svelte`) shared by the screenshot, the recording and the log
  viewer, where each had its own copies.
- **Dots, not boxes.** The tick boxes in a capsule covered text in some blocks. They are now dots without a
  container: full when the button sends the block, an empty ring in the button's colour when it leaves it out (so it
  is still told which button it is, and full against empty is never colour alone). They sit at the end of the
  block's first row (its title or its tools), which keeps room for them (`--corner`), and on the block's top edge when
  it has no such row. Looked at, the screenshot's picture was a few pixels too large for its frame (the frame's
  padding was not counted) and lost its right and bottom edge; it now fits.
- **Tabs block.** Asked for as a binder. Each tab lists the ids of the blocks it holds, and those blocks keep their
  place on the layout's grid, inside the Tabs block's area: nothing changes for a block that is not in a tab, the
  sending code does not need to know about tabs, and a layout without tabs reads as before. Blocks may share cells
  with their Tabs block and with blocks of its other tabs (`Layout::may_share`, mirrored in `lib/tabs.ts`); the
  checks say when a Tabs block has fewer than 2 or more than 5 tabs, is under 2 by 2, or lists a block that is not
  there, not inside it, in two tabs, or itself tabs. In the builder the names stick out of the side chosen, a click
  opens a tab, and a block dropped inside goes in the open one (moved inside, it keeps its tab); moving the Tabs block
  takes its blocks along, resizing keeps them inside, removing it removes them. In the window a tab's page is the
  same grid from the Tabs block's corner; the blocks of the closed tabs are hidden, not removed, so what was typed
  or drawn in them stays and is sent.
- **A grip for the tabs.** Tried with a block filling its tab, the Tabs block could no longer be picked or moved:
  every click landed on the block inside. A small move grip now sits at its top right, over the blocks of its tabs;
  a click picks the Tabs block, a drag moves it with its blocks. Once picked, its resize corner comes over them
  too, so a block filling the tab keeps its own corner otherwise.
- **Review.** The demo capture no longer needs a button called `send`, and draws an empty picture where there is
  no canvas, so the window tests now open the window rather than its error page (they passed on the error page
  before, as both have a heading).
- **Tabs in the ready-made layouts.** Each template was weighed against what its service takes. Only those with
  much to fill in got one Tabs block, holding the capture where it was: *Screenshot* and *Logs* (the files to
  attach and a log viewer to read them) for the Jira bug report, the GitHub issue, Slack, Discord and Ask Claude,
  and *Recording*, *Screenshot* (taken when the recording ends) and *Logs* for the Jira and Slack recordings. The
  picture keeps its full size in its tab, and the fields beside it gain the room the files took. Templates with
  little to fill in (save locally, Drive, comments, Sheet, Teams, Reddit, X, Bluesky, Instagram, Custom API) stay
  as they were: everything is already in view, and most of those services take no files to read logs from.

### 0.5.0, 16 Nov 2026: values selected in a file, read in several files, written `{map}`

Asked for: Data & fields that are easy to set up, update and maintain; values that can be anywhere in any text file
and written anyhow; the same value read in several files, the newest winning; empty when nothing is found; a shorter
way to write a value than `{{rule.test}}`; and choosing a value by selecting it in a file. A mock-up was approved
first (*Data & fields 0.5.0*), after two rounds of feedback.

- **Selecting, not describing.** Tools that pull a value out of a log (log shippers' parsers, text-to-columns,
  "extract by example" in data tools) all end on the same idea: show the text, let the person point at the part
  they want, and say back how it will be found next time. CargoFrame does that with what logs share: a value comes
  after a label (`LogAI:`, `Maps/`, `"version": "`) and stops at a sign, a space or the end of the line. A selection
  suggests all three (`Find::Pick`: the lines with a text, right after it or from the line's start, up to a text);
  each part can be changed with a click, or by selecting another text in the line (the pen). No pattern language: a
  person who cannot write a regular expression can still say "after LogAI:, to the end of the line, the most recent
  line", and that sentence is what the page shows. The editor runs the same rule as the capture (`settings/data/
  pick.ts` mirrors `core/rules/src/find.rs`, both tested on the same log), so what it shows is what is found.
- **A click takes a word, a drag snaps to words.** Letters, digits and `_` make a word; a drag that starts or ends
  inside a word takes all of it, so `Harbor_P` or `Spawned 12 crew on Harbor_P` come out whole without aiming at a
  character. Lines are one row of 20 px each (the second mock-up's tall rows were too much), with scroll bars both
  ways and only the lines in view drawn, so a 4 MB log scrolls as quickly as a short one. A search like Ctrl+F (n of
  N, ↑↓, Enter, counts per file, only lines with it) finds the line first.
- **Stored per file, shown per value.** A data rule stays "if this file is found, read these values": exports and
  older settings load as they are, and a rule still says whether its file is added to the window and how its lines
  write their time. What changed is that two rules may read the same key; `run_rules` collects every file's answer
  for a key and settles it after reading them all: the newest file (its change time) wins, or with *all* each
  different value, the newest first. The Values tab groups the rules' steps by key, so the person sees one `{map}`
  read in Game.log and Editor.log, not two rules. A value no file has is empty unless it says what to write.
- **`{map}`, safely.** Single braces are read as a value only when what is inside can be one: letters, digits, `_`,
  `.` and `-`, not only digits, and a dotted name only in the groups CargoFrame fills (`app.`, `project.`,
  `capture.`, `rule.`). Jira writes `{code}`, `{noformat}`, `{quote}`, `{color:red}`, `{panel}`, `{anchor}`, `{toc}`,
  `{section}` and `{column}` in single braces, so those names are refused as values and left in the text. JSON, a
  `{0}` placeholder or a name with spaces stay as written. A value is filled in once and its text is never read
  again, so a log line holding braces cannot turn into another value. A custom API's body, where JSON is everywhere,
  reads only `{{…}}`. `{{rule.map}}` and `{{map}}` keep working everywhere.
- **Fill fields moved to Layouts.** Filling a field of a service is about what a layout sends; it sits as a tab of
  the Layouts page now, and the old addresses (`rules/fields`, `infotypes`) go there. Data & fields keeps what is
  read: *Values* and *Files*.
- **What the builder shows.** Typing `{` in a text's starting text opens the list of values (Enter puts one in,
  Escape writes the brace), and *Values* shows the text as the last capture filled it in. Tags offer each value and
  a `name-{value}` form. "Used in" now finds a value written either way, in texts and tags.
- **Steady while ticking.** In the mock-up, ticking the files to read a value in moved the panel: rows changed
  height and the newest/all choice came and went. Each file is now two fixed rows (name and time, then its value cut
  to one line), the *Used* mark keeps its room when hidden, and the choice is always there.

### 0.6.0, 17 Nov 2026: languages

Asked for: the windows and the connectors in French, Spanish, Italian and German (more later), packs updated with
each push, and translations whose sense matches what each control does. Chosen with the person: all four languages
in one round, the computer's language by default with a setting, and a check on every push.

- **English as the key.** The code keeps its English text and each pack maps it to a translation (the gettext way),
  rather than ids like `settings.general.title`. The code stays readable, a text missing from a pack shows in English
  instead of an id, and a reviewer sees the English beside each translation. Two packs: the windows' texts
  (`ui/src/lib/i18n/packs`) load before the window mounts; the program's own texts (connector errors, checks,
  templates, tray, notifications) are embedded in the binary (`core/i18n/packs`) so they work before any window.
- **Translated where shown.** Texts kept in tables or consts are only marked (`msg`, `msg!`) and translated where
  they are shown, so a language change needs no restart of the program: Settings opens again in the new language,
  the tray menu is rebuilt, and windows kept ready are let go. A window already on screen keeps its language until
  it closes, so nothing typed in it is lost. Connector descriptions are translated at the app boundary
  (`Describe::translated`). Logs and saved data stay in English.
- **Whole sentences.** Sentences that were built from pieces ("your " + window, "file" + "s", "the " + time) were
  rewritten as whole sentences or plurals: the other languages change order, gender and case. Where a phrase still
  slots into a sentence (`Could not {what}`), each language has one form for it (the glossary in `i18n.md`).
- **Sense over words.** Each text was translated beside the other texts of its file, and the code was opened where a
  short label was ambiguous; the buttons the help texts name (*Test*, *Done*, *Sign in*) use the button's own
  translation. Doing this turned up English that no longer matched the app (*Settings, Video*, *General, Safety*,
  *Test connection*, the Claude connection's description) and labels never marked at all (the line on each sharing
  button saying what it sends, block names, tick-box hints); those were fixed in English first.
- **What stays English.** The names of buttons on other sites that help texts point at (they are what the person sees
  there), service and product names, queries sent to a service, command lines and data-rule syntax.
- **Checked on every push.** `scripts/i18n/check.mjs` reads the calls in both codebases and fails when a pack misses a
  text, keeps a stale one, or a translation changes a `{name}`; it runs in the local gate and in CI. `--missing`,
  `--merge` and `--where` make the update quick.

### 0.7.0, 18 Nov 2026: Settings regrouped, lighter recording, logs that follow the clip

Asked for: wording closer to what technical tools say (a *trigger* is a *shortcut*, *Raccourci*), two bugs of Data
& fields (a dropped file did not open; a long line hid the panel), recording that eats less, the log time found the
way values are made, the logs following the clip, the Language dropdown beside its title, a new name for Data &
fields, Setup, General, Your data and About reworked, an icon per page, and a tour of the whole program that starts
by itself after an install or an update.

- **Shortcut, not trigger.** What the person makes is the keys and the layout they open: the page is *Shortcuts*,
  the item is a shortcut, its key box is *Keys*. The files, the code and `cargoframe open --trigger` keep the old
  word, so nothing saved or scripted changes. Each language uses the word current tools use (*raccourci*, *atajo*,
  *scorciatoia*, *Tastenkürzel*), and the same review moved French *mise en page* to *disposition*, *journal* to
  *log* in French, Spanish and German, and Italian *acquisizione* to *cattura* (glossary in `i18n.md`).
- **Data parsing.** Chosen by the person from the names offered: the page reads values out of files; filling fields
  had already moved to Layouts.
- **Sections merged first, pages after.** The person asked for the sections to be regrouped by what they are for and
  the pages to follow. What a capture goes to (Connections) leads; how CargoFrame is to the person (language,
  appearance, notifications, startup) is *Preferences*; what it saves or keeps (the folder for a failed share, export
  and import, what is kept, reset) is *Files & backup*, reset last so export comes first; the program on this
  computer (the apps it uses, updates, windows kept ready, speed) is *System*. *Setup* had been both "apps" and
  "connections"; *General* had held a folder and a memory setting beside the theme. Old addresses (`setup`,
  `general`, `data`, `about`, `setup/connections`) still land on the right page.
- **An icon per page**, drawn on the same 24 px grid as the other icons, with the page's name as its tooltip, so the
  sidebar can later fold to its icons without other work.
- **The tour starts once per version.** `tour-seen` in the settings folder holds the version that showed it; a new
  install or an update opens Settings with `&tour=basics`, which the window reads (and the navigate event, when
  Settings is already open). It replaces the old "first run opens Setup". *Skip the tour* ends it; *Guides* has it.
  The tour is a guide like the others, so `walk.test.ts` walks it and `tours.test.ts` checks every step's target.
- **Drag and drop in Settings.** The window's own (system) drop handler took the files before the page saw them;
  it is turned off for Settings, which only takes files in Data parsing, and the page ignores a file dropped
  outside a drop area instead of opening it.
- **A long line stays in its box.** The page's grid had `auto` columns, which grow to the widest content: a long
  line widened the page and pushed the panel beside the file out of sight. Every column on the way is now
  `minmax(0, 1fr)`, the panel has its own column beside the file, file tabs are cut with an ellipsis, and the window
  has a minimum size (960 × 600) at which the file, the panel and the sidebar fit.
- **What recording costs.** Measured on Linux (a virtual 2560×1440 screen, 30 frames a second): converting the
  picture costs about 0.4 of a core, x264 ultrafast about 0.4 more, veryfast nine times that. On Windows the default
  was GDI, which copies the whole screen through the processor and slows the program being recorded, and software
  compression even with a graphics card that encodes. Now: Desktop Duplication (the graphics card's copy) for the main
  screen, GDI for what it cannot see; a hardware encoder when it encodes a test picture (a build of ffmpeg lists
  NVENC, Quick Sync and AMF whatever the card), else x264 ultrafast; the picture converted once, to the format the
  encoder takes (NV12 for the hardware ones); ffmpeg below normal priority (`nice` on Linux), so a busy PC drops a
  frame of the clip rather than slowing the program; on Wayland GStreamer makes the shared screen smaller before it is
  handed over. What ffmpeg can do is kept per ffmpeg file and learnt in the background after start when a shortcut
  records, so the first recording starts at once. What ffmpeg refuses as it starts is told from what it said and
  swapped for GDI, software or no sound, in that order; a hardware encoder that failed is not offered again until
  the next start.
- **The log time, the way values are made.** Selecting the time in a line works out the format (`logInfer.ts`):
  numbers read in the order people write them, day and month in the order they can only be in or as the computer
  writes them, a zone kept, letters that mean something written as themselves; a guess is kept only if it reads the
  selection back. Selected in the text search, it is offered; in the time search, it is used. The format box is
  still there, behind the button that shows how times are read. A line picked can start or end the times kept.
- **Logs follow the clip.** The Video block says where the clip is (`playhead.svelte.ts`), only once it has been
  played and in steps of a tenth of a second; the log viewer shows the lines up to that moment (the lines are in time
  order, so it stops at the first one after) and keeps the newest in sight unless the person scrolled up. A switch
  turns it off.

### 0.7.1, 20 Nov 2026: updates found again, any keys for a shortcut, ffmpeg from the app, issues updated

Asked for: *Check for updates* that works, recording that follows a window without slowing the PC, shortcuts made
of any keys (and keys that were not registered at all), ffmpeg installed and updated from System, templates with a
recording and a screenshot that record the window in focus, starting texts that use the values and show the
recording and the screenshot, Jira (and GitHub) issues created *or* updated rather than only commented, blocks that
must be filled before a share, a way to say what each block does to an issue that is there, and file tabs in Data
parsing that close and stay open while Settings is open.

- **Why updates were never found on Windows.** The check looked for `CargoFrame-{version}-windows-x64-setup.exe`,
  but the release workflow publishes `CargoFrame-Setup.exe` (one name, so the download link on the site never
  changes): a release was there, its installer was not, so the check said nothing. The check now takes the versioned
  name first and the fixed name after it, and the release workflow also uploads the versioned copy, so 0.7.0 and
  older find 0.7.1 too. Two smaller flaws went with it: a token saved while the repository was private and since
  expired made GitHub answer 401 to a public repository (the check and the download now try once more without it),
  and the daily check slept 24 hours in one go, which a PC asleep or restarted never reached (it now looks at the
  clock every hour and checks when a day has passed since the last time).
- **What following a window cost.** While a followed window moved, the outline round it was taken down and drawn
  again ten times a second, and the screens were asked for each time. Now the screens are read every five seconds,
  the outline is hidden while the window moves and comes back when it has been still for a quarter of a second, and
  the recording is of the screen the window is on, cut to the window, instead of the whole desktop.
- **Any keys, watched by CargoFrame when it must be.** The system shortcut library takes modifiers and one key it
  knows. A shortcut it can take still goes through it (nothing runs while waiting); anything else (up to three keys
  besides the modifiers, a key alone when it is F1–F24, Pause or a media key, the number pad, `<>`, `Intl` keys,
  media and browser keys) is watched by CargoFrame itself: a small loop reads the keys' state every 25 ms
  (`GetAsyncKeyState` on Windows, the X keymap on Linux) and fires on the moment the last key goes down, with the
  modifiers not named in it up. The loop exists only while such a shortcut does. Keys are named by their place on
  the keyboard (`KeyA`, `IntlBackslash`), so the same shortcut works on any layout. On Wayland a shortcut is what
  the desktop's portal takes (modifiers and one key) and anything else is refused with that reason. The key box in
  Settings reads the keys as they are held and released, and says when a key cannot be used.
- **ffmpeg from the app.** System has *Download ffmpeg* (or *Update to ffmpeg X*) under its ffmpeg line: the
  build ffmpeg.org links to (BtbN on GitHub, GPL, the newest release), checked against the checksums published
  beside it, unpacked into CargoFrame's own folder (`tools/ffmpeg`) and used before any other ffmpeg. No
  administrator, no PATH change; winget stays for the rest. The messages that said ffmpeg was missing now point there.
- **Templates.** Every template that records has the recording and the screenshot taken from it in tabs, with the
  logs; there are recording variants for every connection that takes a video (local, Jira, GitHub, Google Drive,
  Slack, Discord). A template's recording is of the window in focus (`subject: focused_window`), the program the
  capture's values come from; a Video block added in the builder starts the same way. The starting text of a report
  says where it was seen with the values (`{app.exe}`, `{project.name}`, `{capture.date}`, `{capture.time}`) and,
  where pictures show in the text (Jira, GitHub), a table with the recording beside the screenshot.
- **Create or update, not comment, with one button.** The comment-only templates are gone, and the regular ones do
  both: *Jira ticket* and *Jira ticket with recording* (*GitHub issue* and *GitHub issue with recording* the same
  way), their button named for where it sends (*Send to Jira*, *Send to GitHub*) rather than for one action. The
  issue list is optional (nothing picked: a new issue; project and type are only read then), and a *Comment* field
  goes with either. An update does to
  each field what its mapping says: replace it, add it below what is there (or only its first line), add to a list
  (labels, components, versions, assignees), count up (a number field), or leave it as it is. The templates keep
  the title, add the description below and add the labels. A *Vote* (Jira) or *👍* (GitHub) can go with an update;
  one refused (Jira refuses a vote on your own issue) is said, not a failure. The update is one `PUT`/`PATCH`,
  after one read of only the fields that are added to or counted, and is recorded in the share's progress like the
  rest, so a retry does not add the text twice. A layout of 0.7.0 or before says none of this (no update mode, no
  comment field) and keeps doing what it did: its description becomes a comment.
- **Blocks that must be filled.** A sharing button lists the blocks it waits for (*Before sharing* in its
  settings): a text written, a choice made, a tag, a file ticked, the picture or the recording there. The window
  greys the button and lists what is missing; the share checks it again, so an old window cannot get past it.
- **File tabs in Data parsing.** Each tab has a ×; files opened or dropped, and the capture's files closed, are
  kept in the page's memory until the Settings window closes, so leaving a value and coming back finds them as they
  were. Nothing is written to disk for it.
- **Tables: the last row and column.** The × of the last column was hidden and the header row had none, so the last
  of a table could not be removed the way the rest was. Every column and row now has its ×; the header row's makes
  the next row the header; the last one left removes the table from the text. *Add a column* moved to the grid's top
  right corner, where the header row's × used to have no room.

### 0.7.2, 21 Nov 2026: people found by name, a text box that takes Enter and a paste, three screens recorded safely

Asked for: Jira's assignee and team lists that find anyone, a formatted text box that works in the window
(Enter, a paste), recording three screens without a crash on a fast or a slow PC (sized from the main screen),
several Jira components picked in a Tags block from the service's list, delete and copy/paste in the layout
builder, tabs that can be locked, the Jira template assigning a new ticket to you, the computer's details as
values like the time, and deleting several items at once in *Files & backup*.

- **People and teams are searched, not listed.** The assignee list asked Jira once for at most 100 people, and
  only with a project key, so most names could never be picked (the person saw the newest ones, or none). A
  connector now says which of its lists the service searches (`ListSpec::search`); the window asks again as the
  person types (after a quarter-second pause, `<list>?<typed>`, never kept in the list cache), shows what came
  back as it is (found by e-mail too), and keeps the choice listed. Jira: `users` (anyone; *Me* first, sent as
  `@me` and turned into the person signed in when the ticket is made), `assignable_users` (in a project; without
  a key it searches everyone instead of failing), and `teams`, through the Team field's own search (the
  suggestions Jira gives a query that names the field), whose value is the team's id.
- **Why Enter and a paste broke the formatted box.** The capture window wraps each block in an element of class
  `cell`, and a table's cells had the same class. The box looked for the nearest `.cell` to know whether the
  cursor was in a table, found the block's own wrapper, and treated the whole box as a table cell: Enter tried to
  go to the cell below (and did nothing), a paste set the "cell's" text, which wiped the block. Table cells are
  now `tw-cell`, and only a cell of one of the box's own tables counts. Nothing else of the box needed to change;
  a paste now goes through the paste event (which always has the clipboard) as plain text, and Escape in a
  formatted box no longer closes the window.
- **Three screens, sized from the main one.** A recording of the whole desktop was only made smaller to the
  height setting, so three 1080p screens were recorded 5760 wide: more than every hardware encoder and Windows'
  own video player (which plays the clip in the window) take (4096 a side), and three times the work of one
  screen. The recorder now keeps the picture at about the main screen's pixels (between 720p and 4K; 1440p when
  the main screen is not known), never wider than 3840 or taller than 2160, its shape kept, never enlarged, with
  the cheaper bilinear scaler. Measured on a 2-core Linux machine recording a busy 5760 × 1080 picture for 10 s:
  before, 18 s of processor on one core (it fell behind) and a 353 MB clip; after, 6 s, kept up on one core, and
  15 MB. A window followed across the screens is still placed right in the smaller picture (its shape is compared
  within 2 % rather than 0.01).
- **Tags from the service's list.** The builder only offered lists that need no value, so Jira's components
  (which need a project key) could not be chosen; it now takes the key. In the window the box opens the list when
  clicked: several are picked one after the other, typing narrows it, the arrows and Enter pick, and the tag is
  the entry's name (a component's, not its id).
- **The builder.** Copy, Paste, Duplicate and Delete for the block chosen, as buttons over the grid and as Ctrl+C,
  Ctrl+V, Ctrl+D and Delete; a copy is kept while Settings is open, so it can be pasted in another layout; a Tabs
  block is copied with its blocks, and what the copied blocks name among themselves names the new ones. A tab is
  locked in the Tabs block's properties, by the lock beside its name there (first put on the grid, moved there
  at the person's request so the grid stays for arranging): it is greyed on the grid and still opens, its blocks
  are not moved, resized or removed, and nothing is dropped in it;
  the window is not changed by it.
- **Jira ticket assigned to you.** The Jira templates have an *Assignee* list (the searched people) that starts on
  *Me* each time; an update keeps the ticket's assignee.
- **The computer's details as values.** `{system.os}`, `{system.cpu}`, `{system.ram}`, `{system.gpu}`,
  `{system.gpu_driver}`, `{system.screens}` and `{system.computer}`, like `{capture.date}`. Read once, in the
  background after the program starts (Windows: the registry and the system; Linux: `/etc/os-release`, `/proc`,
  `/sys`), the screens at each capture. *Data parsing* lists them with what they are on this computer. Nothing is
  sent unless a layout puts one in a text.
- **Deleting several at once.** *Files & backup* has *Delete N items…* beside *Export*: it names what goes and the
  shortcuts that would be left with no layout, says it cannot be undone (export first), and deletes only after
  *Delete for good*.
- **Found on the way.** The language check read only the plural of `tn(one, t('other'), n)`, so ten singular
  texts ("Export 1 item…") were never translated; it now reads both. Copying a block used `structuredClone`, which
  cannot copy the builder's live state: a JSON copy is used (blocks are plain data).

### 0.7.2, 25 Nov 2026: the issues filed on GitHub (#55 to #61), and debug mode

Asked for, as issues on the repository: an update that comes back after a restart (#56), the Tags list cut by
the blocks under it (#55), the Columns control on its own line (#57), the first tab's corner cut (#58), the Fill
fields form not lined up (#59), a value made of two texts found one after the other, with grips to widen or
narrow a selection (#60), the name of a new value running over its box (#61); and CargoFrame able to report a
problem in itself, behind a debug mode in *System*.

- **Why 0.6.0 came back at sign-in (#56).** The autostart plugin writes the `Run` entry with Windows' "dynamic"
  mode: in the machine's list (`HKEY_LOCAL_MACHINE`) whenever the program runs as an administrator, else the
  person's. A copy built by hand (`target\release\cargoframe.exe`, 0.6.0) run that way put itself in the
  machine's list; the installer only writes the person's, so after every update Windows started both at sign-in,
  the old one first, and the new one handed over to it (one copy runs at a time). Now CargoFrame writes the
  person's entry only (`app/src/autostart.rs`, `auto-launch` with the current user's mode, the plugin removed);
  an installed copy (one beside its uninstaller) that starts points the person's entry at itself and removes a
  machine entry that starts another program; one it is not allowed to remove is named in *Preferences*, with
  *Stop the older copy* (Windows asks an administrator once). The installer also removes such an entry when it
  is allowed, and counts it as the person's choice to start at sign-in. A copy that was not installed never takes
  the entry over.
- **A list that floats (#55).** The Tags list was in the block, so it pushed the block's content down, where the
  next block cut it. It is now fixed to the screen under the box like the dropdown's (`lib/floating.ts`, used by
  both), over the blocks below, and the *Last used* line stays.
- **Layout fixes (#57, #58, #59, #61).** *Columns* is at the end of the Copy/Paste/Duplicate/Delete row. The page
  of a Tabs block has a square corner where its first tab sits, so the two join. The Fill fields form: a field
  keeps to the top of its row (a select was stretched to the height of the hint beside it), the two boxes are the
  same height, and every row of a step is on the same columns (a word, the choice, what it applies to, its ×).
  The side panel of *New value* has one column no wider than itself, and the name's box has no width of its own,
  so nothing runs past its edge in a narrow window.
- **A value of several parts (#60).** `Find::Pick` takes `then`: more parts, each found after the part before it
  (later on its line when it has a text to come after, else on a line below), joined by what the person chooses
  (" - ", ", ", a space, a new line or any text); a part not found is left out. In *New value*, *＋ Add a next
  part* takes a text selected after the value (refused, with a reason, when it does not come after it). Rust and
  the window run the same steps (`find.rs`, `pick.ts`), tested on ffmpeg's lines from the issue.
- **Grips (#60).** The selection has a grip at each end, as on a phone: dragged, or moved with the arrow keys, a
  character at a time, without taking words whole. While the text before the value is changed (*✎ Change*), it
  has the grips instead, and *Done* keeps it. A selection that holds what follows it ("Spawned 30 crew") now
  stops at a text that comes only after it (" on"), so the value found again is the one selected. The label
  before a value that has no letter (`#0:1:`) takes the word before it: `Stream #0:1:`.
- **Debug mode.** Off by default, on *System*. While it is on, each window says what it shows when something
  changes (a click, the focus, the window coming forward), read from the page itself (its title, the tabs open,
  the section and the control in focus, the guide and its step, the layout and the block): no page keeps it up
  to date, and nothing is sent while it is off. A capture of a CargoFrame window (the program in focus is this
  one) gets `{cargoframe.where}` ("CargoFrame settings - Layouts - Fill fields - Fill a field", as the issues are
  titled), `.window`, `.page`, `.tab`, `.section`, `.focus`, `.guide`, `.layout`, `.block`, `.rules` and
  `.version` (a dash for what was not on screen, so a text that names them reads whole), and its first Files block
  the layout on screen as saved, the data rules, the settings (no secret is in them) and the last 256 KB of the
  log, ticked. The template *CargoFrame bug report* (a GitHub issue; offered in debug mode only) starts its title
  with `{cargoframe.where} - `, its labels with `bug`, the program and the page.
- **Found on the way.** Two advisories published on 23 Nov made the daily security check fail: `url` 2.5.8
  (a stack overflow on nested `blob:` addresses, RUSTSEC-2026-0592) and `cookie` 0.18.2 (nonces that can repeat
  after a fork, RUSTSEC-2026-0594), both through dependencies; updated to 2.5.9 and 0.18.3.
- **Debug mode, after a first try on Windows.** The values stayed empty in every text, for two reasons. The short
  form `{name}` with a dot only read the capture's own groups (`app.`, `project.`, `capture.`, `rule.`), so
  `{cargoframe.where}`, and `{system.os}` too since earlier in 0.7.2, stayed as written; the groups now include
  `system.` and `cargoframe.`, in Rust and in the window. And whether the program in focus is CargoFrame was told
  from its path, which Windows may give in another form; the process is now compared first. A window open when the
  mode is turned on now starts reporting at once. The setup is one button (*Set up the bug report*: the layout for
  the GitHub connection and a shortcut on keys no other shortcut uses), and the template's description says more
  (what happened, what was expected, a table with the system, processor, memory, graphics card and driver, screens,
  the data rules) and its labels include the version. A test runs the whole way: debug mode on, a capture of this
  process, the title, the description, the labels and the files.
- **The language check missed texts split by rustfmt.** A call too long for one line becomes `t(\n "…",\n)`, with
  a comma the pattern did not expect, so 46 messages (mostly what a connector says when a setting is missing) were
  never translated; the pattern takes the comma, and they are now in the four languages.

## 0.7.3 (25 Nov 2026): what the code review asked for

The review of 0.7.2 (25 Nov 2026) scored the code 75 / 100: reliable 80 (about 1,770 tests, clippy strict, 25
`unwrap`/`expect` in shipping code and all of them invariants, a panic hook, locks that survive a panic), optimized 78
(budgets gated in CI, tray at 19.7 MB of its own memory, recordings capped; cold opens a little over budget on a
virtual display, nothing measured on a reference PC), easy to maintain 70 (20 crates, one folder per service; files
of 1,200 to 1,800 lines, and lists written in Rust and again in TypeScript by hand), user friendly 74 (guides, tour,
search, four languages, one-button setups; five of the seven issues of 25 Nov were layout bugs the owner found),
documented 72 (every part documented and updated each release; the docs grow by piling up). Its plan is in the
development plan, §10.

- **Check this PC.** The Windows code is compiled and unit-tested on a cloud runner with no screens, sound card or
  graphics card, so the owner's PC has been the test lab. Debug mode gets a button that runs the real steps there
  and writes a report the bug report attaches; each step reuses what the app does (the capture, the Recording page's
  test recording, the System page's apps, the credential store, the shortcuts' status), so it tests that code, not a
  copy of it.
- **The overflow check.** Behaviour tests cannot see a box past its card. A real browser (the system's Chrome, through
  `playwright-core`, so nothing is downloaded) opens every page and the CargoFrame window with the demo data, small
  and large, light and dark, and looks for an element outside the nearest box it sits in (a border or a background),
  unless something between them scrolls or floats on purpose; a block of the window that scrolls; a page that
  scrolls sideways. With the 0.7.2 New value panel put back it reports "Select again sticks out by 50 px". Its first
  run found the formatting toolbar of a Text block wrapping onto a second row at the window's smallest size, taking
  the text's room: the toolbar is now one row that scrolls sideways, kept clear of the sharing dots.
- **Copies on both sides.** The value groups were written in Rust and in TypeScript; only one side learned `system.`
  and `cargoframe.`, and debug mode showed nothing. A test now reads each Rust list and limit the window copies
  and compares; the value-finding cases are one JSON file that `find.rs` and `pick.ts` both run. Generating the
  window's types from Rust (`specta`) would remove the copies of the types themselves; it is a new dependency and a
  large change, left to the owner.
- **The log.** The capture (program, layout, size), the recording (capture kind, encoder, frame rate, pixels allowed,
  screens, sound; then its length, size and file size), the share (how long, and the failure's message) and a panic
  (thread and backtrace) are logged; the bug report already attaches the end of the log.
- **The docs.** `CHANGELOG.md` holds what each version changed (it was a 5,000-character first paragraph of the
  status page); the status page starts with what is true today (CargoFrame runs on the owner's Windows PC, Jira and
  GitHub are used for real).
- **`ipc.ts` split.** The in-memory backend (about 820 of its 1,255 lines: the demo's data, the tests' stand-in)
  is `memoryApi.ts`, and `getApi` imports it only outside the app. The windows' shared script loses 12 KB gzipped,
  and the file the commands are added to is the `Api` type and the real calls only. `commands.rs`, `video.rs` and
  `share.rs` are next, when a change touches them.
- **What the owner's log showed (25 Nov).** Three things, all CargoFrame's, none the owner's doing:
  - `ERROR tauri::manager: asset not found: favicon.ico` on every window opened on Windows. The pages named no
    icon, so WebView2 (Chromium) asked for `/favicon.ico`, which the app does not have, and Tauri logs every missing
    file as an error. WebKitGTK asks for none, so Linux never showed it. The pages now name an empty `data:` icon
    (the windows' CSP allows `img-src data:`; a window shows the program's icon, not the page's). A test checks
    both pages; the overflow check now also fails on any file a page asks for that the build lacks, and the Linux
    end-to-end run on any `ERROR` line. Chrome's own icon request cannot be seen from a page, hence the test.
  - Settings opened at every sign-in, and the copy used all day was 0.6.0. Two sign-in entries started CargoFrame
    (the hand-built 0.6.0 in the machine's list, see 0.7.2, and the installed copy in the person's); the second
    handed over to the first, and a second launch always meant "open Settings". A second launch with `--autostart`
    now opens nothing and logs a warning with the other program's path (`cli::again`), and every start logs its own
    path. A newer copy that starts second still cannot stop an older one already running: Preferences and *Check
    this PC* name the other entry, and *Stop the older copy* removes it.
  - `timing: usable ms=99133 metric=settings_paint`. Bringing an open Settings window to the front started its
    timing, and nothing ended it, since the page paints only when it loads; the next reload counted the time
    since. The timing now starts only when the page is built.
- **Types from Rust: `ts-rs`, not `specta`.** The owner said yes to generating the window's types if it is the
  safest and easiest to keep. `specta` 2 and `tauri-specta` 2 are still release candidates two years on, pinned to
  exact versions, with breaking changes between candidates, and `tauri-specta` would also take over how commands are
  registered. `ts-rs` 12 is stable, derives a type's TypeScript from its serde attributes, and runs only in tests
  (`#[cfg_attr(test, derive(ts_rs::TS), ts(export))]`, a dev-dependency): `cargo test` writes `ui/src/lib/generated`,
  `types.ts` re-exports from there under the names the window used, and CI fails when the files differ from the
  commit (`scripts/ci/check-generated.sh`). The same test run writes the default settings (`defaults.json`), so the
  four copies of them the window kept are gone. The settings files came first; each crate's types move over when a
  change touches them. `ts-rs` needs Rust 1.88; the workspace said 1.80, but Tauri 2.12 already needs 1.90, so it
  now says 1.90.
- **Jira's required fields, before sending.** Jira refused a ticket with "Component/s is required" only after the
  button was pressed. The window now asks Jira's create metadata
  (`/rest/api/2/issue/createmeta/{project}/issuetypes/{type}`, Cloud's `fields` and Data Center's `values`) through
  the sharing button, with no new command: the button is a block, and its list is `required:PROJ/10001` (only a key
  and a number reach the address). The app drops the fields a field fill sets, the window the ones its blocks send
  with something in them, and the summary, which the connector always fills. The rest grey the button, like the
  blocks a button requires. The owner's Jira layout had an Assignee dropdown no button sent; the builder now says so
  (`Code::NotSent`, a warning, not shown in the CargoFrame window).
- **Check this PC was not found.** It sat inside the bug report's setup box, which is hidden when that setup cannot
  be read, and had no heading. It is now its own box whenever debug mode is on, titled, and found by the search.
- **The reporter is never a missing field.** The owner's Jira Cloud (read through the Atlassian connector) marks
  Reporter required on every issue type and the answer read gave no default for it; Jira sets it to the person
  signed in when it is left out. Counted, it would have greyed every Jira button: it is left out with the project and
  the issue type.

## Open source (26 Nov 2026)

The owner wants CargoFrame free for anyone to use, copy and change, at no cost, asking only to be named as the
source. The repository was already public, without a license: people could read the code, but the law gave them no
right to reuse it.

- **MIT OR Apache-2.0, at the user's option.** Both are permissive and both keep the copyright notice with every
  copy, which is the credit asked for. It is what Rust itself and nearly every crate CargoFrame uses are under (610
  crates, none GPL), so the code can move both ways. MIT is short and works with GPLv2 projects; Apache-2.0 adds a
  patent grant and says in so many words (section 6) that the name and marks are not licensed. The copyright line
  carries the project's address, so keeping it points back to the source; `NOTICE` asks for a line such as "Based
  on CargoFrame" and Apache-2.0 makes keeping it a condition. The holder is written as the owner's GitHub name
  (SotharL) and "the CargoFrame contributors", so nothing personal is published; the owner can put a legal name
  there instead. Copyleft (GPL, MPL) was set aside: it would ask users to share their changes, more than the owner
  asked.
- **The name is not the license's.** A name is protected by trademark, not copyright. `TRADEMARKS.md` lets anyone
  say "based on CargoFrame" and use the name for CargoFrame itself, and asks a changed copy shared with others to
  take its own name and icon. "Cargo" is a trademark of the Rust Foundation, whose policy needs written permission
  to use it within another trademark and forbids looking affiliated; CargoFrame is a Rust program, so `NOTICE`,
  `TRADEMARKS.md` and the README say it is not affiliated and that "Cargo" here is the English word. Registering
  CargoFrame as a trademark (INPI or EUIPO) is the owner's decision; the Rust Foundation is asked first.
- **Third-party licenses go with the program.** MIT and BSD ask that their text travel with every copy, and MPL-2.0
  (`cssparser`, `selectors`, `dtoa-short`, `option-ext`, unchanged) that people be told where its source is.
  `cargo-about` writes `THIRD-PARTY-LICENSES.md` from the crates' own sources (`about.toml` lists the licenses
  accepted, so a new one stops the script), with the Svelte runtime and `@tauri-apps/api` added; Tauri's
  `bundle.resources` put it, the two licenses and `NOTICE` into both installers. ffmpeg (GPL) is not shipped: the
  person downloads it from its own release.
- **What was public before.** The history (186 commits, both branches) holds no token, key or personal e-mail;
  the attachments branch holds screenshots of CargoFrame's own windows. The Updates section said the repository
  was private; it now says a token is for a private copy only.

## The docs, reworked (26 Nov 2026)

- **The development plan is a plan, not a history.** It now tells a team or an AI how to build a tool like this from
  nothing, in order of priority: principles, requirements with priorities, the decisions to make first, the
  architecture, ten milestones (each with why now, what to build and when it is done), modules, contracts, quality,
  metrics, risks, team and effort. How the versions actually went stays in the changelog and here.
- **Changing the tool has its own guide.** `docs/customizing.md` gives recipes with the files to touch (remove or add
  a service, plug CargoFrame into another tool, add authentication, hide values, rules, pages and blocks, restyle,
  add a language, rename a fork); `AGENTS.md` holds the rules an AI agent must keep.
- **One page per question.** The spikes page (every spike still "not run" while most were answered by real use) went:
  its questions open the plan's first milestone, its recording measures moved to `docs/performance.md`. The status
  page is by area (automatic, real machines, not yet verified, checks by hand), no longer by release. The design
  describes the tool as it is, without "(0.7.2)" marks.
- **Clean-up found little dead code:** `knip` on the windows (no unused file or package; three unused functions
  removed, 19 exports kept inside their files), a usage scan on Rust (no unused public function; `tracing` unused in
  `ocr`), every file and picture checked for a reference (an old colour chart removed; the brand kit kept and listed).

## Recording defaults for a new install (26 Nov 2026)

The owner asked for 30 frames a second, the last 15 seconds and *Largest height* 0 on a new install, and for the
values a person set never to change on an update. `Video::default()` says so; `video.json` is read with
`#[serde(default)]`, so only fields missing from the file take the defaults, and a saved file keeps every value it
holds (a test reads one saved with 10 s and 1080 and keeps them). Height 0 records at the screen's own size, still
within the 4K cap of `fit_filter`. A copy that already saved `video.json` keeps 10 s and 1080: the file cannot tell a
value chosen from one left as it was.


## Recordings to every service that can take one (28 Nov 2026)

- **X** uses the v2 chunked upload (`/2/media/upload/initialize`, `/{id}/append` in 4 MB pieces, `/{id}/finalize`, then
  the status at the times X says) with `media_category=tweet_video`, the way X documents it for every video; the
  older `command=INIT` form is gone from v2. The media id is kept in the share's progress, so a retry waits for the
  same video instead of uploading it again.
- **Bluesky** uses its video service, as Bluesky recommends: a token from the account's own server
  (`getServiceAuth`, audience `did:web:<its host>` read from the DID document), the upload to `video.bsky.app`, then
  the job until it holds the blob. Uploading the video as a plain blob also works but leaves the video missing for a
  while after the post.
- **Instagram** takes a reel from a public address, like a picture: the same picture server, `media_type=REELS`,
  five times as many looks while it processes. Meta's resumable upload would need no picture server; it is in the
  connector notes for later.
- **A post holds a video or pictures**: on all three, a recording goes as the video and the screenshot is left out,
  with a note in the window. Sending both would need two posts.
- **Teams** puts files where Teams itself puts them: a channel's Files folder (its SharePoint library, open to every
  member; the message carries them as `reference` attachments, the id being the GUID of the file's eTag) and, for a
  chat, the person's OneDrive with an organisation view link in the message (Graph cannot share a file with a chat's
  members). This needs `Files.ReadWrite.All` (delegated, no administrator consent by default); a sign-in made before
  keeps posting messages and says to sign in again for files, instead of failing.

## Company sign-in (28 Nov 2026)

- **Jira Data Center: OAuth 2.0 through an incoming application link.** It is how Atlassian lets an external program
  act for a person on Data Center: the company's administrator makes the link (External application, Incoming, the
  `WRITE` scope, the redirect `http://127.0.0.1:<port>/callback`), people sign in in the browser with the company's
  own sign-in, and Jira supports PKCE. The link's client secret, when given, is kept in the credential store.
- **Custom API: OAuth 2.0 with the company's identity provider**, in the browser (authorization code with PKCE, a
  client secret optional) or as a service account (client credentials, the token kept until it expires). One
  shape covers Entra, Okta, Keycloak and the like, so no provider is named in the code.
- **Jira Cloud is not given per-company OAuth.** Atlassian's OAuth 2.0 (3LO) page (checked 28 Nov 2026) says that
  apps that "collect API tokens or instruct customers to create individual 3LO apps" do not meet its security
  requirements, and asks for one distributable app instead. Its 3LO also needs a client secret and documents no
  PKCE, which a desktop program cannot keep. The compliant way is a single CargoFrame app registered by the project,
  with a small service that holds its secret and exchanges the codes: that is a decision for the project's owner
  (an Atlassian developer account, the service to run, the Marketplace listing), so Jira Cloud keeps API tokens
  until then. The same notice concerns API tokens: it is in the backlog.

## Settings set by the organisation (28 Nov 2026)

- **A read-only folder, not the registry or Group Policy templates.** The same JSON files as a person's settings, in
  `%ProgramData%\CargoFrame\managed` or `/etc/cargoframe/managed`, work on both systems and with every deployment
  tool (Intune, Group Policy file copy, a package, a login script). An ADMX template can come later on top of it.
- **The organisation's item wins, by id.** Merging field by field would make it hard to say what a person sees; a
  whole item either is the organisation's (read-only, with a chip) or the person's. A layout can be saved as a copy,
  so nobody is stuck.
- **Tokens are never in the folder.** A managed connection holds the address and the choices; each person signs in
  or enters their own token, kept in their own password store. A shared token in a world-readable folder would be
  everyone's.
- **A small policy.** Only what an organisation has asked for: the services allowed (on top of the build's own
  choice), the update check, debug mode (it attaches settings and logs), and whether people may add connections. A
  policy that cannot be read decides nothing: a typo must not stop the program on thousands of computers.
- **`CARGOFRAME_HOME` reads no system folder.** Tests and portable copies stay inside their own folder; with it, only
  `CARGOFRAME_MANAGED` names a managed folder.

## Code signing through SignPath Foundation (2 Dec 2026)

- **Why not a bought certificate or Azure.** Since 2023 a publicly trusted signing key must live on a hardware or
  cloud key store, and since March 2026 a certificate lasts at most 460 days: a bought certificate means a yearly
  renewal and a paid cloud store to sign on GitHub's runners. Azure Artifact Signing (about $10 a month, the
  owner's name as publisher) takes individuals only from the USA and Canada.
- **SignPath Foundation** signs open-source releases for free, from the project's own CI, with a manual approval
  per release. The publisher shown is SignPath Foundation, not CargoFrame: accepted, since the point is that Windows
  stops calling the installer unknown and that a release provably comes from this repository.
- **What it asks of the project**, kept from now on: a code signing policy named on the home page and the release
  pages, a privacy policy, every system change said before it happens, no proprietary component, two-factor
  sign-in for everyone with a role. A future feature that sends something on its own must be added to the privacy
  policy before it ships.

## Connectors as data, downloaded from a signed catalog (6 Dec 2026)

Adding services as Rust connectors meant a new release for every service and every fix, and a larger program for
everyone. New services are now **connector packs**: a `connector.toml` in `connectors/<id>/` describing the sign-in,
the lists, the fields and the requests of a share, run by one engine compiled into the program.

- **Data, not code.** The other ways to load connectors at run time (WebAssembly modules, scripts, native
  libraries) would run code that was not built and signed with the program, which the free code signing forbids in
  spirit ([code-signing-policy.md](code-signing-policy.md)) and which a company would have to review as code. A pack
  can only describe HTTP requests; the engine keeps the rules: `core/net` only, declared hosts only, no redirects,
  the sign-in added by the engine from the credential store, a secret in no message, each step recorded so a retry
  goes on.
- **Signed catalog.** The workflow signs `catalog.json` (Ed25519, key as a repository secret; public half in the
  source). The catalog lists each pack's SHA-256, so a pack is trusted for being listed in a catalog signed by a
  known key, wherever it was downloaded from; a company can mirror the catalog, or sign its own with its own key.
  Installed packs are checked again at every start, against the catalog they came with.
- **Asked for when it is looked at.** The list is fetched when the person opens *New connection*, and a pack only
  when they press *Download* (privacy.md). At first a button asked for the list, beside a grid of the built-in
  services; the owner wanted one list like a store (#99), built in and to download side by side, sorted and starred,
  so opening the tab is the request (it says nothing about the person, and an organisation can turn it off). The catalog is a pre-release's assets, never "latest", so the program's update check is
  untouched; publishing it is a manual workflow run from `main`.
- **External maintenance.** A pack is reviewable in one file, tested in `tests/*.toml` against a mock server by
  `cargo test` in CI, translated in `i18n.toml` (with a shared `_common/i18n.toml` and CargoFrame's own catalog for
  common words), and can be tried in debug mode from its folder.
- **Nothing installed at first; the program's own services become packs over 0.8.x.** The owner asked for the store
  to start empty (#99): no service comes installed in an official build. The program's own services (Jira, GitHub,
  Slack, Teams, Notion…) cannot be downloaded, being code, so for now they are listed with **Install**, which only
  records them as installed (`installed_services` in `general.json`; one with an account counts as installed), and
  **Uninstall** once they have no account. They are to be rewritten as packs one by one, the format growing where
  their flows need it (Jira's create screen and people search, GitHub's attachment branch, X's chunked upload, the
  Teams and Google file uploads), each dropping its Rust code when its pack passes the same tests. Claude stays in
  the program: it drives the desktop app, not a web API. The custom API stays too: it is the person's own.
- **Packs put into a build** (`CF_PACKS`): a company's build can come with its connectors installed, read and checked
  like downloaded ones at start, trusted as part of the signed program. None in the official builds.
- Choices made with the person: all 14 in 0.8.3; tested against mock servers; Confluence its own connection that can
  borrow a Jira API token (only to that Jira's site); browser sign-in from the start for Azure DevOps and Mastodon.
  Environment details go at the end of the description under a heading (or folded where the service has a way:
  GitLab `<details>`, Confluence *Expand*), and in Azure DevOps' own *System Info* for a Bug.

## Data rules keep only selection and combination (6 Dec 2026)

- Before 0.5.0 a value could be read by a name, between two texts, as the line holding a word, by a key in a JSON,
  YAML, TOML, INI, XML or CSV file, by a regular expression or from a detail of the file. Since 0.5.0 a value is
  **selected** in the file (`Find::Pick`) and the old ways were only kept running for files saved by those versions.
- For 0.9.0 they are dropped (the person chose it). What has an exact equivalent is converted when the file is read
  (between two texts → a selection with a stop; the line holding a text → a selection from the start of the line).
  The rest is kept as `Find::Retired` with what it was, shown as *select it again*, and gives nothing: no value is
  ever read differently from what the person sees.
- Why: six parsers of files from the project folder, a regular-expression engine and five libraries were kept for a
  way of working nobody could create any more; every one is code to audit, fuzz and keep updated.

## One list of keys (6 Dec 2026)

- The keys a shortcut can use were listed four times: the Linux and Windows codes, the names the parser accepts, the
  keys that may stand alone and the ones the system holds, and, again, in the window. They are one table now
  (`cargoframe_keys::CODES`: name, keycap, codes, X keysym, alone, system), read by the parser and written as
  `generated/keys.json` for the window, with a short list of aliases ("Ctrl", "Win", "Esc"…).
- Why: a key added once is accepted, shown and watched everywhere; the browser keys had lost their real names on
  Wayland because one copy was behind.

## jiff instead of chrono (6 Dec 2026)

- The program carried two date libraries (`chrono` in the app, `jiff` in the data rules). The times of files and
  captures are read with `jiff` alone, which also knows the system's time zone without another crate; `chrono` is no
  longer compiled.

## One button, several places (10 Dec 2026)

- A sharing button keeps its other places in `also` (each: a connection, its fields, its vote). The layout is
  unfolded once, by `Layout::with_destinations()`, into buttons of their own with ids `<button>#1`, `#2`… in the
  button's box, for the window's view, the checks and the reach: everything that already worked per button (what
  each sends, its boxes, what it needs, the share itself, which is safe to repeat) works per place without a second
  code path. The window sends the places one after the other and keeps what each answered; a new press sends only
  the places that did not go, so a ticket is never made twice.
- The builder edits a place through a proxy of the button (`lib/destinations.ts`): where it goes, its fields and its
  vote are the place's, everything else the button's. The same panels serve both.
- Why: the alternative, several buttons stacked, cost a button's room each and a press each, and their results
  were not seen together.

## The result on the header's line (10 Dec 2026)

- The bar at the bottom of the window (`ResultPanel`) is replaced by `ShareStatus`, on the header's line: a short
  text, a spinner while working, an error icon and a success icon that open the details across the header and close
  on a click outside or Escape. Why: the bar pushed the blocks up when it appeared, and with several places it would
  have grown a line each.

## Paths of any length (10 Dec 2026)

- A dropdown's `deeper` is a list of steps now (a file from before 0.9.3 wrote one step on its own; it is read as a
  list of one). A step's list is asked with the choices before it between `/` (`threads:123`, `parents:OOP/10001`),
  each part checked to letters, digits, `_`, `-` and `.`. The connector says, for each list, what is inside it
  (`InsideSpec`: the list, the field, its name, the entry for nothing, whether a key may be typed), so the window
  names the steps in the language in use and nothing of it is stored in the layout.
- Jira's templates hold the project, the issue type and the parent in one dropdown. Why: the person found three
  dropdowns for one path impractical (#136), and Discord's channel then thread already worked that way.

## What a list says of itself (10 Dec 2026)

- Whether a list may be left empty, what its entry for nothing is called, whether something typed is kept, and
  which narrower lists a layout may ask for are the list's own (`ListSpec::none`, `free`, `scopes`), not the step's
  that goes on to it: a step of a path and a dropdown of its own on Jira's parents behave the same (#140, #141). The
  backend says it in the window's view, once (`DropdownState::none`, `free`); the window draws the entry. Every
  connector describes its lists with `ListSpec::new` and its builders, in place of sixteen literals.
- *New parent issue* is an entry of the list (`@new`), not a setting: the person picks it as any parent. Jira makes it
  through the same creation as the ticket (`create`: the fields its screen refuses left out), and the window never
  keeps it as a recent choice (`FRESH`), so the next capture cannot make another one unasked.
- Why not keep a separate Issue type beside the path: two places for one field disagree silently (the button's
  mapping won). The later check names the one that is not a path, whatever the order.

## Jira pictures named afresh on an update (10 Dec 2026)

- Jira shows `!name!` from the first attachment of that name, so a new screenshot named like an old one showed the
  old one (#135). Before an update, the ticket's attachments are read and a taken name becomes `stem-2.ext`, `-3`…;
  the names are kept in the share's progress so a share tried again uses the same ones.


## The window's grid, quieter (11 Dec 2026)

- Each tab of a Tabs block sizes its rows from its own blocks (#144): sharing the rows of every tab made a tall path in
  one tab open a gap in another. The block takes the tallest tab, so switching tabs never moves the blocks around it.
- A path's steps sit side by side by default, in a grid of columns at least 150 pixels wide (#145): three steps on one
  row is what a person reads as one choice, and a narrow block still wraps. Stacking stays a layout setting
  (`stacked`, off by default, so a file from before opens side by side). Rows are `auto`, so a wrapped path grows its
  row instead of spilling.
- A new item is named inside its choice (`@new:<name>`, #146), not in a block of its own: the name belongs to that
  choice only, goes away with it, and is never remembered. Jira reads `@new` alone as before.
- List names say what the list is, nothing more (#147). How a list is searched was in brackets in every name; the
  builder now says it once, under *List*, from `ListSpec::search`. A list only there to feed another
  (`ListSpec::helper`, Jira's fields) is not offered for a block.
- One status mark (`StatusMark.svelte`) for the chips and the header (#148): drawn, not a font's glyph, so it looks
  the same on every system and can pop in, reduced motion respected.
- What holds a button back goes on the header's line (#150), the one place for the window's state since #137; under
  the button it grew the column until it scrolled. The tooltip keeps it on the button.
- A block's title is a plain label (#151): a `<label>` around it made the whole title open the list. The box keeps its
  name through `aria-labelledby`.
- A parent Jira refuses is left out, the ticket made (#153): Jira's create screen shows a Parent field that its plan
  then refuses (Free, one level above another), and Jira marks the field as one the issue can be made without. Failing
  the whole share for it lost the ticket; leaving it out the same way as a field off the screen keeps it, and the
  window says why in Jira's words.

## Blocks for some projects, values Jira refuses, the status marks (14 Dec 2026)

- A block can be shown only for some choices of a dropdown (`shown_when`) rather than a block holding a value per
  project: the person asked for one Components box per project, and the same rule serves any block that differs by
  project (a description template, labels). Hidden blocks are taken out of a copy of the layout, on both sides, so
  every check and the share read one layout without them. Blocks never overlap for it, so the builder draws each
  where it is; a row only hidden blocks hold collapses instead.
- Any value Jira refuses for a field the issue can do without is left out with Jira's reason, the rule #153 made for
  the parent: a component that is not in the project is no reason to lose the ticket. Project, issue type, summary
  and description still fail the share.
- A CSS animation that keeps its last frame (`animation-fill-mode: both`) keeps its element on a layer of its own in
  Chromium, and the elements it overlaps with it; in WebView2 that left copies of the Layouts page while scrolling.
  Marks pop without holding a frame.


## 0.9.4: what an export carries, Teams links, values and templates, Hide, test reports, accessibility (15 Dec 2026)

- An exported connection drops what says who you are as well as what signs in: a fixed list of keys (e-mail,
  handle, user, account…), any pack setting marked `personal` in its manifest, a header whose name says it signs in,
  and credentials written into an address (`net::without_credentials`, no `url` crate for it). The import fills
  stand-ins only to check the rest (`check_imported`) and says to add your own; it never writes the stand-ins.
- A Teams chat's link comes from what the window marks as current, read through UI Automation (the selected item,
  the headings), matched against your chats through your Teams connection. The title alone named nothing in new
  Teams. Nothing is read when the layout does not use `{app.link}`/`{app.url}`; Linux reads the title only.
- New values are read where CargoFrame already looks (the program's file, the window, the clock, the system locale):
  no new permission, nothing sent. `Moment` carries its offset, and UTC is computed (Hinnant's civil date) rather
  than pulling a time-zone database into the window crate.
- Templates share their texts (`report()`, `environment()`, `seen()`), so every tracker and message says the same
  thing the same way, and a test pins what each tracker template sends.
- *Hide* pixelates from the picture, not from what is drawn, with blocks at least five strokes and a third of the
  part: a blur can be undone, a pixelation with blocks smaller than a letter can be guessed at. It is a mark like the
  others (undo, clear), drawn first so a mark over it stays; the outline is on screen only. A solid box was the other
  choice; pixelation keeps the layout of the picture readable.
- `--picture` takes a PNG only and reads its size from the header: no image decoder in the app for it, and the
  window's editor already takes PNG. A recording keeps its own picture, so a clip and a poster never disagree.
- The folded sidebar is a saved choice, not a width: the Settings window is never narrower than 960 px. Its names
  stay in the page (`sr-only`), so a screen reader reads the same list folded or not.
- axe runs in the overflow check rather than in vitest: jsdom computes no colour or layout, and the overflow check
  already opens every view in a real Chrome, light and dark. Text colours that failed got their own tokens
  (`--accent-text`, `--err-text`, `--warn-text`) instead of darker signal colours, which the brief fixes.

## Layouts saved as they change, Ctrl+Z, marks picked again, tools a layout leaves out (15 Dec 2026)

- A layout is saved after each pause in the changes (0.6 s) and on any way out (another layout, a template, another
  page, the window losing focus or hiding), not on a button: a block's settings were already live in the builder,
  only the file waited, and a forgotten Save lost work. Saves run one after the other; a layout with no name is the
  one thing the file refuses, so the builder says it and waits. A template is never written until it is changed,
  then it becomes the person's own where they are (same block picked, same Ctrl+Z); the organisation's layout stays
  copy-only.
- The history is JSON snapshots of the whole layout (50, per layout, for the Settings session), one per pause, not
  per key: a layout is small, a snapshot can't drift from what is saved, and undo is a save like any other. In a box
  being typed in, Ctrl+Z stays the box's own.
- Picking a block must not write: a `<select bind:value>` whose field holds no option writes its first option back
  the moment it is shown. The builder's selects are now `value` + `onchange`, and a test picks every block of every
  template, in every tab, and checks that nothing was saved.
- The editor's undo went from "the last mark drawn" to snapshots of the marks (100), so a move, a stretch, a removal
  and *Clear all* can be undone. A text taken out to be changed and put back is one step. Selecting lives in one
  module (`select.ts`, `selecting.svelte.ts`) for the screenshot and the recording; a stretch keeps strokes as they
  are and scales a text with its height; Ctrl keeps the shape, as the request asked, rather than Shift (which already
  squares a shape while drawing).
- The tools a layout leaves out are a list of the ones turned off (`tools_off`), not of those on: a file from before
  offers everything, and a tool added later is offered by default. `Screenshot` became `Screenshot(ScreenshotBlock)`;
  a file's `{"type":"screenshot"}` still reads.

## Review of the older code (16 Dec 2026)

- A request that may have reached the service (a 5xx, a timeout, a lost connection) is not repeated where the service
  has no way to say "already done": Slack's message, Notion's page, Teams' post, the Sheets append. `error::once`
  turns it into a refusal that says to look there first. Uploads that are only finished later (Slack's file) stay
  retried, since nothing is shown until then.
- Sheets values that start with `= + - @` get a `'`, so what was typed stays what is shown, and a tab name is quoted.
  Jira text keeps its `{macros}` (templates use them); only a `|` in a table cell is escaped.
- Byte offsets cut from a string go through `get`/`checked_sub`, never a plain slice: release builds abort on a panic.
- A layout grid has at most 200 rows (`grid::MAX_ROWS`, mirrored in the window) so a block cannot grow it without end.
- The chat list is read, changed and written in one step (a share and Settings no longer lose each other's change); an import that
  replaces a connection forgets the old secrets, as a delete does.
- Not done here, each for a reason: the screen and sound feed still use localhost TCP (pipes need a Wayland and a
  Windows test); ffmpeg left behind after a crash (needs a Job Object or PDEATHSIG, platform `unsafe`); the catalog's
  rollback guard (needs a signed sequence); a second press after a failed share starting afresh (needs the progress
  kept across presses); Windows' 2560-byte limit on a stored OAuth answer (needs chunking, a Windows test).

## Marks never shown, values in the window (16 Dec 2026)

- The formatted box hid a mark's `**` only while the caret was away, so they appeared as soon as one clicked near a
  bold word (#167). They are now never drawn: the caret is never put inside them (`pointAt` steps to the shown side),
  and every deletion is done on the text (`deleteIn`), not by the browser, which would take one hidden `*` and leave
  the rest showing. A mark whose letters all go goes with them; a value (`{{capture.screenshot}}`) goes whole. The text
  stays the marks, so what is sent does not change.
- The window offers its own capture's values (#168) through the read-only `list_variables` (granted to it for the
  descriptions) and the session's `variables`: a value goes in as its text, since it is known; the screenshot and the
  recording go in by their place, which the share fills, and the box shows them by name, as one piece.
- *Close the window* waited forever when a share returned a link it did not open (#163): it now closes after 5 s, and a
  click in the window keeps it open, for someone using the link.
- A chosen accent now also sets the text shades of the accent (`--accent-text-light/-dark`, mixed until 4.5:1), so the
  current page's icon and links follow it (#162).

## Saved without a word, Enter inside a mark (16 Dec 2026)

- Saving is automatic in Settings, so a *Saved* chip or *Saved as you type* says nothing the person needs; only a save
  that failed is said (#171). Since that is then the only sign, a write is tried twice more first (100 ms, 400 ms) in
  `write_atomic`, where a file held for a moment (an antivirus, the indexer) is the common cause on Windows; a full disk
  is not tried again. *No problems* is gone for the same reason: the layout's chips are only what is wrong.
- Shortcuts follow layouts and connections (#173): a change is saved 0.4 s after it is made, a new shortcut once it
  has a name; its form stays at the top until *Done*, so it does not jump into its card while it is typed in.
- A mark covers one line, so Enter inside one splits it into two marks (#174): closed before the break, opened after,
  the spaces at the break outside (a mark cannot start or end with one). At a mark's first or last letter the break
  goes outside it, so a heading like `**What happened:**` stays whole.
- *Other programs* is a setting few layouts need, so it is behind a gear on the name's line rather than a section that
  takes a full row (#172); what it shows is built from the layout (`otherProgramCall`), so it is always the call that
  works for this layout.

## One way to write a value (16 Dec 2026)

- `{{rule.map}}` has been read like `{map}` since 0.5.0, so two writings lived side by side and the Values page had
  to explain the older one (#178). Settings now hold only the short one: layouts go to schema 2, data rules, field
  fills and connections to 2, and their migration rewrites each text with `template::modernize`, which changes how a
  value is written and nothing else (escapes, Jira's `{code}`, text that is not a value stay; a name that cannot be
  short keeps its long form), so every text gives what it gave. A data rule's file patterns are left alone: only the
  values a value is made from are rewritten. A custom API's body keeps double braces, single ones being JSON's.
- The store's migration keeps the old file (`.bak-v1`) and writes the new one once. An import goes through the same
  `upgrade`, and an export now puts each item's `schema_version` in it, so a later import knows how far to bring it.
  Reading still accepts the old writing, so a text typed or pasted that way works; it is just never written.


## 0.9.5: a voice on this computer, one look, a shorter log (1 Jan 2027)

- **Typing by voice runs on the computer** (#182): whisper.cpp through `whisper-rs`, not a speech service, so nothing
  said leaves the computer and no account or key is needed. Its models are big (43 to 264 MB), so none comes with
  CargoFrame: Preferences downloads one when the person presses *Download*, from its author's page on Hugging Face,
  through `core/net`, and keeps it only if its SHA-256 is the one written in `core/voice` (a file swapped on the
  server is thrown away). The 8-bit models (`q8_0`) are as exact as the full ones at half the size. The engine is
  built for the computers CargoFrame runs on, not the one that builds it (`GGML_NATIVE=OFF`, AVX2 on, which every
  Windows 11 computer has), in `.cargo/config.toml`.
- **The microphone is heard only while its button is on**, one thing said at a time: a pause of 0.9 s after speech
  ends it (the level of the room is learned as it listens, so a fan is not speech), at most 28 s (whisper hears 30 s).
  Only then is the model run, so the window does no work while the person talks, and a loaded model is let go three
  minutes after its last use, as the web views are. `cpal` opens the microphone (WASAPI on Windows, ALSA or PulseAudio
  on Linux; the Linux builds need `libasound2-dev`).
- **A field with choices gets the closest one**, not the words: a dropdown or the tags of a service compare what was
  said with each choice (accents, case and punctuation aside; the whole choice inside the sentence first, then each
  word spelled a little differently), and take nothing when none is close, rather than a wrong one. The choices are
  also given to the model as its prompt, so it spells a label the way the list does. The field is found from the page
  (`ui/src/lib/voice.ts`): any text box, dropdown or formatted box works without its block knowing, and a block that
  knows better (the tags) says so with `use:voiceTarget`.
- **Translation is into English only**: it is what whisper does by itself. Other languages would need a second model,
  so the setting says so rather than offering what it cannot do.
- **One look for both windows** (0.9.5): the theme, the accent and the new *Backgrounds* depth are worked out in one
  place (`theme.ts`, `applyLook`) from one palette, rather than a stylesheet for each theme and the accent mixed in
  afterwards. The depth moves the backgrounds away from the text (deeper) or towards it (softer), borders half as far,
  and the quiet text and the accent's text are recomputed to stay at 4.5:1 on what the backgrounds became, so no step
  can make a text unreadable. The stylesheet keeps only a first paint for dark systems.
- **The log keeps two starts** (#183): `cargoframe.log` is this start's and `cargoframe.log.old` the one before, in
  case something went wrong while quitting; a bug report attaches both. A log of months was never read and only kept
  what is no longer true.
- **Fast enough to type with** (#190): most of the wait was whisper hearing a 30 s window for three words, and the
  microphone opened again for each sentence. The window is now cut to the length said (`audio_ctx`, 50 frames a second
  plus a margin), the decoding is one greedy pass with no fallback, on half the threads, and the microphone stays open
  while the button is on (closed 5 s after nothing asks for it). A GPU build (Vulkan, CUDA) would be faster still but
  would tie the program to drivers; it stays an idea.
- **Models named by what they are for** (#191): *Fast*, *Balanced*, *Accurate* rather than whisper's *tiny*, *base*,
  *small*; the settings keep the ids, so nothing changes for a file already saved.
- **The backgrounds' depth moves the layers apart, not all together** (#193): moving every background by the same
  amount changed the brightness but not the look, so the steps were hard to tell apart. Each layer now has its own
  movement per step (`STEPS` in `theme.ts`): softer brings the page to its sections, deeper pulls the page and the
  wells away from them; the sections hardly move, so text on them reads the same.
- **The accent where the person acts** (#194), and small animations that can be turned off: they cost a little
  work in the web view, so *Small animations* (on by default) and the system's *reduce motion* both turn them off.
- **Noise out, loops caught** (#196): a fan kept the sound "speaking" and whisper, with its window cut close and no
  second try, wrote one sentence twenty times. Four layers now: the microphone's sound goes through RNNoise
  (`nnnoiseless`, pure Rust, 48 kHz frames) before it is measured or written, and the room's level carries from one
  thing said to the next; whisper's second try at a higher temperature is back (it runs only when what it wrote
  repeats itself or is unsure, so it costs nothing otherwise); the window is cut only under 10 s and with a wider
  margin; at most eight tokens a second. What still repeats, a run of four words or more written twice in a row (a
  shorter one three times), is kept once. English into English is no longer asked as a translation.
- **One microphone for every window** (#201): each window ran its own listening, so the button was on in one and off
  in another, and the microphone stayed with a window that had gone. The program now holds the button's state and
  one listening thread; the windows only say which field is theirs (`voice_focus`) and receive what is said for
  them (`voice-said`, sent to one window). The state lives while the program runs, not in the settings: opening
  the microphone on its own at the next start would surprise.
- **One microphone, heard by both** (#204): a recording with the microphone took it through ffmpeg's DirectShow, and
  typing by voice opened it through WASAPI; each opening and closing of one upset the other. Pausing typing by voice
  during such a recording was considered and set aside: continuous recording would have turned it off for hours.
  CargoFrame now opens the microphone once (`cargoframe_voice::tap`) and hands every chunk to each listener; the
  recording is one, fed to ffmpeg like the computer's sound (`pcm::Feed`), typing by voice another. Either can come
  and go; the microphone closes with the last. Linux keeps asking PulseAudio, which shares it already.
- **The microphone's sound starts when ffmpeg asks for it** (#205): the shared microphone was heard from the moment
  the recording was set up, and ffmpeg took a second or so to ask; that second went first, so every word came that
  late over the picture, and the clip stopped where the two no longer matched. What was heard before ffmpeg asked is
  dropped. While a recording runs, whisper takes a quarter of the threads (at most four): ffmpeg runs below normal
  priority so the program recorded keeps its speed, and whisper at half the threads left it too little.

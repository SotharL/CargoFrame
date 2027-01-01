# Status

_Last updated 1 Jan 2027 · version 0.9.5 · public, MIT OR Apache-2.0._

What is verified today, how, and what is not. What each version changed is in the [changelog](changelog.md); why,
in [decisions](decisions.md).

**In one line:** CargoFrame runs every day on the owner's Windows 11 PC, sends real Jira tickets, GitHub issues and
Discord messages, and passes about 1,900 tests on every push; Linux is verified on virtual screens only, and the
services other than Jira, GitHub and Discord only against mocks of their documented APIs.

---

## Verified automatically, on every push

| Area | How | Where |
|------|-----|-------|
| Logic | About 1,180 Rust tests and 55 connector-pack cases: rules, layouts, templates, connectors, retries, migrations, updates, security regressions | `cargo test` |
| Services | Each connector against a mock of its documented API: sign-in, lists, send, retry, never twice; Jira Cloud's real create-metadata answers kept as cases | `core/connectors/src/*/tests.rs` |
| Windows (UI) | About 800 tests on the in-memory backend; whole windows rendered with demo data; guides walked; search entries point at real code | `vitest` |
| How the windows look | Every Settings page and the CargoFrame window in Chrome, smallest and large, light and dark: nothing outside its box, no file missing | `ui/scripts/overflow-check.mjs` |
| Rust and the windows in step | Settings types and defaults generated from Rust; mirror tests for the lists copied by hand; value-finding cases run on both sides | `ui/src/lib/generated`, `mirrors.test.ts`, `pick_cases.json` |
| Whole program, Linux | The real binary captures a fake program on a virtual X11 screen and on a headless sway desktop (Wayland and XWayland, GNOME-like shortcuts); a second sign-in start is handed over; no error in the log | `scripts/e2e/` |
| Windows build | Rust tests and clippy on Windows; installer silent install, upgrade, uninstall and a click on its window | `ci.yml`, `bundle.yml`, `release.yml` |
| Budgets | Idle memory and CPU, capture and window times, script size | `scripts/ci/check-budgets.mjs`, timing tests |
| Languages | Every text of both codebases in French, Spanish, Italian and German, with the same `{names}` | `scripts/i18n/check.mjs` |
| Dependencies | `cargo audit`, `npm audit`; licenses within the accepted list | `security.yml`, `scripts/licenses/about.toml` |

## Seen on real machines

| Where | What works |
|-------|------------|
| **Owner's Windows 11 PC**, since 7 Nov | Install and in-place updates (0.2 to 0.7.3); tray; shortcuts, F-keys and number-pad combinations; screenshots of the window in focus; recordings of the window in focus with sound; ffmpeg downloaded from System; the CargoFrame window; debug mode and its bug reports |
| **Jira Cloud** (owner's site) | Tickets created with the picture; the people search; the create metadata read through the Atlassian connector (a Task needs nothing more; a Subtask a parent) |
| **GitHub** (this repository) | Issues created with pictures in the attachments branch, from the bug-report layout |
| **Discord** | Messages sent through a webhook |

## Not verified yet

| Area | What is missing |
|------|-----------------|
| Linux desktops | A real GNOME, KDE and Hyprland session (trays, the portal's dialogs, KDE's shortcut dialog, `wtype`); the Secret Service credential store (an in-memory stand-in in tests) |
| Services | Real accounts for Google, Reddit, Teams (each needs an app registered by the person), Slack (a bot token), X, Bluesky, Instagram, Claude's composer with a pasted picture; Discord threads and bot lists. New in 0.8.0 and tried against the services' documented APIs only: videos to X, Bluesky and Instagram, Teams files in a channel and a chat, Reddit's post requirements |
| Jira | A ticket sent from CargoFrame with the required-fields check on; Jira Server and Data Center, and its OAuth sign-in through an application link. New in 0.8.1, tried against recorded answers only: the tickets of the project and the similar open ones, people and teams on a site of thousands, a field the create screen does not show left out |
| New in 0.8.1 | Notion (a real workspace, file uploads); the page address of Discord, Slack and other web-page apps through UI Automation; the Teams chat or channel link through Graph |
| New in 0.8.3 | The 14 downloaded connectors against real accounts (each tested against its service's documented API by a mock server only: GitLab, Azure DevOps with a PAT and Entra ID, Linear's signed uploads, Trello, Asana, monday.com's file column, Confluence Cloud and Data Center, Mattermost, Telegram, Mastodon's registration, ClickUp, YouTrack, Zendesk, Threads with a picture server); the signed catalog published by the *Connectors catalog* workflow (the project's key is set; the first run is in the 0.8.3 pull request) and downloaded by a real copy; *New connection* as a store and the account tabs on a real Windows PC |
| New in 0.9.0 | A data rule from before 0.5.0 on a real PC (read in tests from files written by hand); the browser keys as shortcuts on a real GNOME session |
| New in 0.9.5 | Typing by voice on a real microphone, Windows and Linux (PulseAudio, PipeWire): downloading the three models from Hugging Face (their fingerprints were taken from the model pages, not from a download, which the build machine could not reach), hearing English, French and German, the closest choice picked in a real Jira dropdown, the Windows build of whisper.cpp (built by CI, never run); the backgrounds' five steps looked at on both themes on a real screen |
| New in 0.9.4 | A settings file exported and imported between two PCs, the colleague adding their own e-mail; a bug report's log with the home folder masked; the Teams chat link from a window whose title names no chat, on a real Teams; a send to Slack, Notion, Teams or Sheets that timed out (not sent again); stopping a recording from the tray, and the uninstaller's *remove data*, on a real Windows PC and GNOME Wayland; typing, deleting and Enter around formatted words in Windows' web view (#167, #174); a settings write held by an antivirus, tried again (#171) |
| New in 0.9.3 | One button to Jira and Discord on a real PC (#134); the header's status on a real Windows window at 150% (#137); an update of a real Jira ticket showing its new pictures (#135); the project › issue type › parent path on the owner's Jira, a sub-task under a story too (#136); *New parent issue* making an epic with a story on a real Jira, and *No parent* in a Parent dropdown of its own (#140); a named new parent on a real Jira (#146); Jira Free's refusal of a parent reproduced on the test site, the ticket made without it tried against its answer only (#153); the Layouts page scrolled in Windows' web view without copies, a box per project on a real Jira, a component another project has refused and left out (0.9.3); the path side by side and the tabs' own rows on a real Windows window at 100% and 150% (#144, #145); the solid icons and their pop on Windows' web view (#148) |
| New in 0.9.2 | A Jira button with a Parent dropdown sending, on the PC that showed #130 |
| New in 0.9.2 | Jira's `!name\|width=100%!` (screenshot and recording across the text, in a table cell too) on a real Cloud site, and the same on Data Center outside a table; a dropdown's *Starts on* with a real Jira's teams (#122); *Fill it only if it is empty* on a real Jira and GitHub (#126) |
| New in 0.9.1 | Jira's field suggestions (`/rest/api/2/jql/autocompletedata/suggestions`) for labels, components and a custom labels field on a real Cloud and Data Center site; the Team field sent on create and update (Cloud's team id; Data Center's Advanced Planning team field still to try); Asana's typeahead and GitLab's label search against real accounts; custom select, multi-select, user and number fields sent by their key and picked by name (#115, #116) on a real Jira |
| Company setup | A managed folder put in place by Intune or Group Policy on a real PC (tested with temporary folders and `CARGOFRAME_MANAGED`); the Custom API's OAuth with a real identity provider |
| Windows | *Check this PC* on a real PC; sound of one program; several screens and 150% scaling while recording; the winget install of ffmpeg; *Stop the older copy* (administrator) |
| Performance | The budgets on a reference machine (cold windows were slightly over budget on a virtual screen) |
| Releases | A signed release: SignPath Foundation applied for (Dec 2026); the workflow's signing step waits for its settings ([code signing policy](code-signing-policy.md)) |

## Checks to run by hand

On a real PC, with *Debug mode* on (Settings › System), press **Check this PC** first: it tries the screenshot, a
3-second recording, the apps, starting at sign-in, the credential store and the shortcuts, and keeps a report for the
next bug report. Then:

| Check | Expect |
|-------|--------|
| Install `CargoFrame-Setup.exe` over an older copy | The button says Update; settings kept; one sign-in entry |
| A shortcut on a program with a project folder | The window opens with its values and files |
| A recording with sound, then *Take screenshot*, then send | The kept part and area arrive, with the marks and the picture |
| Two shortcuts one after the other | Two windows, each sending its own capture |
| Each service you use: Test, then send | The link to what was made; with the network off, a zip kept |
| Settings in each language and at the smallest size | Nothing cut, nothing outside its box |
| A light and a dark taskbar, two accent colours | The tray arrow and buttons follow the accent |
| On Linux: GNOME, KDE, sway or Hyprland | Shortcut, focus, capture; the portal asks once |

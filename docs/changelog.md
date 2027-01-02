# Changelog

What each version of CargoFrame changed, newest first. The release notes on GitHub say the same for the
people who use it; why each change was made is in [decisions.md](decisions.md).

## 0.9.5

- **Typing by voice** (#182): turn it on in *Settings, Preferences* (its switch on the title's line; off, nothing else
  shows and the feature is fully off, #189), pick the microphone (#188), download a model there (*Fast*, *Balanced* or
  *Accurate*, 43 to 264 MB, named by what each is for, #191), and the CargoFrame window has a microphone button beside
  its title (or Ctrl+Shift+Space, #192). Click a field and speak: after
  a pause the words go in a text, or the closest choice in a dropdown or the tags (*bug, frontend and urgent* is
  three tags). It listens in CargoFrame's language, another one, or guesses it, and can write everything in English.
  The sound is heard on your computer only and never kept or sent. Fast (#190): the microphone stays open while the
  button is on, a short thing said is heard in a window its own length instead of 30 s, in one pass on half the
  processor's threads, and a long sentence is written phrase by phrase
- **Backgrounds** in *Preferences, Appearance*: five steps from *Softest* (flat, the page as light as its sections) to
  *Deepest* (the page and the wells well apart from the sections), each clearly apart from the next (#193). Every
  window follows one look worked out from the theme, the accent and that depth, and its texts stay readable at each
  step
- **More of the accent, and small animations** (#194): the + of each block to add, the buttons, fields, chips and
  blocks under the pointer, the ticks and the chosen model take the accent; the layout builder's grid sits below
  its section. A button gives way when pressed, a switch slides, a block pops when picked; *Small animations* in
  Appearance turns them off (and the system's *reduce motion* does too)
- **One microphone button for every CargoFrame window** (#201): on in one window, it is on in all; what is said goes to
  the window in use, in the field last clicked there. With no CargoFrame window open the microphone is closed, and it
  opens again with the next window
- **A recording of the microphone and typing by voice together** (#204): on Windows, a recording whose layout
  records the microphone and typing by voice share the one microphone CargoFrame opens, so the recording keeps all of
  what is said however often typing by voice is turned on or off, and typing by voice still works while it records.
  The voice is in time with the picture (#205: the second the microphone was heard while ffmpeg started went first),
  and while a recording runs the voice model takes a quarter of the processor, not half, so the recording keeps
  every picture
- **Typing by voice writes what was said once** (#196): a sentence could come out twenty times, whisper looping on
  a fan's noise. The background noise is now taken out first (*Reduce background noise*, on by default; RNNoise, on
  the computer), whisper tries again when what it wrote repeats itself, writes no more words than the time allows,
  and a run of words written again and again is kept once
- **The CargoFrame window's header** no longer shows a *Window* / *Display* chip (#192)
- **The folded sidebar** (#184, #185, #199, #200): an arrow on its own line at the foot, above the guides, folds it and,
  folded, unfolds it again; folded, the icons are centred and keep their height, a visible line stands for each
  group's name, and the search and an open book (the guides) unfold it too. *Guides* carries the same book. The
  icons are a little larger, and the sidebar keeps no empty strip on its right for a scroll bar
- **Values in a table** look the same as in the text around it: the screenshot is its chip, not `{capture.screenshot}`
  (#180)
- **The log** holds this start and the one before, no more (#183); a bug report attaches both


- **Layouts save themselves.** Every change is saved after a short pause, and at once when you leave the layout in
  any way: no Save button any more. A template becomes your own layout at its first change. **Ctrl+Z** and
  **Ctrl+Shift+Z** (or the arrows by the name) go back and forth through the last 50 changes of each layout. Picking
  a block never changes it: a list whose value it does not hold no longer writes its first choice into the block
- **Review of 0.9.4** (16 Dec): marks on a recording are drawn as on a screenshot (Shift squares a shape there
  too); Teams' chat is read in one pass of its window instead of two, and the program's version only for a layout
  that uses it; a template that becomes your layout keeps what was typed while it saved; an exported address loses
  `apiKey` or `X-Amz-Signature` but keeps `author` or `country_code`; a bug report hides `/home/jo` without touching
  `/home/joanna`; the README says which Linux (Ubuntu, Mint, SteamOS in Desktop Mode) and that macOS is not built yet
- **Values in Data parsing** (16 Dec):
  - every value is written the short way, `{map}`: layouts, data rules, field fills and connections written
    `{{rule.map}}` before are rewritten when read (the old file kept beside, `.bak-v1`), and an older export when it
    is imported; a custom API's body keeps its double braces (#178);
  - the *Values* table sorts by any column and finds by any word it shows: a file, what the last capture gave, a
    layout using it, *not used* (#176);
  - a value shows its code, and its name only when it says more; the whole row lights up and opens it (#177)
- **Last fixes before release** (16 Dec):
  - Enter before, after or inside a formatted word keeps it formatted on both lines (#174);
  - shortcuts are saved as they are changed, *Done* closes the form; no *Save* button left (#173);
  - nothing says *Saved* or *No problems* any more in Settings: only a save that failed, after two more tries (#171);
  - the shortcuts using a layout sit next to its *Delete*; a gear beside them shows how other programs fill the
    layout, with the whole call and every block it can fill (#171, #172);
  - the blocks to add are one line of narrower chips (#170)
- **Fixes from testing** (16 Dec):
  - a text with formatting never shows its `**`, `*` or backticks: Backspace and Delete step over them, and a mark goes
    away with its last letter (#167); a screenshot or a recording placed in a text shows as its name;
  - **Value** next to the formatting buttons of the window searches this capture's values and puts one in the text
    as it is, the screenshot or the recording by its place (#168);
  - *Close the window* after a share closes it when the share gave a link too, after 5 s (a click keeps it) (#163);
  - a block clicked in the builder takes the keys: Delete removes it, Ctrl+Z brings it back (#164);
  - the layout's *Save as copy* and *Delete* sit next to its name, the undo arrows start the grid's toolbar, and
    "Every change is saved" and "Add:" are gone (#165);
  - *Keys* and *Time* are offered in a layout, and in the window, only when the recording shows them (#166);
  - the icon of the page open in Settings, and links, take the accent colour chosen (#162)
- **Review of the older code** (16 Dec): a send to Slack, Notion, Teams or Google Sheets that timed out is never
  posted a second time, it says to look there first; a Sheets cell that starts with `=` stays text; a `|` stays in
  its Jira table cell; a Notion page named with accents, a pack text with a wide space and a long token lifetime no
  longer close the app; a recording that stops by itself says why and the tray follows; stopping one from the tray
  no longer freezes it; closing Settings leaves a recording started by a shortcut alone; deleting, replacing by an
  import or resetting a connection forgets all its secrets; an older pack never replaces a newer one; the Threads,
  Telegram, ClickUp and Confluence packs are fixed (1.0.1); the uninstaller removes the data it should; keys in the
  window stay in the box they are typed in, the crop stays inside what is shown; the log keeps its history when a
  second CargoFrame only passes a command
- **Select, move and stretch marks** on a screenshot and on a recording: *Select* picks a mark and frames it with a
  dot at each corner. Drag it to move it, drag a corner to stretch it, hold Ctrl to keep its shape; the arrows move
  it, Delete removes it, a double-click on a text writes in it. Each change is one step for undo, as is a text
  changed or *Clear all*
- **Choose the editing tools** in the layout: a screenshot's and a recording's settings show their tools, all on;
  a click turns one off (and on again), and it is no longer shown in the window. A toolbar with no tool left is
  not shown at all
- **Hide** in the picture editor: drag over a name, an address or a token and it is pixelated, with blocks larger
  than a letter, in the picture sent and copied too. After *Read text*, **Hide them** (or *Hide 1 line* for those
  picked) hides each line found; each hidden part is undone like any other mark
- **Reports from automated tests**: `cargoframe open --picture <full path>` takes a PNG (a test runner's own picture
  of the failure) as the screenshot, shown, editable and sent like one; a file that is not a PNG or is too large is
  refused with a note, and the screen's screenshot stays. The guide to customizing has a Playwright recipe: a failed
  test opens the window with its title, error, picture, video and trace, ready to check and send
- **The Settings sidebar folds to its icons** (the button by the logo), for more room; the names stay as tooltips and
  for screen readers, Ctrl+F opens the search, and a guide unfolds it while it runs
- **An accessibility pass**: every view of Settings and the CargoFrame window now passes the WCAG 2.1 A and AA rules
  (axe, in the checks), in light and dark. Links, errors and warnings are written in a shade that reads at 4.5:1;
  a block of the layout builder is read as a block, with its own buttons inside; a shortcut box says its keys;
  the file viewer's files are buttons with a close button each; its lines can be scrolled from the keyboard
- **Exported settings never carry who you are.** A connection goes without its sign-in, as before, and now without
  your e-mail address, your handle, an API key a connector marks personal (Trello's), a header that signs in, or a
  user name, password or key written into an address. The import says to add your own, and takes the connection
  without them. A bug report about CargoFrame masks your home folder (which holds your account's name) and e-mail
  addresses in what it attaches
- **The link of a Teams chat** is found when the window's title does not name the chat: CargoFrame reads, on your
  computer, the chat selected in Teams' list and the conversation's heading, and asks your Teams connection for its
  link. A tenant that refuses the sort of the chats is asked again without it. The window says when the link was
  left out, and why: no Teams connection, or no chat found. The builder says, under a text that uses `{app.link}` or
  `{app.url}`, that a Teams chat needs a Teams connection
- **Six more values** filled in by CargoFrame: `{app.version}` (the program's own version, as its file says,
  Windows), `{app.window}` (its window's size), `{capture.datetime}` (date and time with the time zone, ISO 8601),
  `{capture.utc}`, `{capture.timezone}` and `{system.language}` (the system's language and region)
- **Templates reworked**, the basics of each service and a bit more:
  - every issue tracker (Jira, GitHub and the connector packs) gets a description with *Steps to reproduce*,
    *Expected* and *Actual* under where it was seen, and an environment with the program's version, the window's
    size, the time with its zone and the system's language
  - Jira: *Team* and *Components*, each waiting for the project; GitHub: *Assignees* and *Milestone*; Reddit: the
    subreddit's *Flair*; GitLab: assignees and milestone; ClickUp: assignees and priority; Linear and Asana: the
    assignee; Trello: members; Azure DevOps: priority and severity; Zendesk: group, type and tags
  - messages to Slack, Discord, Teams and the custom API say the page as a link under where it was seen; Claude's
    prompt names the program and the system; a Google Sheets row adds the program with its version and the system

## 0.9.3

- One sharing button can send to several places at once (#134). Its properties have a tab per place, like the
  accounts of a connection: **+** adds one, **✕** stops sending to it, and each tab has its own *Share to*, fields
  and fill fields; the label, prompt and what happens after sharing are the button's. The window shows one button
  with a dot for each other place, sends to each in turn, and gives a box under each block for each place. A place
  that did not go is sent again by the next press, without sending again to those that went
- What the window is doing and what came of it is on the header's line now, beside the window's title, in place of
  the bar at the bottom (#137): a short text with a spinner while it prepares and sends (*Sending to Jira… (1/2)*),
  then the result, an error icon for what did not go and a success icon for what went. A click on an icon shows
  the details across the header (the message, where the copy went, *Open*, *Reconnect…*); a click anywhere else,
  or Escape, hides them. Nothing sent: only the error. All sent: the success. Some sent: the text, the error, then
  the success. On a narrow window the line goes under the title
- *Open what was made (the ticket, the post) once it is sent*: a sharing button can open the link of each ticket
  or post it made, then close the window when it is set to (#137)
- Jira: updating a ticket showed its old pictures in the text, since the new ones had the same names and Jira shows
  the first file of a name (#135). An update now names a picture whose name is taken on the ticket
  `screenshot-2.png`, `-3`… and its text points to that one; a share tried again keeps the same names
- Jira's parent (#136): one dropdown can hold the whole path, the project, then its issue type, then the parent the
  new ticket goes under, each step inside the one before, as Discord's channel then thread. The Jira templates use
  it in place of their Project and Issue type dropdowns. The parents offered are the level above the issue type
  picked (an epic for a story, a story for a sub-task): yours first, then the open ones of the project; a key can be
  typed. A separate *Parent issue* dropdown still works, with the team picked listed first (*Your team's*)
- A dropdown's path can have any number of steps; a step that must be chosen (Jira's issue type) starts on the
  first listed, one that may be left empty (Discord's thread, Jira's parent) starts on *New message or post*, *No
  parent*. Each step remembers its last choice under the choices before it. Layouts saved before open as they were
- A list that comes after several choices is asked with all of them (`parents:OOP/10001`)
- Jira's parent can be left empty or made new (#140): *No parent* comes first, in the path and in a *Parent issue*
  dropdown of its own, which no longer starts on a ticket it cannot let go of. *New parent issue* makes the parent
  with the ticket, one level above it, with the ticket's summary, assignee, team and components (what its screen
  does not take is left out, never in the way); it is made once, even when the share is tried again, and is never
  remembered as a choice. A layout can make the parents list only the ones assigned to you (*Lists*, in the builder)
- A list says itself whether it may be left empty, and what that entry is called: *No parent*, *No team*, *Default
  priority*, *New ticket* (Jira's ticket to update), *New issue* (GitHub's), *New message or post* (Discord's
  threads). A dropdown or a step of a path on such a list shows it first; a block made optional in the layout shows
  *None*. The dropdowns to update a ticket or an issue are called *Ticket to update* and *Issue to update*
- A separate dropdown for a list the path already holds (an *Issue type* beside a *Project* that goes on to the issue
  type) is pointed out in the builder and the window, whichever comes first, so the path stays the one place (#141).
  A sub-task picks its parent among the level above it, and Jira's own rules say when it needs one
- A list's own groups (*Assigned to you*, *Open in the project*) stay beside *Recently used*, in a dropdown and in a
  step of a path alike
- Each tab of a Tabs block has rows of its own (#144): a tall block in one tab (a path in Tags) no longer leaves a
  gap under the blocks of another (Assignee, Team in Base). The Tabs block is as tall as its tallest tab. A long
  warning under a narrow dropdown wraps inside it instead of running under the next block
- The steps of a path sit side by side, each at least 150 pixels wide, going on to a new line only when the block is
  too narrow (#145): Jira's project, issue type and parent take one line. *Steps one under the other*, in the
  builder, stacks them as before. A step chosen again starts the steps after it over, since they list what is
  inside it. The Jira ticket templates give the path one row
- *New parent issue* asks for the parent's name in a box under it (#146); left empty, the parent takes the ticket's
  summary, as before. The parent's description says it was made with the ticket, in place of the ticket's text
- The lists a block can show have short names, without the notes in brackets (#147): *Labels*, *Issues*, *Parent
  issues*, *People*, *Teams*, *Components*, *Versions*, in Jira, GitHub, Notion and the connector packs alike. The
  builder says under *List* when the service searches it as it is typed, and no longer offers *Jira fields*, a list
  only there to pick a field for *Values of a Jira field*
- The status icons are solid now, a filled circle with a bold mark, and appear with a short pop (#148), none when
  the system asks for less motion: on the chips (*Window*, the checks of the builder) and on the header's line
- Less space between blocks: 8 pixels in place of 12 (#149)
- What a sharing button waits for (*“Summary” needs a value*) is on the header's line, with a warning icon whose
  details list everything missing, in place of under the button, where it made the column scroll (#150). The
  button's tooltip says it too
- A dropdown, tag box or text box opens only from its box: a click on its title does nothing (#151)
- A long error no longer makes the CargoFrame window scroll sideways: it is cut on the header's line and whole in its
  details (#153)
- Jira: a parent the site's plan does not allow for the issue type (Jira Free refusing one level above another without
  Premium) no longer fails the whole share: the ticket is made without it, and the window says why (#153)
- **A block shown only for some projects.** In the builder, *Shown* turns a text, dropdown, tags, files or log block
  into one shown only for some choices of a dropdown: a Components box for each Jira project, each with its own list
  and starting tags. A hidden block is not needed or sent, and a row only hidden blocks hold takes no room, so boxes
  for different projects can sit one under the other. The grid marks such a block with its choices
- Jira: a value refused for a field the ticket can do without (a component the project does not have) no longer
  blocks the ticket: it is left out, of a new ticket and of an update, and the window says which and why
- The status icons no longer leave copies of the Layouts page on screen while it scrolls in Windows' web view: their
  pop ends instead of holding its last frame, which kept them and the blocks around them on layers of their own
- The move grip of a Tabs block sits on its top edge, no longer over the *✓ Sent* of the block in its corner; tab names
  use the room they have (*Update existing* whole)

## 0.9.2

- A Jira button still offered only *Save locally* although Jira was signed in (#130, #132). The cause was in the
  window: a dropdown the button sends whose list came back empty meant *nowhere to post*, and a Parent dropdown
  (Jira's suggestions, empty until something is typed) was enough. Only a field the service requires (Jira's
  project and issue type, Discord's channel) can now leave a button with nowhere to post, and never a list the
  service searches as it is typed. The change to the sign-in check (below) stays, but was not the cause
- Jira: the screenshot and the recording put in the text were shown as a small 200 × 183 box (the screenshot as a
  thumbnail, the recording 640 wide, the two in a table at Cloud's default size). They are shown across the width of
  the text, as tall as their own shape, in a table cell too (`!name|width=100%!`); a Data Center table keeps them at
  their own size, since its `|` would end the cell
- The other services were checked: GitHub, GitLab, Linear, YouTrack, Teams, Azure DevOps and Notion set no size on
  the picture, so it is shown at its own size up to the text's width; Confluence's is 800 pixels wide. None changed
- Jira's Team field: a team picked in a dropdown was sent as `{"id": …}`, which Jira refused (*Team id
  'JsonData{data={id=…}}' is not valid*). It is sent as the team's id itself (#121)
- A Tags block's last tags used (*Last used:*) were cut by the block, with a scroll bar, when its row was one line
  high. A dropdown, a Tags block, a one-line text and a sharing button now make their row as tall as what they hold
  (#120)
- A dropdown can start on a choice picked from its list in the builder (*Starts on*, a team found by name too),
  which the window offers first and the person can change; when the block remembers its choices, the last one used
  comes first (#122)
- Jira test window: a Jira button saved a zip instead of sending (#130). A sign-in the credential store did not
  give back once was kept as *signed out* until CargoFrame restarted, so the window offered *Save locally*; it is
  asked again each time now, and only a sign-in found is kept
- The last tags used under a Tags block no longer spill over the block below in a full window (#124, after #120):
  each row is as tall as the dropdowns, tags and one-line texts in it need, and the page scrolls when it must
- Block titles in the window stay on one line, cut with an ellipsis, the whole title on hover (#127)
- The builder's grid: a block's kind, *(dropdown)*, gives way before its title is cut (#128)
- *What this button does with each block*: a click beside a list no longer opens it (#125)
- *On an issue that is there* offers *Fill it only if it is empty* for every block, a single choice too: Jira,
  GitHub and the downloaded connectors read the issue and leave a field that holds something (#126)
- *− Tab* takes the last tab away with the blocks in it, and with two tabs left takes the tabs away, the first
  tab's blocks staying on the grid (#129)
- A text block can name the screenshot or the recording (role *Screenshot name*, *Recording name*): its values are
  filled in, `{capture.date}_{project.name}_Screenshot` gives `2026-12-08_Game_Screenshot.png`, sent and kept under
  that name, in the zip too; the person can change it in the window, and empty keeps `screenshot.png`
- serde_json 1.0.157, for three advisories published on 7 December (RUSTSEC-2026-0649, -0650, -0659): CargoFrame
  reads the services' answers with it

## 0.9.1

- People: a list Jira searches stayed a list of its first 50 once it loaded, so typing a name only filtered those 50.
  It is asked of Jira again as it is typed, as it was meant to be; the same was true of every searched list and of
  the lists that wait for a choice
- Jira's Team field can be sent: the Teams block goes in it by itself. Any dropdown or Tags block whose list is a
  field's own is sent in that field unless the button routes it elsewhere or *Not sent* is chosen
- Jira's labels and components are searched as they are typed in a Tags block, components with the project chosen
  (or the whole site's before one is); a custom labels field gets its values through
  `suggestions:customfield_…`, and is sent as a list
- The builder lists your Jira's own fields by name for *Values of one of your Jira fields*, searched as typed, and
  a project by name for the lists read for one; no field id or project key to type (#115). A dropdown or Tags block
  on a field's values is sent in that field as Jira describes it: a single choice as its option, several as a list,
  a person by account, a number as a number (#116)
- A Tags block's list menu offers the lists Jira searches again (labels, components), hidden by 0.9.1's change
- A Tags block's list that cannot be had says why, instead of "[object Object]"
- Lists read whole on large sites: Jira's projects (every page), GitHub's repositories, labels and people (up to
  1,000), Reddit's subreddits, Discord's servers (200); GitLab's labels and Asana's people and tags are searched
  (packs 1.1.0)

## 0.9.0

The first release that is meant to stay: everything that only existed for files of early versions is gone, the
services start uninstalled, and the docs describe what CargoFrame is and where it goes next.

- Data parsing: a file is read as text, and a value is what was selected in it (or made from other values). A data
  rule saved before 0.5.0 is read as today's: a value found between two texts or as the line holding a text becomes a
  selection; one found another way (after a name, a JSON, YAML, TOML, INI, XML or CSV key, a regular expression, a
  detail of the file) is kept, says *made before CargoFrame 0.5.0: select it again*, and gives nothing until it is.
  The readers of those formats are removed with five libraries, the YAML one among them
- A field fill saved before 0.3.0 has its starting value read as its first step ("if the field is empty, set it")
- Shortcuts: one list of keys in the program says, for every key, what its keycap shows, its name for Wayland
  desktops, whether it may be a shortcut alone and whether the system can hold it; the shortcut box reads it, so the
  window holds no list of its own. The browser keys get their real names in GNOME and the portal
- Layouts: the picker has no *Layout* label above it any more, the tab says it (#106)
- Shortcuts: *Add a shortcut* is on the title's line (#111), and a shortcut is edited in its own card instead of
  below the whole list (#110)
- Settings no longer opens a page by the names it had before 0.7; a remembered page that no longer exists opens
  *Connections*
- One date library instead of two (`jiff`; `chrono` is no longer compiled); three libraries updated
- One reader for every settings file (the organisation's and the person's), one helper for the pictures the window
  sends; the commands registered from the windows' permission files alone; the window's limits generated from Rust
- Texts: "{name} (copy)" and the step count on a sharing button are translated
- Design: an *Ideas for the future* section (an AI the person chooses, off by default, to suggest the report; a
  redact tool; reports from automated tests; layout packs…); the development plan follows it

## 0.8.3, 6 Dec 2026

- Connectors you download: *Connections, New connection* is one list, like a store, of every service (#99): search,
  sort by name, installed or favourites, star the ones you use. Nothing comes installed: **Install** a service
  CargoFrame knows (its card opens), **Download** one kept as a connector pack in CargoFrame's repository, and
  **Uninstall** it again. What your organisation does not allow is not listed. A service that already has a
  connection stays installed. Fourteen to start: GitLab, Azure DevOps
  Boards, Linear, Trello, Asana, monday.com, Confluence, Mattermost, Telegram, Mastodon, ClickUp, YouTrack, Zendesk
  and Threads, each with its card, guide, template and translations
- A connector is a file of data, not code: one engine in CargoFrame runs them all, sends only to the addresses each
  one declares, and adds the sign-in itself. The list is signed, and a connector is used only if its signature and
  fingerprint match, when it is downloaded and at every start ([connector-packs.md](connector-packs.md))
- Azure DevOps and Mastodon sign in in the browser (Microsoft Entra ID; Mastodon registers CargoFrame with your
  server first), or with a token. Confluence can use the sign-in of a Jira connection on the same site
- Several accounts of one service (#101): a card per service, one tab per account. **＋** adds an account (once the
  one being added is saved with a name); *Delete*, now at the end of an open card's last row, removes the account
  open, or the card with the last one. Each account stays a connection of its own, so layouts keep working
- A connection's card shows only *Edit* and *Test* (or *Sign in*) on its right while closed; open, **＋** and *Guide*
  take *Edit*'s place, *Test* stays where it was, and *Sign out* follows (#103)
- Each service shows its logo in *Connections* (its row and its card): a downloaded connector's own icon, and for the
  program's own services a file put in `ui/src/assets/services/` (none in the repository: logos belong to their
  owners, see the README there); without one, its initial in its colour (#104)
- `CF_PACKS=gitlab,linear` (or `all`) puts connector packs into a build, installed from the first start (none in
  the official builds)
- A list of connectors that was never published says so, instead of "answered 404" (#100); the project's signing
  key is now in the program
- Debug mode: *Load a connector from a folder* tries a connector being written, unsigned and marked so
- Organisations can host their own copy of the list and sign it with their own key (`connector_catalog`,
  `catalog_keys`), turn downloads off (`"connector_catalog": "none"`), and allow connectors one by one
  (`"services": ["pack:gitlab"]`)

## 0.8.2, 5 Dec 2026

- Connections is in two tabs (#92): *Connections*, the ones made, and *New connection*: your own API on one line,
  then every service this copy can send to, with a search. With none made, the page opens on *New connection*
- A connection's card opens in place to change it (#91): its settings and its token or sign-in, saved as they are
  typed; *Done* or a click elsewhere closes it. Claude's pinned chats are in Claude's card
- Each card has a *Guide* button (#96), beside *Edit*, *Test* and *Delete*, that walks through that service's setup.
  The Guides menu keeps one *Connect a service* guide instead of one per service
- Export and import take connections too (#93), without their tokens or sign-ins: the import says to add them.
  What the organisation set up is not offered for export or deletion
- System: *Speed and memory* is *Performance* (#94), above *Debug mode*, with *Windows kept ready* first in it
- Performance's timings are green within their target, orange over it, red over five times it, and in the accent
  colour when they have none (#95)

## 0.8.1, 5 Dec 2026

- Jira lists only the issue types of the project chosen, and the issue type, components and versions wait until
  the project (and the issue type) is chosen; another project lists its own again. Every service can say which of
  its lists come after which choice (#82)
- A choice in a list is remembered as soon as it is made, so the next capture starts on the project picked even if
  nothing was sent (#82)
- `{app.url}` and `{app.link}`: the address of the page a browser shows, and the window's title as a link to it,
  sent as each service writes a link (Windows: Chrome, Edge, Firefox, Brave, Opera, Vivaldi). Links written
  `[words](https://…)` in a formatted text become links in Jira, Slack, Teams, GitHub, Discord and Reddit (#84)
- Fixed: a value a text names that the capture does not have is left out, instead of staying as `{name}` with a
  purple "has no value" chip under the box (#81)
- Fixed: the CargoFrame bug report of another program said `{cargoframe.where}` in its title; it now names the
  program and its window, and the version (#83)
- Reddit's flairs wait for the subreddit and list that subreddit's own, the same way (#82)
- Settings no longer pauses while it reads the password store or walks CargoFrame's folders: checking a layout,
  what a button sends, deleting a connection, *Your data* and *Reset CargoFrame* run beside the window (a locked
  keyring on Linux could hold Settings until it was unlocked)
- Less repeated work on each capture: the trigger, the data rules and each connection's description are read once
- For developers: `commands.rs`, `video.rs` and `share.rs` are folders of files under 710 lines each
- Fixed: in a full-screen window, rows holding a one-line block (a dropdown, a title, tags, the button) grew and
  left gaps; the boxes, the picture and the log take the extra height instead (#80)
- `{app.url}` and `{app.link}` for apps: Discord, Slack and other apps built on a web page give the address of the
  channel shown (Windows); Teams, the app or in a browser, gives the link of the chat or channel in focus through a
  signed-in Teams connection (Windows and Linux)
- The *Jira ticket* template follows Jira's order: project, issue type, ticket to update, assignee and priority,
  summary, description, labels, comment. The computer's details go in Jira's Environment field
- *Ticket to update* lists only the project's tickets (yours first) and searches the project by key or words
- A field the project's create screen does not show is left out and the ticket made, instead of the whole share
  failing; what the Environment held goes below the description
- People and teams on a large Jira site: the assignee list fills even when most of the site cannot be assigned
  there, the Team field is Atlassian's own (not Tempo's), and several words find a team in any order
- *Similar open tickets* (Jira) and *Similar open issues* (GitHub) come first in the list of tickets to update:
  the open ones with the issue type, labels, components and versions picked in the window, asked again as they
  change. GitHub's issues can be searched by number or words
- **Notion**, a new destination: a page in a database (or inside a page) with its title, tags and any property
  named like a field, the text as Notion blocks, the screenshot, recording and files in it, and the computer's details
  folded under *Environment*. Signed in with an internal integration's secret; templates *Notion page* and *Notion
  page with a recording*, and a guide
- A line of a starting text whose values are all missing is left out with its label
- The sharing button's panel in the builder is shorter: what the service takes as it is goes on one line, the video
  row only for a layout that records, and tabs and log viewers (never sent) are not listed
- Fixed: a dropdown's list opened far below its box in the CargoFrame window (#87)

- A [privacy policy](privacy.md) and a [code signing policy](code-signing-policy.md), linked from the README and
  from every release page: what CargoFrame sends, keeps and changes on the computer, and how its releases will be
  signed (free code signing by SignPath Foundation, applied for)
- The Windows installer says, before its button, that it adds CargoFrame to the Start menu and that nothing is sent
  until you press a button; when another copy is set to start for everyone on the computer, it says that this entry
  will be replaced. `install.sh` says what it will add before it adds it
- Fixed: since 0.7.0, the first start of a new version opened Settings on the tour even when CargoFrame started by
  itself at sign-in or for another program's `open`. Those starts stay in the tray again; the tour waits for a start
  by you (found by the Linux package test, which had failed since 0.7.0)

## 0.8.0 (28 November 2026)

- Set up every computer at once: an administrator puts layouts, shortcuts, connections and data rules in a read-only
  folder (`%ProgramData%\CargoFrame\managed`, `/etc/cargoframe/managed`, or `CARGOFRAME_MANAGED`). They win over a
  person's own, show *Set by your organisation* and cannot be edited or deleted (a layout can be saved as a copy).
  A `policy.json` there decides the services allowed, the update check, debug mode and whether people may add their
  own connections; tokens and sign-ins stay each person's own
- Company sign-in: Jira Data Center through an incoming application link (OAuth 2.0 with PKCE; the administrator makes
  the link, people sign in in the browser with the company's sign-in), and the Custom API through your identity
  provider (OAuth 2.0 in the browser, or client credentials for a service account)
- Recordings everywhere: X and Bluesky post the recording as the post's video (X's chunked upload, Bluesky's video
  service), Instagram as a reel (through your picture server), each waiting until the service has processed it. A post
  holds a video or pictures, so the recording goes and the window says the screenshot was left out
- Teams sends the recording and the ticked files: in a channel they go in its Files and are attached to the message, in
  a chat they go in your OneDrive with a link the organisation can open. It needs the new `Files.ReadWrite.All`
  permission: a connection signed in before posts without them and says to sign in again
- New templates: *Teams message with a recording*, *X post with a recording*, *Bluesky post with a recording*,
  *Instagram reel of a recording*
- `cargoframe open` takes files (`--file <full path>`, up to 20): added to the layout's first Files block, copied into
  the capture and ticked. A layout that records can now be opened by another program: it starts recording, and the
  values and files wait until the recording stops (the shortcut again, or a second `open`), then fill the window
- What a service refuses to send without is said before sending, for every service: the Slack, Discord and Teams
  channel, Reddit's subreddit, Jira's project and issue type. A button that sends none of them is an error in the
  builder (its field list marks them *(required)*); a block that sends one while empty is named under the button,
  which stays grey. Reddit is asked what the subreddit requires (a flair, a text), as Jira is asked for an issue type
- Open source: MIT OR Apache-2.0, at the user's choice, with a NOTICE asking for credit (`LICENSE-MIT`,
  `LICENSE-APACHE`, `NOTICE`); the name and logo kept for the official copy (`docs/trademarks.md`); `.github/CONTRIBUTING.md`
- The licenses of every library CargoFrame ships with (`docs/third-party-licenses.md`, written by cargo-about), in the
  installers with CargoFrame's own
- System, Updates: a line with the license and a link to the source; the GitHub token is only for a private copy
- Recording on a new install: 30 frames a second, the last 15 seconds kept, at the screen's own height (*Largest height* 0); settings already saved keep their values
- Docs: the development plan rewritten as the plan to build a tool like this, in order of priority (milestones, effort, metrics, risks); `docs/customizing.md`, recipes to change it; `AGENTS.md`, the rules for AI agents; the design without version history, with a feature map; the status page by area; fresh pictures in the README
- Removed: the spikes page (its questions are the plan's first milestone, the recording measures are in `docs/performance.md`), an old colour chart, an unused dependency (`tracing` in `ocr`) and four unused functions in the windows
- Fewer files at the top of the repository: the changelog, the trademark policy and the third-party licenses moved to
  `docs/`, the contributing guide and the security policy to `.github/` (GitHub still shows them), the cargo-about
  settings beside its script; `rustfmt.toml` removed (it only repeated rustfmt's defaults)
- The development plan's "One press, end to end" diagram shows on GitHub again (a `;` cut its line short), and a new
  check (`scripts/ci/check-docs.mjs`, in the gate and CI) fails on a broken link, a missing section or picture, or a
  diagram line Mermaid would cut

## 0.7.3 (25 November 2026)

- *Check this PC* in debug mode: the real tests run on the PC itself, in a report the bug report attaches
- An overflow check of every page in a real browser, in the checks and CI
- Tests that compare the window's copies of the program's lists, and value-finding cases both sides run
- The key steps logged with their time (capture, recording, share), a panic with its thread and backtrace
- This changelog, and a status page that says what is true today
- The windows no longer load the demo's in-memory backend (`memoryApi.ts`): 12 KB less to load, gzipped
- No more `ERROR tauri::manager: asset not found: favicon.ico` each time a window opens on Windows: the pages name an empty icon
- A second sign-in entry that starts CargoFrame again no longer opens Settings at every sign-in; the log names the other program
- The Settings timing is no longer left running when Settings is only brought to the front (a 99-second "usable" was logged on a reload)
- The log says which program started (its path), so two copies on one PC can be told apart
- Jira: the window names the fields Jira requires for the issue type picked that the button does not send, and waits for them
- The builder warns about a block no sharing button sends (what is put in it goes nowhere)
- *Check this PC* shows whenever debug mode is on, with its own heading, and is found by the Settings search
- The settings types and their defaults come from Rust (`ts-rs`, test-only): the window keeps no copy of its own

## 0.7.2 (25 November 2026)

- An update no longer undone at sign-in by an older copy in the machine's startup list
- Debug mode, for reporting a problem in CargoFrame itself
- A value of several parts and grips on a selection
- The Tags list over the blocks below it
- The Columns control, the first tab's corner, the Fill fields form and the New value panel fixed
- Jira people and teams searched by name, a new ticket assigned to you
- The formatted text box fixed for Enter and a paste in the window
- A recording of several screens kept to about the main screen's size
- Tags picked from the service's list
- Copy, paste, duplicate and delete in the layout builder, and locked tabs
- The computer's details as values
- Deleting several items in Files & backup

## 0.7.1 (20 November 2026)

- Updates found again on Windows
- A followed window recorded on its own screen without redrawing its outline as it moves
- Shortcuts of any keys, watched by CargoFrame when the system cannot
- ffmpeg downloaded and updated from System
- Templates that record the window in focus beside its screenshot, with starting texts that use the values and a recording/screenshot table
- Jira and GitHub issues created or updated, each field as its mapping says, with a comment and a vote
- Blocks that must be filled before sharing
- File tabs in Data parsing that close and stay until Settings closes

## 0.7.0

- Settings regrouped: Connections
- Layouts, Shortcuts, Data parsing, Recording
- Preferences, Files & backup, System, each page with an icon
- A tour that starts after an install or an update
- Recording made lighter (the graphics card's capture and a hardware encoder where they work, ffmpeg below normal priority, one conversion)
- The log viewer reads a time selected in a line and follows the clip as it plays
- A file dropped in Data parsing opens, and a long line no longer pushes the panel out of sight
- The wording of the four languages brought to the terms technical tools use

## 0.6.0

- French, Spanish, Italian and German besides English: the computer's language by default and a setting in General, the packs checked on every push

## 0.5.1

- The ready-made layouts brought up to date: one-line titles, `{app.title}`, hashtags for X, Bluesky and Instagram, the time over a recording and its logs from the recording

## 0.5.0

- Values made by selecting them in a file of a capture, read in several files with the newest winning, written `{map}`
- Data & fields as Values and Files, Fill fields a tab of Layouts, `{` and a values preview in the layout builder

## 0.4.1

- The time shown over a recording, the log lines written during it, read with time formats people write or data rules set
- A Tabs block
- The layout round: rows that hold one line, sharing dots, the recording's tools above it as icons, the log viewer opened large in the middle

## 0.4.0

- A Tags block, and where tags go per service
- A log viewer block
- Files added by hand
- Values made from other values
- Continuous recording, held to start and stop
- The keys pressed shown over a recording
- A recording that follows a moved window
- A search in Settings
- Text blocks that keep one line
- The sharing boxes in the block's corner

## 0.3.1 (a fix)

- A Text block's settings did not open in the layout builder once a data rule read a value

## 0.3.0 (the 10 November round)

- A sign while recording, and the focus followed
- Tables and code blocks in the formatted box
- The screenshot and the recording placed in the text for Jira, GitHub and Teams
- The values list beside the starting text
- *Read text* on the screenshot
- Wider layouts, with up to 24 columns
- The video crop and marks reworked
- Text on screenshots with bold, italic and a box
- Several subfolders in a Files block
- The layout builder split in half
- The guides grouped

## Before the numbered versions: 2026-11-09

- Data & fields: read values from files, then fill the service's fields with them by steps; formatting in the layout builder's starting text; a GitHub connector; Data from files as a flow: if a file is found, add it and read values, no format to pick; links to web pages in the guides; a formatted box that shows its formatting, with *Message of* on the Text block
- A shortcut records or takes a screenshot from its layout; fixed: a window whose layout had a dropdown stayed on Loading; X, Bluesky and Instagram against mock servers, one build switch per service, `cargoframe open`; the flow review: Settings grouped by content, General split into General, Your data and About, the duplicate video editor removed from Settings, Linux trusts the system's certificates

## Before the numbered versions: 2026-11-07

- The second 7 November round after the installer test: one path to post with threads, sound recorded from Windows itself, Your data and reset, notifications switch, text formatting, Setup checks, Data from files as a sentence
- The twelve changes of the first 7 November feedback round: Discord webhooks, dependent dropdowns, last choices, get-token buttons, Claude app install, screenshot with video, in-app guides, Connections under Setup
- Phases 8 to 12, including video, merged to `main` in pull request #19
- The settings update (General and Safety, Save locally, layout templates, text and log rules, export and import), pull request #12

## V1 (23 October 2026)

- Merged to `main` from `dev/v1` in pull request #1

# Privacy policy

_CargoFrame 0.8.1 · 2 December 2026_

CargoFrame runs on your computer. It has **no telemetry**: it does not count, measure or report how you use it, and
the project runs no server that receives anything from it. **Nothing about you or your screen leaves your computer
until you press a button that sends it**, and then it goes only where that button says.

## What CargoFrame sends, and where

| When | To | What |
|------|----|------|
| You press a sharing button | The service of that button, at the address you set up (your Jira, Slack, GitHub…) or the web address of your Custom API; a button set to send to several places sends to each of them in turn, as its tabs in the layout say; with *New parent issue* picked, Jira gets a parent ticket first, with the name typed for it (else the ticket's summary), the ticket's assignee, team and components, and a description naming the ticket's summary | What the window shows as ticked or filled in for each place (its own box under each block): the screenshot or recording, the texts, the choices, the files ticked |
| A window that needs them opens, or you test a connection | The services you connected | Requests for their own lists (projects, channels, people, labels), the fields a ticket needs, and whether your sign-in still works. Nothing from your screen |
| A shortcut opens a layout that uses `{app.url}` or `{app.link}` while Teams is in focus | Microsoft Graph, through your signed-in Teams connection | Requests for your chats and channels, to find the link of the one the Teams window shows (its title, the chat selected in its list, its headings). These are compared on your computer; nothing from your screen is sent |
| A share went and its button is set to *Open what was made* | Your web browser opens the link of each ticket or post made | Nothing more than opening that page, as if you clicked *Open* |
| You sign in to a service | That service, in your web browser | The sign-in happens on the service's own page; the answer comes back to CargoFrame on your own computer (`127.0.0.1`) only |
| Instagram, when you send to it | The picture server **you** set up, then Instagram | Instagram fetches the picture from a web address, so it is first put on your server |
| Claude, when you send to it | Nothing is sent by CargoFrame | It opens the Claude app or claude.ai and pastes the picture and your text; you send it there |
| *Check for updates*, or the daily check if you turn it on (off by default) | GitHub (`api.github.com`), CargoFrame's public releases | A request for the list of releases, then the installer when you press *Install*. Nothing that identifies you: the program says only its name and version, and sends no token for the public repository |
| You open *Connections, New connection* (once each time Settings shows that tab), or press *Try again* there; never when your organisation turned downloads off | GitHub (`github.com`, the `connectors` release of CargoFrame's public repository), or the copy your organisation set up | A request for the list of connectors and its signature. Nothing that identifies you |
| You press *Download* or *Update* for a connector | The same place | A request for that connector's file. It is used only if the list's signature and the file's fingerprint match |
| You press *Download* for a voice model (Settings, Preferences, *Typing by voice*) | Hugging Face (`huggingface.co`, the whisper.cpp models of their author), which may pass the download on to its own file servers | A download request. The file is kept only if its fingerprint is the one written in CargoFrame. Nothing you say is ever sent: the model listens on your computer |
| You press *Download* for ffmpeg, or *Install* for a missing app | GitHub (the ffmpeg builds ffmpeg.org links to), or Windows' own package manager `winget` | A download request |

Every request goes through one place in the program (`core/net`): HTTPS only, to the address you set up, with each
redirect checked. The windows themselves cannot reach the internet at all (their content security policy allows no
outside address).

## What stays on your computer

| What | Where | For how long |
|------|-------|--------------|
| Your settings: layouts, shortcuts, connections (addresses and choices), data rules, the services you installed and starred | `%AppData%\CargoFrame` or `~/.config/CargoFrame` | Until you delete them (Settings, Files & backup, or the uninstaller's *delete my data*) |
| Tokens and passwords of your services | Your system's password store (Windows Credential Manager, GNOME Keyring or KDE Wallet), under the name `CargoFrame` | Until you sign out of the service or delete the connection in CargoFrame. Uninstalling leaves them: delete the connections first, or remove the `CargoFrame` entries from the password store |
| Each capture (screenshot, recording, the files copied in) | CargoFrame's local data folder | Deleted once its window is closed |
| A share that failed every retry | A zip in the folder you chose (Settings, Files & backup) | Until you delete it |
| The last choices of each dropdown and tag box (five at most), and of each step of a dropdown's path under the choices before it (the parent used in a project and issue type) | The settings folder | Until you clear them (Settings, Files & backup) |
| The connectors you downloaded, and the list they came from | The local data folder, `packs` | Until you remove them (Connections, New connection, *Remove*; or Settings, Files & backup). They are checked against their signed list again at every start |
| The voice models you downloaded | The local data folder, `voice` | Until you remove them (Settings, Preferences, *Remove*; or Settings, Files & backup) |
| A log of what CargoFrame did | The local data folder: this start's, and the one before it | Replaced at each start. Tokens are never written in it |

## Things that read your screen or keyboard

CargoFrame exists to capture your screen, so it is worth saying exactly when it does:

- **Screenshots and recordings** are taken only when you press one of your shortcuts (or choose it in the tray).
  While it records, a red outline and a red dot show it (where the system allows), and the tray says so.
  *Continuous recording* (off by default) keeps only the last seconds, deleting the rest as it goes.
- **What you hide on a screenshot** (*Hide* in the editor) is pixelated in every copy that leaves the window: the
  picture sent, copied, or kept in a failed share's zip. The capture itself, in the local data folder until the
  window closes, is the original.
- **Keys pressed** (a switch on a Video block, off by default): while that recording runs, CargoFrame looks at which
  keys are down, to show them over the clip. They are kept in memory for that recording only and go nowhere unless
  you send the recording with them drawn on it. Every key shows, passwords too, so leave it off when you type one.
- **Your shortcuts**: to notice your shortcuts, CargoFrame registers them with the system, or for combinations the
  system cannot take, looks at which keys are down (no hook into other programs). It keeps nothing of what is typed,
  and the keys still reach the program in use.
- **What another program hands in** (`cargoframe open`, only for a layout with *Other programs can fill this layout*):
  the values it sets, the files it names (copied into the capture) and a picture used as the screenshot. They are
  kept like the capture, deleted when its window closes, and sent only when you press a button. The log notes how
  many, never what or which.
- **Your microphone** (typing by voice, off by default; 0.9.5): only while the microphone button of a CargoFrame window
  is on, CargoFrame hears the microphone chosen in Preferences (the computer's default unless you pick another), keeps
  in memory what is said until a pause (the background noise taken out first, on the computer), and turns it into text with the model downloaded in Preferences, on your
  computer. The microphone stays open while the button is on, so nothing said between two sentences is lost, and
  closes when the button goes off, when no CargoFrame window is open (it opens again with the next one, the button
  staying on), or after 5 seconds of nothing asking to hear it.
  Turning typing by voice off in Preferences closes it at once and frees the model. The sound is dropped as soon as it is text; it is never
  written to a file, logged or sent. The text goes in the field you clicked, and from there only where you send it.
  The button is one for every CargoFrame window and turns off when you click it again or press Ctrl+Shift+Space.
  A recording whose layout records the microphone (Windows) hears it through CargoFrame too, on this computer, and
  shares it with typing by voice (#204): both hear the same microphone, and turning typing by voice on or off never
  changes what the recording takes. The recording's sound goes only into the clip, as before.
- **The program in focus and its project folder**: when a shortcut is pressed, CargoFrame notes which program is in
  focus and reads, in that program's own folder, only the files your data rules name.
- **The page a browser or an app shows** (Windows): when a layout uses `{app.url}` or `{app.link}`, CargoFrame reads,
  through Windows' accessibility interface (the one screen readers use), the address bar of a browser in focus
  (Chrome, Edge, Firefox, Brave, Opera, Vivaldi), or the address of the web page an app is made of (Discord, Slack
  and other apps built on a web page). For Teams, whose page is the same for every chat, it reads the names the
  window marks as current instead (the chat selected in its list, its headings), to find the chat's link through your
  Teams connection. Only that, only then, and it goes nowhere unless you send a text that holds the link.
- **Debug mode** (off by default) adds CargoFrame's own settings and log to a bug report about CargoFrame itself; it
  is sent only by the button you press, like any other share. Your home folder (which holds your account's name) and
  e-mail addresses are masked in what it attaches (0.9.4).
- **A settings file you export** holds your layouts, data rules and connections' settings, never a token, a password,
  your e-mail address, your handle, a header or an address part that signs you in: it is meant to be handed to a
  colleague, who adds their own.

## Changes to your system

Each one is said where it happens, before it happens:

| Change | Said where |
|--------|-----------|
| Start when you sign in (on by default; Settings, Preferences turns it off) | The installer's page; the end of `install.sh`; Settings, Preferences |
| A Start menu or applications menu entry | The installer's page; `install.sh` |
| Another copy's entry that starts it for everyone on the computer, replaced so this copy starts instead | The installer's page, when there is one; Settings, Preferences (*Stop the older copy*, which asks Windows for permission) |
| On GNOME (Wayland), your shortcuts added to GNOME's keyboard settings, only under names that start with `cargoframe-` | Settings, Shortcuts |
| On sway and Hyprland, your shortcuts bound while CargoFrame runs (their config files are never written) | Settings, Shortcuts |
| On KDE, a one-line script loaded for a moment to ask which window is in focus, then unloaded | Not lasting: nothing stays |
| ffmpeg downloaded into CargoFrame's own folder, or ffmpeg and the Claude app installed with `winget` | The button that does it |

Uninstalling removes the program, its menu and sign-in entries and its GNOME shortcuts, and asks whether to delete
your settings and data too (the ffmpeg it downloaded is part of the data).
Apps installed with `winget` are programs of their own: Windows' *Installed apps* removes them.

## Other software CargoFrame uses

- The windows are drawn by **Microsoft Edge WebView2** on Windows and **WebKitGTK** on Linux. They are part of your
  system, with their own privacy settings. On a Windows that does not have WebView2 yet (Windows 11 always has it),
  the installer downloads it from Microsoft.
- **The services you connect** (Atlassian, GitHub, Google, Slack, Discord, Microsoft, Reddit, X, Bluesky, Meta,
  Anthropic, and the server of a Custom API) receive what you send them, under their own privacy policies.
- **ffmpeg** and **winget** run on your computer; downloading them is a request to GitHub or Microsoft.

## Questions

Ask in the repository's issues, or privately as `.github/SECURITY.md` says. Technical detail: [security](security.md).
This policy changes with the program; the [changelog](changelog.md) says when.

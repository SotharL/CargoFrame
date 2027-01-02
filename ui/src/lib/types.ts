// The settings files, generated from Rust by ts-rs (`cargo test` writes ui/src/lib/generated;
// check.sh and CI fail when the files there differ from what Rust says). Do not copy these here.
import LIMITS from './generated/limits.json';
export type { General } from './generated/General';
export type { Voice } from './generated/Voice';
export type { Notifications } from './generated/Notifications';
export type { Theme as ThemeChoice } from './generated/Theme';
export type { MemoryMode } from './generated/MemoryMode';
export type { Safe } from './generated/Safe';
export type { Video } from './generated/Video';
export type { VideoCapture } from './generated/VideoCapture';
export type { VideoEncoder } from './generated/VideoEncoder';
export type { RecordingSign } from './generated/RecordingSign';
export type { SignCorner } from './generated/SignCorner';
import type { General } from './generated/General';
import type { Notifications } from './generated/Notifications';
import type { Safe } from './generated/Safe';
import type { Video } from './generated/Video';
import type { VideoCapture } from './generated/VideoCapture';
import type { VideoEncoder } from './generated/VideoEncoder';
import type { MemoryMode } from './generated/MemoryMode';
import type { Policy } from './generated/Policy';
export type { Policy };
/** Debug mode's setup: the GitHub connections, and what is made already (app/src/debug.rs). */
export interface DebugSetup {
  /** [id, name] of each GitHub connection. */
  github: [string, string][];
  layout: boolean;
  /** The keys of the shortcut made (empty: the tray menu); null when there is none. */
  shortcut: string | null;
}

/** *Check this PC* (debug mode): each step tried on the computer (app/src/pc_check.rs). */
export interface PcCheckStep {
  id: string;
  name: string;
  outcome: 'ok' | 'warn' | 'fail';
  detail: string;
  ms: number;
}
export interface PcCheck {
  steps: PcCheckStep[];
  /** The report, as kept in the log folder (Markdown). */
  report: string;
  saved: string | null;
}

/** What a CargoFrame window shows, sent in debug mode (lib/debugView.ts, app/src/debug.rs). */
export interface DebugView {
  window: 'settings' | 'capture';
  page?: string;
  tab?: string;
  section?: string;
  focus?: string;
  guide?: string;
  layout_id?: string;
  layout?: string;
  block?: string;
}

/** The language CargoFrame speaks now, and the ones it can. */
export interface LanguageInfo {
  code: string;
  /** The computer's language, as the system says it ('fr-FR'). */
  system: string | null;
  languages: [string, string][];
}

/** A notice can show up inside a recording of the screen, so each kind can be switched off. */

/** One kind of data CargoFrame keeps on this computer. */
export interface DataArea {
  id: string;
  label: string;
  what: string;
  files: number;
  bytes: number;
}

export interface DataReport {
  areas: DataArea[];
  config_dir: string;
  data_dir: string;
}

/** What a clean-up did: `left` files were in use and are still there. */
export interface Cleaned {
  files: number;
  bytes: number;
  left: number;
}

/** One line of the last timings (Settings, General). */
export interface TimingView {
  id: string;
  label: string;
  ms: number;
  budget_ms: number | null;
  /** 'cold' or 'warm' for windows. */
  note: string | null;
}

/** One entry of a searchable drop down (`Combobox`). */
export interface ComboOption {
  value: string;
  label: string;
  /** Shown small, after the label: a group name or the field key. */
  note?: string | null;
  /** A heading the entry is listed under; the list shows it where the heading changes. */
  group?: string | null;
}

/** What the memory setting is doing to one window right now (Settings, General, Performance). */
export interface WindowStatus {
  label: string;
  name: string;
  /** 'open' on screen, 'kept' hidden but alive, 'closed' not there. */
  state: 'open' | 'kept' | 'closed';
}

export interface MemoryStatus {
  mode: MemoryMode;
  windows: WindowStatus[];
}

export interface AppInfo {
  version: string;
  os: 'windows' | 'linux' | 'macos' | 'other';
  config_dir: string;
  data_dir: string;
  /** False when a Linux desktop has no tray host (for example GNOME without the extension). */
  tray_available: boolean;
  /** The services this build has, less those the organisation's policy leaves out. */
  connectors: ServiceKind[];
  /** What the organisation decided for everyone (`policy.json` in its managed folder). */
  policy?: Policy;
}

// ----- layouts (mirror core/layout) -----

export interface Rect {
  x: number;
  y: number;
  w: number;
  h: number;
}

/** What a value does to an issue that is there already (mirrors core/layout UpdateMode). */
export type UpdateMode = 'replace' | 'append' | 'append_line' | 'add' | 'increment' | 'skip' | 'if_empty';

export interface InfoMapping {
  field: string;
  source: { kind: 'block' | 'rule' | 'fixed'; value: string };
  /** Only for a field of a connection that updates issues; none: replace. */
  update?: UpdateMode;
}

export type DropdownSource =
  | { type: 'web_api'; connection_id: string; options_id: string }
  | { type: 'claude_chats' };

/** One app CargoFrame can use, and whether it is on this computer (mirrors app/src/setup.rs). */
export interface SetupItem {
  id: string;
  name: string;
  /** What does not work without it. */
  what_for: string;
  status: 'ok' | 'missing' | 'unknown';
  /** Where it was found, or what is wrong. */
  detail: string;
  /** A button on this line: open the Windows sound settings. */
  action: 'sound_settings' | null;
}

/** What the one button on the Setup page does. */
export type SetupInstall =
  | { type: 'none' }
  | { type: 'run'; label: string }
  | { type: 'copy'; command: string }
  | { type: 'manual'; text: string }
  | { type: 'running' }
  | { type: 'failed'; message: string };

export interface SetupReport {
  os: 'windows' | 'linux' | 'other';
  items: SetupItem[];
  /** How many are missing: the number on the Setup tab. */
  missing: number;
  install: SetupInstall;
}

/** What a video block records: the whole screen, or the window that has the focus when it starts. */
export type VideoSubject = 'screen' | 'focused_window';

/** Where one sound comes from: off, the system's own choice, or one device by name. */
export type AudioChoice = 'off' | 'default' | { device: string };

/** Whose sound "the sound of the computer" is: everything it plays, or the program in focus. */
export type DesktopSound = 'everything' | 'focused_program';

/** The sounds in a recording: what the computer plays, and what a microphone hears. */
export interface VideoAudio {
  desktop: AudioChoice;
  /** With the system's own choice for `desktop`. Left out, it is everything. */
  desktop_from?: DesktopSound;
  microphone: AudioChoice;
}

/** What a new video block records: the screen, with the computer's sound and no microphone. */
export const DEFAULT_VIDEO_AUDIO: VideoAudio = { desktop: 'default', microphone: 'off' };

/** A sound device the person can pick (mirrors app/src/audio.rs). */
export interface AudioDevice {
  /** What is stored in the layout and given to ffmpeg. */
  name: string;
  label: string;
  default: boolean;
}

/** The sound devices of this computer, by what they carry. */
export interface AudioDevices {
  os: 'windows' | 'linux' | 'other';
  /** Carry what the computer plays. */
  desktop: AudioDevice[];
  /** Carry what a microphone hears. */
  microphone: AudioDevice[];
  /** ffmpeg answered. */
  listed: boolean;
  /** What the person should know about their choices. */
  note: string | null;
}

/** A tool of the window to change a screenshot or a recording, which a layout can turn off
 *  (`EditTool` in core/layout). */
export type EditTool =
  | 'select' | 'crop' | 'pen' | 'rect' | 'ellipse' | 'arrow' | 'text'
  | 'hide' | 'read' | 'keys' | 'clock' | 'follow' | 'screenshot';

export type BlockContent =
  | { type: 'screenshot'; tools_off?: EditTool[] }
  | { type: 'video'; subject?: VideoSubject; audio?: VideoAudio; screenshot_at_end?: boolean; keys?: boolean; clock?: boolean; tools_off?: EditTool[] }
  | {
      type: 'text';
      title: string;
      placement: 'above' | 'inside';
      role: 'plain' | 'prompt' | 'zip_name' | 'screenshot_name' | 'recording_name';
      default_text: string;
      /** Formatting buttons above a plain text box, for the services that can show them. Absent: on. */
      formatting?: boolean;
      /** The box is one line high, whatever the size of the block. */
      one_line?: boolean;
    }
  | {
      type: 'sharing_button';
      label: string;
      connection_id: string | null;
      prompt_block_id: string | null;
      mappings: InfoMapping[];
      on_success: 'close_window' | 'keep_open';
      /** What goes with the text. Absent while it is the default (picture, files attached). */
      send?: SendRules;      /** Blocks that must be filled before the button shares (ids). Absent: none. */
      required?: string[];
      /** A connection that updates issues also votes / reacts 👍 on the one picked. */
      react?: boolean;
      /** Open what was made (the ticket, the post) once it is sent (#137). */
      open_link?: boolean;
      /** The other places the same press sends to, each with its own connection and fields (#134). */
      also?: Destination[];
    }
  | {
      type: 'dropdown';
      title: string;
      source: DropdownSource;
      /** Keep the last five choices at the top and start on the last used. Absent: on. */
      remember?: boolean;
      /** May stay empty, or hold something typed or pasted that is not in the list. */
      optional?: boolean;
      /** A text block whose words narrow the list while it is shown. */
      narrow_by?: string | null;
      /** After the choice, go on to what is inside it, step by step (the threads of a channel;
       *  a project's issue types, then the parents, #136). */
      deeper?: Deeper[];
      /** The choice it starts on, picked from its list in the builder (#122). */
      starts_on?: { value: string; label: string } | null;
      /** Which of the narrower lists the service offers it lists (Jira's parents: only yours, #140). */
      scope?: string | null;
      /** The steps of its path one under the other; else side by side on one line (#145). */
      stacked?: boolean;
    }
  | { type: 'files'; title: string; include: string[]; preselect: string[]; look_in: LookIn }
  | {
      type: 'tags';
      title: string;
      /** The tags it starts with; each may use {{variables}} and is left out when they are not found. */
      tags: string[];
      /** Offer the last five tags used. Absent: on. */
      remember?: boolean;
      /** Suggest a list of the service while typing (Jira's labels). */
      suggest?: { connection_id: string; options_id: string } | null;
    }
  | {
      type: 'log_view';
      title: string;
      /** The filter it starts with. */
      filter?: string;
      /** The times written in the files are UTC (Unreal Engine's logs, by default). */
      utc?: boolean;
      /** Start on the lines written during the recording (or around the capture). */
      during?: boolean;
      /** How the lines write their time, when no data rule says it for the file shown. */
      time_format?: string;
    }
  | {
      type: 'tabs';
      /** 2 to 5 tabs, in order; each lists the ids of the blocks it holds (inside the tabs' area). */
      tabs: Tab[];
      /** The side the names are on. Absent: the top. */
      side?: TabSide;
    };

/** One tab of a Tabs block: its name and the blocks it holds. */
export interface Tab {
  name: string;
  blocks?: string[];
  /** Locked in the builder: its blocks are not moved, resized or removed, and none is dropped in. */
  locked?: boolean;
}
export type TabSide = 'top' | 'right' | 'bottom' | 'left';

/** The most tags a Tags block holds, and the longest a tag may be (core/layout, generated). */
export const MAX_TAGS = LIMITS.max_tags;
export const MAX_TAG_CHARS = LIMITS.max_tag_chars;

/** A step of a path after the first: a list of what is inside the choices before, and the field it fills. */
export interface Deeper {
  list: string;
  field: string;
  /** Which of the narrower lists the service offers it lists (#140). */
  scope?: string | null;
}

/** What happens to the ticked files: sent as files, written into the message, or left out. */
export type FilesHow = 'attach' | 'inline' | 'none';

export interface SendRules {
  screenshot: boolean;
  files: FilesHow;
  /** With `files` set to `inline`: the most text, in kilobytes, written into the message. */
  inline_limit_kb: number;
}

export const DEFAULT_SEND_RULES: SendRules = { screenshot: true, files: 'attach', inline_limit_kb: 64 };
export const MAX_INLINE_KB = 512;

/** A folder a Files block can look in, found from the program that had focus. */
export type LookFolder = 'project' | 'program' | 'above_1' | 'above_2' | 'above_3';

export interface LookIn {
  /** Empty means the project folder. */
  folders: LookFolder[];
  /** A folder inside each of the folders above, such as logs; empty for the folder itself. */
  subfolder: string;
}

/** One folder a Files block looked in, and how many files it offered. */
export interface PlaceFound {
  label: string;
  folder: string;
  exists: boolean;
  found: number;
}

/** What a Files block would find, for the builder's live count. */
export interface FilesPreview {
  program: string | null;
  places: PlaceFound[];
  missing: string[];
  total: number;
  ticked: number;
  truncated: boolean;
  problem: string | null;
}

/** Shown, filled in and sent only while the dropdown `block` holds one of `any_of` (a
 *  Components box per Jira project). Its own choice, for a path the first step: the project. */
export type ShownWhen = { block: string; any_of: string[] };

export type Block = { id: string; rect: Rect; shown_when?: ShownWhen | null } & BlockContent;

export interface Layout {
  id: string;
  name: string;
  blocks: Block[];
  /** Other programs may fill its text boxes and dropdowns (`cargoframe open`). Off when absent. */
  accepts_input?: boolean;
  /** Columns in its grid: 12 when absent, up to 24 for a wider window. */
  columns?: number;
}

// ----- the CargoFrame window's data (mirror core/window::view) -----

export type Severity = 'error' | 'warning' | 'debug';

export interface IssueView {
  block_id: string | null;
  severity: Severity;
  code: string;
  message: string;
}

/** What a log viewer shows of a file (app/src/session.rs LogText). */
export interface LogText {
  text: string;
  /** Only the end is shown: the file is larger than the viewer reads. */
  cut: boolean;
  size: number;
}

export interface FileEntry {
  path: string;
  size: number;
  selected: boolean;
}

export interface FilesState {
  entries: FileEntry[];
  truncated: boolean;
  problem: string | null;
  /** What each folder looked in held; the window says where files came from when there are several. */
  places: PlaceFound[];
}

export interface DropdownOption {
  value: string;
  label: string;
  group: string | null;
  /** Where the choice lives, for a list the window narrows step by step: the server... */
  server?: string | null;
  /** ...and, inside it, the category (or the channel a thread is in). */
  category?: string | null;
}

export interface DropdownState {
  /** `waiting`: the window's own, for a list that comes after a choice not made yet (#82). */
  status: 'ready' | 'loading' | 'needs_connection' | 'waiting';
  options: DropdownOption[];
  selected: string | null;
  message: string | null;
  /** The service searches the list for what is typed (people, teams): asked again as one types. */
  search?: boolean;
  /** The blocks to fill first (Jira's issue types: the project), the first giving the list's value. */
  after?: string[];
  /** Blocks whose values narrow the list without making it wait (Jira's similar open tickets):
   *  asked along as `@field=value,value;field=value`, and again when they change. */
  filters?: { field: string; block: string }[];
  /** The steps of the path after the first choice, as the service names them (#136). */
  steps?: StepView[];
  /** It may be left empty, this entry first ("No parent"; "None" for a block the layout makes
   *  optional); it then starts empty unless the builder set a choice (#140). */
  none?: string | null;
  /** What is typed or pasted is kept when it is not in the list (a thread's link, a key). */
  free?: boolean;
}

/** A step of a dropdown's path, as the window shows it. */
export interface StepView {
  /** What it is called ("Issue type", "Thread or post"). */
  label: string;
  /** The entry that chooses nothing ("No parent"); null: one must be chosen. */
  none: string | null;
  /** Something not listed may be typed or pasted (a thread's link, an issue key). */
  free: boolean;
}

/** What the window knows of the recording of a video capture. */
export interface VideoClipInfo {
  width: number;
  height: number;
  duration_ms: number;
  /** The part the window starts cropped to: the window in focus, in a continuous recording. */
  crop?: { x: number; y: number; w: number; h: number } | null;
  bytes: number;
  /** The recording has a sound track; without one the player shows no volume. */
  audio: boolean;
  /** With `crop`: where its corner goes as the recorded window was moved (it slides between them). */
  follow?: ClipPlace[];
  /** The keys pressed, each line with when it shows (the Video block asks for them). */
  keys?: KeyLine[];
  /** When the clip starts on this computer's clock (ms since 1970): the time shown over it, and
   *  the lines a log viewer keeps for "during the recording". */
  started_at_ms?: number;
}

/** Where a following crop's corner is at a moment, in the recording's pixels. */
export interface ClipPlace {
  at_ms: number;
  x: number;
  y: number;
}

/** A line of keys shown over a recording ("Ctrl+S", "hello ⏎"), on its timeline. */
export interface KeyLine {
  from_ms: number;
  to_ms: number;
  text: string;
}

export interface SessionView {
  session_id: number;
  trigger_id: string;
  trigger_name: string;
  layout: Layout | null;
  layout_problem: string | null;
  subject: 'window' | 'display' | 'all_displays';
  notes: string[];
  app: { title: string; exe_path: string | null; exe_name: string | null } | null;
  project: { folder: string; name: string; how: string } | null;
  image: { width: number; height: number };
  /** The recording, for a capture made by a video trigger; absent for a screenshot. */
  video?: VideoClipInfo | null;
  variables: Record<string, string>;
  texts: Record<string, { value: string }>;
  /** The tags each Tags block starts with (`over`: left out over the limit). */
  /** `search`: the service searches its list as typed; `after`: the blocks it is asked with. */
  tags?: Record<string, { tags: string[]; over: number; search?: boolean; after?: string[] }>;
  files: Record<string, FilesState>;
  dropdowns: Record<string, DropdownState>;
  issues: IssueView[];
  sharing: Record<string, SharingView>;
  /** When the capture was made (ms since 1970): a log viewer can keep the lines written around then. */
  captured_at_ms?: number;
  /** How the lines of the files the data rules found write their time. */
  log_times?: { file: string; format: string; rule: string }[];
}

// ----- configuration items edited in Settings (mirror core/config, core/rules) -----

export type ItemKind = 'trigger' | 'layout' | 'rule' | 'infotype' | 'connection';

/** A ready-made layout to start from. `service` is the kind of connection it is built for. */
export interface LayoutTemplate {
  key: string;
  name: string;
  description: string;
  /** `null`: the one that saves locally and needs no connection. */
  service: ServiceKind | null;
}

// ----- export and import of settings -----

/** The groups a settings file holds. A connection goes without its token or sign-in; shortcuts
 *  and secrets are never among them. */
export type TransferGroup = 'layouts' | 'rules' | 'infotypes' | 'connections';

export interface ExportSelection {
  group: TransferGroup;
  ids: string[];
}

export interface ImportPreviewItem {
  group: TransferGroup;
  id: string;
  name: string;
  /** An item with this id is already here. */
  exists: boolean;
  existing_name: string | null;
  /** Why it cannot be imported, when it cannot. */
  error: string | null;
  notes: string[];
  /** Whether it can be brought in next to the one that is here (not for data rules). */
  can_copy: boolean;
}

export interface ImportPreview {
  file_name: string;
  items: ImportPreviewItem[];
}

export type ImportAction = 'skip' | 'replace' | 'copy';

export interface ImportPick {
  group: TransferGroup;
  id: string;
  action: ImportAction;
}

export interface ImportReport {
  imported: { group: TransferGroup; id: string; name: string; copy: boolean }[];
  skipped: number;
  failed: string[];
}

export interface ItemEntry<T> {
  id: string;
  item: T;
  /** Set by the organisation (its managed folder): shown with a lock, never changed here. */
  managed?: boolean;
}

export interface ItemList<T> {
  items: ItemEntry<T>[];
  /** Files that could not be read; left untouched on disk. */
  problems: string[];
}

/** A screenshot, or a video (the first press starts recording, the next one stops). */

export type CaptureMode = 'active_window' | 'display' | 'all_displays';

export interface Trigger {
  name: string;
  enabled: boolean;
  /** Canonical, e.g. `Ctrl+Shift+F9`. Empty means "tray menu only". */
  shortcut: string;
  capture: CaptureMode;
  layout_id: string | null;
}

/** Where shortcuts live: CargoFrame itself (Windows, X11), or a Wayland desktop. */
export type ShortcutRoute = 'system' | 'gnome' | 'sway' | 'hyprland' | 'portal' | 'manual';

export interface ShortcutStatus {
  route: ShortcutRoute | null;
  /** One sentence about how shortcuts work on this desktop. */
  note: string | null;
  /** Per trigger id: why its shortcut does not work. */
  errors: Record<string, string>;
  /** Per trigger id, on Wayland: the command a desktop shortcut runs. */
  commands: Record<string, string>;
}

/** When several files match a data rule's file: the newest, or all of them. */
export type RuleSeveral = 'newest' | 'all';
/** Which of the places a value is found: the first, the last, or all of them joined. */
export type RuleWhich = 'first' | 'last' | 'all';

/** How a value is found in a file. Mirror of `Find` in core/rules. */
export type RuleFind =
  /** Chosen by selecting it in a file: in the lines with `lines_with` (every line when empty),
   *  right after it or from the start of the line, up to `stop` (the end of the line when none).
   *  `settings/data/pick.ts` runs it in the window. */
  | { type: 'pick'; lines_with: string; from_line_start?: boolean; stop?: string | null; then?: RuleNext[] }
  /** Made from other values: the first choice that fits gives the value (core/rules/src/combine.rs). */
  | { type: 'combine'; choices: RuleChoice[] }
  /** Found a way CargoFrame dropped in 0.9.0 (made before 0.5.0): selected again to work. */
  | { type: 'retired'; was: string };

/** A further part of a picked value, found after the part before it and joined to it with
 *  `joined_by` (0.7.2). Mirror of `Next` in core/rules. */
export interface RuleNext {
  joined_by: string;
  lines_with: string;
  from_line_start?: boolean;
  stop?: string | null;
}

/** When several files have the same value: the newest file's, or every different value. */
export type RuleAcross = 'newest' | 'all';

/** One value a data rule reads, used in text as `{<key>}` (or `{{rule.<key>}}`). */
export type RuleCondTest = 'found' | 'missing' | 'is' | 'is_not' | 'contains';
/** "{{rule.shelf}} is found": `value` is a variable's name. */
export interface RuleCond {
  value: string;
  test: RuleCondTest;
  text?: string;
}
/** One way to make a combined value: with no condition, it fits when every value it names is found. */
export interface RuleChoice {
  when?: RuleCond[];
  text: string;
}

export interface RuleValue {
  key: string;
  name: string;
  find: RuleFind;
  which: RuleWhich;
  fallback: string | null;
  /** Absent: the newest file. Every step of the same key says the same. */
  across?: RuleAcross;
}

/** What the saved values give in the last capture's folder (`preview_values`). */
export interface ValuesPreview {
  folder: string | null;
  /** By name: `rule.gpu`, `app.exe`… */
  values: Record<string, string>;
  /** The file each value read from files came from, by key. */
  sources: Record<string, string>;
  /** Why a value read from files has none, by key. */
  problems: Record<string, string>;
}

/** A file of the last capture to pick a value in. */
export interface SampleFile {
  path: string;
  size: number;
  modified_ms: number;
}

export interface SampleFiles {
  /** The last capture's project folder; the paths are inside it. */
  folder: string | null;
  files: SampleFile[];
}

export interface SampleText {
  text: string;
  /** Only the end of the file is here: it is large. */
  cut: boolean;
  size: number;
  modified_ms: number;
}

/** Data from a file: if the file is found, read these values, and maybe add it to the files. */
export interface Rule {
  name: string;
  /** The file's name or part of it (found in any folder), or a path with patterns. */
  file: string;
  several?: RuleSeveral;
  add_to_files?: boolean;
  values?: RuleValue[];
  /** How the lines of the file write their time (`[YYYY-MM-DD HH:mm:ss]`), for the log viewers. */
  log_time?: string;
  max_bytes: number;
}

export interface RuleValueTest {
  key: string;
  value: string | null;
  problem: string | null;
  used_fallback: boolean;
}

export interface RuleTest {
  folder: string | null;
  value: string | null;
  problem: string | null;
  /** The file the rule reads in the folder (the newest when several match), and the start of it. */
  file: string | null;
  excerpt: string | null;
  /** Every file the name matches, the newest first. */
  files?: string[];
  values?: RuleValueTest[];
}

export type InfoKind = 'text' | 'choice' | 'multi_choice' | 'number' | 'flag';

export type InfoOptions =
  | { type: 'none' }
  | { type: 'fixed'; options: { value: string; label: string }[] }
  | { type: 'api'; options_id: string };

/** What a fill step looks at (mirror core/config/src/infotype.rs). */
export type FillTest = 'found' | 'missing' | 'is' | 'is_not' | 'contains';
/** "If {{rule.gpu}} is found": `subject` is a variable's name, or '' for the field's own value. */
export interface FillWhen {
  subject: string;
  test: FillTest;
  text: string;
}
export interface FillAction {
  do: 'add' | 'set';
  text: string;
}
export interface FillStep {
  when?: FillWhen | null;
  then: FillAction[];
}

/** A field fill: one field of a service and the steps that fill it (Layouts → Fill fields). */
export interface InfoType {
  name: string;
  connection_id: string;
  field: string;
  kind: InfoKind;
  options: InfoOptions;
  required: boolean;
  steps?: FillStep[];
  /** The layouts it fills the field in; empty: all of them. */
  layouts?: string[];
}


// ----- video (mirror core/config Video and app/src/video/) -----



/** The corner of the recorded area the blinking dot is in. */

export interface VideoTools {
  found: boolean;
  ffmpeg: string | null;
  version: string | null;
  /** Encoders this ffmpeg lists. Listed does not mean this PC can use it. */
  encoders: VideoEncoder[];
  captures: VideoCapture[];
  auto_capture: VideoCapture | null;
  auto_encoder: VideoEncoder | null;
  os: 'windows' | 'linux' | 'other';
  problem: string | null;
}

export interface VideoTrial {
  ok: boolean;
  message: string;
  capture: VideoCapture | null;
  encoder: VideoEncoder | null;
  width: number;
  height: number;
  clip_ms: number;
  clip_bytes: number;
  took_ms: number;
  clip: string | null;
}

export interface VariableInfo {
  name: string;
  description: string;
  /** What it is on this computer now (the system values). */
  value?: string;
}

// ----- connections and sharing (mirror core/connectors and app/src/share/) -----

export type ServiceKind =
  | 'jira' | 'google' | 'reddit' | 'claude' | 'slack' | 'discord' | 'teams' | 'custom' | 'x' | 'bluesky' | 'instagram' | 'github' | 'notion' | 'pack';
/** `not_in_build`: a service this copy of CargoFrame was built without. `not_installed`: a
 *  downloaded connector that is not on this computer. */
export type ConnectionState = 'connected' | 'disconnected' | 'expired' | 'disabled' | 'not_in_build' | 'not_allowed' | 'not_installed';

export interface Pair {
  name: string;
  value: string;
}

export type CustomAuth =
  | { type: 'none' }
  | { type: 'bearer' }
  | { type: 'header'; name: string }
  | { type: 'basic'; user: string }
  | { type: 'query'; param: string }
  /** OAuth 2.0: the person signs in in the browser with the company's identity provider (PKCE). */
  | { type: 'oauth2'; auth_url: string; token_url: string; client_id: string; scopes: string; redirect_port: number }
  /** OAuth 2.0 client credentials: a service account, nobody signs in. */
  | { type: 'client_credentials'; token_url: string; client_id: string; scopes: string };

export type CustomBody =
  | { type: 'none' }
  | { type: 'json'; template: string }
  | { type: 'form'; fields: Pair[] }
  | { type: 'multipart'; fields: Pair[]; image_field: string; files_field: string };

export interface CustomList {
  id: string;
  label: string;
  path: string;
  items_path: string;
  value_path: string;
  label_path: string;
}

interface ConnectionCommon {
  name: string;
  enabled: boolean;
}

export type Connection = ConnectionCommon &
  (
    | {
        kind: 'jira';
        site_url: string;
        /** `oauth`: Data Center's OAuth 2.0, through an incoming application link. */
        auth: 'api_token' | 'pat' | 'oauth';
        email: string;
        /** OAuth: the Client ID of the incoming link. */
        client_id: string;
        /** OAuth: the port of the redirect URL registered in the link. */
        redirect_port: number;
      }
    | { kind: 'google'; client_id: string; sheets: boolean; full_drive: boolean }
    | { kind: 'reddit'; client_id: string; redirect_port: number }
    | { kind: 'claude'; open_with: 'auto' | 'app' | 'browser'; send_automatically: boolean; extra_wait_seconds: number }
    | { kind: 'slack' }
    | {
        kind: 'discord';
        /** `bot` is what connections saved before webhooks were. */
        mode: 'webhook' | 'bot';
        shown_as: string;
        hooks: { slot: number; name: string; server: string }[];
      }
    | { kind: 'teams'; client_id: string; tenant: string }
    | { kind: 'x'; client_id: string; redirect_port: number }
    | { kind: 'bluesky'; handle: string; service: string }
    | { kind: 'github'; repository: string; api_url: string; files: 'branch' | 'none'; branch: string }
    | { kind: 'instagram'; upload_url: string; public_url: string; host_header: string }
    | { kind: 'notion'; database: string; api_url: string }
    | {
        kind: 'custom';
        base_url: string;
        auth: CustomAuth;
        send: { method: 'POST' | 'PUT' | 'PATCH'; path: string; headers: Pair[]; body: CustomBody };
        lists: CustomList[];
        test_path: string;
        result_url_path: string;
      }
    /** A downloaded connector: which one, and the values of its settings. */
    | { kind: 'pack'; pack: string; values: Record<string, string> }
  );

export interface FieldSpec {
  key: string;
  label: string;
  hint: string;
  list: string | null;
  /** The service refuses a share without it. */
  required: boolean;
  /** Not needed when this other field has a value. */
  unless: string | null;
}

export interface ListSpec {
  id: string;
  label: string;
  /** The list needs a value after a colon, for example a project key. */
  param: string | null;
  /** What can be chosen inside each choice (the threads of a channel). */
  inside?: { list: string; field: string; label: string } | null;
  /** The service searches it for what is typed (people, teams) rather than sending it whole. */
  search?: boolean;
  /** The list the value after the colon is picked from (Jira's fields, its projects). */
  param_from?: string;
  /** It may be left empty, this entry first ("No parent"). */
  none?: string;
  /** What is typed or pasted is kept (a thread's link, an issue key). */
  free?: boolean;
  /** The narrower lists a layout can ask for: [id, what it is called] (#140). */
  scopes?: [string, string][];
  /** Only there to pick another list's value (Jira's fields): never what a block lists. */
  helper?: boolean;
}

export interface Describe {
  fields: FieldSpec[];
  lists: ListSpec[];
  summary: string;
}

export type Support = 'yes' | 'limited' | 'no';

export interface Capability {
  support: Support;
  /** One line: how it is used, or why it cannot be. */
  note: string;
}

/** What a destination can take: the one table behind the builder, the window and the share. */
export interface Capabilities {
  text: Capability;
  dropdown: Capability;
  screenshot: Capability;
  video: Capability;
  files: Capability;
  link: Capability;
}

/** How a block takes part in a share. */
export type Role =
  | { role: 'screenshot' }
  | { role: 'video' }
  | { role: 'files' }
  | { role: 'prompt' }
  | { role: 'zip_name' }
  | { role: 'file_name' }
  | { role: 'field'; field: string };

export type Verdict =
  | ({ state: 'sent' } & Role)
  | { state: 'cannot_send'; why: string }
  | { state: 'switched_off' }
  | { state: 'not_used' };

export type BlockReach = {
  block_id: string;
  /** The button cannot do its job without this block: its box stays ticked. */
  required?: boolean;
} & Verdict;

/** What one sharing button does with every other block of the layout. */
export interface Reach {
  capabilities: Capabilities;
  blocks: BlockReach[];
}

export interface ConnectionView {
  id: string;
  name: string;
  kind: ServiceKind;
  kind_label: string;
  enabled: boolean;
  state: ConnectionState;
  /** Set by the organisation: its settings cannot be changed here (its sign-in is still the person's). */
  managed?: boolean;
  /** Which of the secrets the person types are stored (never their values). */
  secrets: { name: string; stored: boolean }[];
  describe: Describe;
  /** What a button to this connection can send. */
  capabilities: Capabilities;
  /** `jira`, or `pack:gitlab` for a downloaded connector: what templates are matched with. */
  service?: string;
  /** The downloaded connector it uses. */
  pack?: string | null;
}

export interface ConnectionsView {
  items: ConnectionView[];
  problems: string[];
  /** Set when the operating system's credential store cannot be used. */
  store_problem: string | null;
  /** The downloaded connectors on this computer. */
  packs?: PackView[];
}

/** A setting of a downloaded connector, shown on its card. */
export interface PackSetting {
  key: string;
  label: string;
  hint: string;
  kind: 'text' | 'url' | 'number' | 'choice' | 'connection';
  default: string;
  placeholder: string;
  required: boolean;
  options: { value: string; label: string }[];
  /** For `connection`: the kind of connection to pick (`jira`). */
  of: string;
  /** Shown only with these ways of signing in. */
  with_auth: string[];
}

export interface PackAuth {
  id: string;
  label: string;
  hint: string;
  kind: 'token' | 'oauth2' | 'borrow' | 'none';
  help_url: string;
  /** The secret the person types (`token`, `host_key`). */
  secret: string;
  secret_label: string;
  /** A client secret may be typed too (OAuth with the person's own app). */
  client_secret: boolean;
}

export interface PackGuideStep {
  title: string;
  text: string;
  link: string;
  /** A setting's key, `secret`, `sign_in` or `test`. */
  target: string;
}

/** A downloaded connector on this computer. */
export interface PackView {
  id: string;
  name: string;
  version: string;
  category: string;
  summary: string;
  /** An SVG picture, shown as an image. */
  icon: string;
  website: string;
  /** False for one loaded by hand in debug mode. */
  signed: boolean;
  /** Put into this build (`CF_PACKS`): it comes with this copy and is not uninstalled. */
  bundled: boolean;
  settings: PackSetting[];
  auth: PackAuth[];
  guide: PackGuideStep[];
  allowed: boolean;
}

/** A connector of the catalog, on the New connection tab. */
export interface CatalogItem {
  id: string;
  name: string;
  version: string;
  category: string;
  summary: string;
  icon: string;
  website: string;
  state: 'available' | 'installed' | 'update' | 'needs_newer' | 'not_allowed';
  installed_version: string | null;
}

export interface CatalogView {
  items: CatalogItem[];
  /** A catalog was downloaded (now or before). */
  fetched: boolean;
  problem: string | null;
  /** The organisation turned downloads off. */
  disabled: boolean;
}

export interface ChatView {
  id: string;
  title: string;
  pinned: boolean;
}

/** What a failed list request carries. */
export interface OptionsError {
  message: string;
  reconnect: boolean;
}

/** What a sharing button does and whether it can right now. */
export interface SharingView {
  enabled: boolean;
  reasons: string[];
  /** `save_locally` when the button has no active connection. */
  mode: 'send' | 'save_locally';
  /** What pressing it does, when that is not obvious. */
  note: string | null;
  /** The kind of destination (`jira`, `claude`...), which gives the button its colour. Null when it saves a zip here. */
  kind: ServiceKind | null;
  /** What this button does with each other block, and what its destination can take. */
  reach: Reach | null;
  /** The fields its service refuses to share without. */
  needs: FieldNeed[];
}

/** A field a service refuses to share without (Slack's channel, Reddit's subreddit). */
export interface FieldNeed {
  field: string;
  label: string;
  /** Not needed when this other field has a value (a thread link says its channel). */
  unless: string | null;
}

export interface SavedCopy {
  place: 'safe_folder' | 'picked_folder' | 'kept_locally' | 'not_saved';
  path: string;
  note: string | null;
}

export type ShareResult =
  | {
      status: 'sent';
      summary: string;
      url: string | null;
      notes: string[];
      close: boolean;
      /** A place the share made that the service cannot list: offered first next time. */
      place?: DropdownOption | null;
    }
  | { status: 'saved_locally'; path: string; notes: string[]; close: boolean }
  | { status: 'blocked'; reasons: string[] }
  | {
      status: 'failed';
      label: string;
      message: string;
      reconnect: boolean;
      attempts: number;
      saved: SavedCopy | null;
    };

/** Another place a sharing button sends to (#134). In the window's layout it is a button of its
 *  own, `<button id>#1`, `#2`…, in the button's box. */
export interface Destination {
  connection_id: string | null;
  mappings: InfoMapping[];
  react?: boolean;
}

/** Everything a sharing button sends, apart from the picture itself. */
export interface ShareRequest {
  session_id: number;
  trigger_id: string;
  button_id: string;
  /** The button's destination as the layout names it (the backend reads it from the layout). */
  connection_id: string | null;
  /** The Prompt text block bound to the button, with what the person typed. */
  prompt: string | null;
  texts: Record<string, string>;
  dropdowns: Record<string, string | null>;
  /** For a dropdown that goes deeper: the choice of each step after the first, in order (empty
   *  is none: a new post, no parent). */
  deeper?: Record<string, string[]>;
  /** The tags of each Tags block. */
  tags?: Record<string, string[]>;
  files: Record<string, string[]>;
  /** True when the person changed the picture (the edited PNG is uploaded first). */
  image_edited: boolean;
  /** A recording with a screenshot block: the block holds a picture taken from it (uploaded first). */
  still?: boolean;
  /** For a recording: what was cut or cropped. Left out (or `null`) sends it as it is. */
  clip_edit?: ClipEdit | null;
  /**
   * The blocks whose boxes are ticked for this button. Left out (or `null`) sends what the layout
   * says; a list sends exactly those blocks.
   */
  send_blocks?: string[] | null;
  /** The window found nowhere to post (an empty list): keep a zip here instead of sending. */
  save_here?: boolean;
}

/**
 * What the person did to a recording: kept from `start_ms` to `end_ms` (`null` is the end of the
 * recording), and perhaps cropped to an area, in the recording's own pixels.
 */
export interface ClipEdit {
  start_ms: number;
  end_ms: number | null;
  crop?: { x: number; y: number; w: number; h: number } | null;
  /** A mark was drawn: the window uploads it just before the share. */
  mark?: boolean;
  /** The crop follows the recorded window as it was moved. */
  follow?: boolean;
  /** Show the keys pressed, their top-left corner here on the sent picture (the window uploads them). */
  keys?: { x: number; y: number } | null;
  /** Show the time of each moment, the same way. */
  clock?: { x: number; y: number } | null;
}

// ----- updates (Settings, General) -----

/** Where an update is. */
export type UpdatePhase =
  | { state: 'idle' }
  | { state: 'checking' }
  | { state: 'downloading'; done: number; total: number | null }
  | { state: 'verifying' }
  | { state: 'installing' }
  | {
      state: 'failed';
      message: string;
      /** The verified installer, kept so it can be run by hand. */
      installer: string | null;
      needs_token: boolean;
    };

/** The outcome of the last check. */
export type UpdateLast =
  | { state: 'up_to_date'; latest: string }
  | {
      state: 'available';
      version: string;
      notes: string;
      page: string;
      installer: string;
      size: number;
      published: string | null;
    }
  | { state: 'failed'; message: string; needs_token: boolean };

/** Getting ffmpeg into CargoFrame's own folder (System page). */
export type FfmpegPhase =
  | { state: 'idle' }
  | { state: 'checking' }
  | { state: 'offered'; version: string; size: number }
  | { state: 'current'; version: string }
  | { state: 'downloading'; done: number; total: number | null }
  | { state: 'unpacking' }
  | { state: 'done'; version: string }
  | { state: 'failed'; message: string };

/** One voice model as Preferences shows it (app/src/voice.rs, VoiceModel; 0.9.5, #182). */
export interface VoiceModel {
  /** `tiny`, `base`, `small`. */
  id: string;
  /** Fast, Balanced, Accurate, in the person's language (#191). */
  name: string;
  /** What it is good for, in the person's language. */
  label: string;
  /** About how big the download is. */
  bytes: number;
  installed: boolean;
  /** Bytes downloaded so far and the whole, while it downloads. */
  downloading: [number, number] | null;
  /** Why the last download did not finish. */
  problem: string | null;
}

/** The microphone button of every CargoFrame window (app/src/voice.rs, VoiceOn; #201). */
export interface VoiceOn {
  on: boolean;
  /** Why it went off by itself. */
  problem: string | null;
}

export interface UpdateView {
  current: string;
  repository: string;
  /** There is an installer for this kind of computer. */
  supported: boolean;
  /** A GitHub token is stored. The token itself is never sent to the window. */
  token_set: boolean;
  /** The password store could not be read, so a token cannot be kept or used. */
  token_problem: string | null;
  last: UpdateLast | null;
  phase: UpdatePhase;
}

/** Text read in part of a screenshot (core/ocr): each line with its place, in that part's pixels. */
export interface TextReading {
  text: string;
  lines: { text: string; x: number; y: number; w: number; h: number }[];
  reader: string;
  attempt: number;
}

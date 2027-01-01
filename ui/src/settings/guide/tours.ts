// The in-app guides. Each step points at one thing on a Settings page, named by its `data-tour`
// attribute in the page's code, and says one short thing about it. To change a guide, change
// this file; to rename a field, change its `data-tour` too. tours.test.ts fails when a step
// points at something that no longer exists, so a guide cannot silently go stale.
import type { PageId } from '../nav';
import { PAGES, type GetLinkSpec } from '../../lib/connectorHelp';
import { msg, translated } from '../../lib/i18n/index.svelte';

export interface Step {
  /** The `data-tour` name of what to point at. */
  target: string;
  /** One short sentence, shown under the box. */
  say: string;
  /** Go to this page first. */
  page?: PageId;
  /** With `page`: the part of it to open (Connections' `new` tab). */
  arg?: string;
  /** Next presses the target itself (the button that opens a form, a Save button). */
  click?: boolean;
  /** A web page the step points to, opened in the browser from the bubble. */
  link?: GetLinkSpec;
  /** What fills the `{names}` of `say`. */
  values?: Record<string, string>;
}

export interface Tour {
  id: string;
  title: string;
  steps: Step[];
  /** The tour of the whole program: it starts by itself after an install or an update. */
  intro?: boolean;
}

/** The longest a step may say, in characters. A guide is a nudge, not a manual. */
export const MAX_SAY = 90;

const SETUP: PageId = 'connections';

/** The same ending for the services that need a sign-in in the browser. */
const signIn = (service: string): Step => ({
  target: 'conn.signin',
  say: msg("Sign in: your browser opens {service}'s own page."),
  values: { service },
});

export const TOURS: Tour[] = translated([
  {
    // where everything is, in the order a capture goes through it, then what can be turned on
    // or off: one look at each page
    id: 'basics',
    intro: true,
    title: msg('Tour of CargoFrame'),
    steps: [
      { target: 'conn.list', page: 'connections', say: msg('Connections: the services your captures go to. Each has its Guide.') },
      { target: 'conn.new', say: msg('New connection: every service CargoFrame can send to, to search.') },
      { target: 'layouts.templates', page: 'layouts', say: msg('Layouts: the window a capture opens. Start from a ready-made one.') },
      { target: 'triggers.add', page: 'triggers', say: msg('Shortcuts: the keys that capture or record, then open a layout.') },
      { target: 'video.sign', page: 'video', say: msg('Recording: the red outline and dot while recording, on or off.') },
      { target: 'data.new', page: 'rules', say: msg('Data parsing: values read in the files of a capture, like a version.') },
      { target: 'prefs.language', page: 'preferences', say: msg('Your language, then the theme and colour, just below.') },
      { target: 'prefs.voice', page: 'preferences', say: msg('Typing by voice: download a model, then speak into any field of the CargoFrame window.') },
      { target: 'prefs.notifications', page: 'preferences', say: msg('Notifications: choose which ones show. They can appear in a recording.') },
      { target: 'files.safe', page: 'files', say: msg('A safe folder: a share that fails is saved there as a zip.') },
      { target: 'files.transfer', page: 'files', say: msg('Export and import: your layouts and values, to back up or move.') },
      { target: 'files.kept', page: 'files', say: msg('What CargoFrame keeps on this computer, where, and a reset.') },
      { target: 'system.apps', page: 'system', say: msg('System: ffmpeg and the other apps CargoFrame uses, installed from here.') },
      { target: 'system.updates', page: 'system', say: msg('Updates: check for a new version, or let CargoFrame look once a day.') },
      { target: 'nav.search', say: msg('Search any setting here (Ctrl+F).') },
      { target: 'nav.guides', say: msg('Guides: this tour again, and how to connect a service.') },
    ],
  },
  {
    // the way in for every service; each connection's own Guide button walks through the rest
    id: 'connect',
    title: msg('Connect a service'),
    steps: [
      { target: 'conn.new', say: msg('New connection: every service CargoFrame can send to.'), page: SETUP, click: true },
      { target: 'conn.search', say: msg("Type the service's name to find it.") },
      { target: 'conn.kinds', say: msg('Pick it: its card opens, and its Guide button walks through the rest.') },
    ],
  },
  {
    id: 'connect-jira',
    title: msg('Connect Jira'),
    steps: [
      { target: 'add-jira', say: msg('Start here: add a Jira connection.'), page: SETUP, arg: 'new', click: true },
      { target: 'jira.address', say: msg('Your Jira address, like https://acme.atlassian.net.') },
      { target: 'jira.auth', say: msg('Jira Cloud uses e-mail and a token. Server uses a personal token.') },
      { target: 'jira.email', say: msg('The e-mail you sign in to Jira with.') },
      { target: 'conn.secret', say: msg('It saves as you type. Paste the token, made on this page:'), link: PAGES.jiraToken },
      { target: 'conn.done', say: msg('Press Done, then Test on the card.') },
    ],
  },
  {
    id: 'connect-google',
    title: msg('Connect Google Drive and Sheets'),
    steps: [
      { target: 'add-google', say: msg('Start here: add a Google connection.'), page: SETUP, arg: 'new', click: true },
      { target: 'google.client_id', say: msg('Paste your Client ID (a "Desktop app" one). Make it here:'), link: PAGES.googleCredentials },
      { target: 'conn.secret', say: msg('Paste the client secret from the same page.') },
      { target: 'conn.done', say: msg('Press Done.') },
      signIn('Google'),
    ],
  },
  {
    id: 'connect-reddit',
    title: msg('Connect Reddit'),
    steps: [
      { target: 'add-reddit', say: msg('Start here: add a Reddit connection.'), page: SETUP, arg: 'new', click: true },
      { target: 'reddit.client_id', say: msg('Paste the app id of an "installed app". Register one here:'), link: PAGES.redditApps },
      signIn('Reddit'),
    ],
  },
  {
    id: 'connect-claude',
    title: msg('Connect Claude'),
    steps: [
      { target: 'add-claude', say: msg('Start here: add a Claude connection.'), page: SETUP, arg: 'new', click: true },
      { target: 'claude.open_with', say: msg('Where chats open. The desktop app is the smoother way.') },
      { target: 'conn.done', say: msg('Press Done. There is no token to paste.') },
    ],
  },
  {
    id: 'connect-slack',
    title: msg('Connect Slack'),
    steps: [
      { target: 'add-slack', say: msg('Start here: add a Slack connection.'), page: SETUP, arg: 'new', click: true },
      { target: 'slack.steps', say: msg('These steps make the bot token you need, on this page:'), link: PAGES.slackApps },
      { target: 'conn.secret', say: msg('Paste the bot token (it starts with xoxb-).') },
      { target: 'conn.done', say: msg('Press Done. In each channel, type /invite @ and the app name.') },
    ],
  },
  {
    id: 'connect-discord',
    title: msg('Connect Discord'),
    steps: [
      { target: 'add-discord', say: msg('Start here: add a Discord connection.'), page: SETUP, arg: 'new', click: true },
      { target: 'discord.mode', say: msg('Webhook is the easy way: no bot needed.') },
      { target: 'discord.add-channel', say: msg('Add a channel to post in.'), click: true },
      { target: 'discord.channels', say: msg('Give it a name, like bugs. Add one for each channel you use.') },
      { target: 'conn.secret', say: msg("Paste the channel's webhook link. How to make one:"), link: PAGES.discordWebhooks },
      { target: 'conn.done', say: msg('Press Done.') },
      { target: 'layouts.templates', say: msg('Then start a layout from a template.'), page: 'layouts', click: true },
      { target: 'template-discord-message', say: msg('This one lists only threads named like your Title.') },
    ],
  },
  {
    id: 'connect-teams',
    title: msg('Connect Microsoft Teams'),
    steps: [
      { target: 'add-teams', say: msg('Start here: add a Teams connection.'), page: SETUP, arg: 'new', click: true },
      { target: 'teams.steps', say: msg('These steps register the small app Teams needs.') },
      { target: 'teams.client_id', say: msg('Paste its Application (client) ID, from this page:'), link: PAGES.teamsApps },
      signIn('Microsoft'),
    ],
  },
  {
    id: 'connect-x',
    title: msg('Connect X'),
    steps: [
      { target: 'add-x', say: msg('Start here: add an X connection.'), page: SETUP, arg: 'new', click: true },
      { target: 'x.steps', say: msg('These steps make the small app X needs.') },
      { target: 'x.client_id', say: msg('Paste its OAuth 2.0 Client ID, from the portal:'), link: PAGES.xPortal },
      signIn('X'),
    ],
  },
  {
    id: 'connect-github',
    title: msg('Connect GitHub'),
    steps: [
      { target: 'add-github', say: msg('Start here: add a GitHub connection.'), page: SETUP, arg: 'new', click: true },
      { target: 'github.repository', say: msg('The repository issues go to, like octo-org/app.') },
      { target: 'github.files', say: msg('Pictures go in a branch of it, shown in the issue.') },
      { target: 'conn.secret', say: msg('Paste a fine-grained token: Issues and Contents, read and write.'), link: PAGES.githubToken },
      { target: 'conn.done', say: msg('Press Done, then Test on the card.') },
    ],
  },
  {
    id: 'connect-notion',
    title: msg('Connect Notion'),
    steps: [
      { target: 'add-notion', say: msg('Start here: add a Notion connection.'), page: SETUP, arg: 'new', click: true },
      { target: 'notion.database', say: msg('Optional: the database pages go in. Its link, from Share, Copy link.') },
      { target: 'conn.secret', say: msg('Make an integration, add it to the database (⋯, Connections), and paste its secret:'), link: PAGES.notionIntegrations },
      { target: 'conn.done', say: msg('Press Done, then Test on the card.') },
    ],
  },
  {
    id: 'connect-bluesky',
    title: msg('Connect Bluesky'),
    steps: [
      { target: 'add-bluesky', say: msg('Start here: add a Bluesky connection.'), page: SETUP, arg: 'new', click: true },
      { target: 'bluesky.handle', say: msg('Your handle, like jane.bsky.social.') },
      { target: 'conn.secret', say: msg('Paste an app password. Make one here:'), link: PAGES.blueskyPasswords },
      { target: 'conn.done', say: msg('Press Done, then Test on the card.') },
    ],
  },
  {
    id: 'connect-instagram',
    title: msg('Connect Instagram'),
    steps: [
      { target: 'add-instagram', say: msg('Start here: add an Instagram connection.'), page: SETUP, arg: 'new', click: true },
      { target: 'instagram.upload', say: msg('Where CargoFrame puts the picture first, on your own server.') },
      { target: 'instagram.public', say: msg('The public address of that file. Instagram fetches it there.') },
      { target: 'conn.secret', say: msg('Paste the token made in your Meta app (Generate token):'), link: PAGES.metaApps },
      { target: 'conn.done', say: msg('Press Done, then Test on the card.') },
    ],
  },
  {
    id: 'connect-custom',
    title: msg('Connect your own API'),
    steps: [
      { target: 'add-custom', say: msg('Start here: add a custom connection.'), page: SETUP, arg: 'new', click: true },
      { target: 'custom.url', say: msg('The address your API lives at. It must start with https://.') },
      { target: 'custom.auth', say: msg('How your API wants you to sign in.') },
      { target: 'conn.done', say: msg('Press Done, then Test on the card.') },
    ],
  },
  {
    id: 'first-capture',
    title: msg('Make your first capture'),
    steps: [
      { target: 'layouts.templates', say: msg('A layout is the window a capture opens. Start from a template.'), page: 'layouts', click: true },
      { target: 'template-local-capture', say: msg('This one needs no account: it saves a zip on this computer.'), click: true },
      { target: 'layouts.save', say: msg('Save it as your own layout.'), click: true },
      { target: 'triggers.add', say: msg('Now a shortcut: the keys that open the layout.'), page: 'triggers', click: true },
      { target: 'triggers.shortcut', say: msg('Click the box, then press the keys you want.') },
      { target: 'triggers.layout', say: msg('Pick the layout you just saved.') },
      { target: 'triggers.save', say: msg('It is saved as you go: Done closes it. Press the shortcut anywhere to try it.') },
    ],
  },
  {
    id: 'data-from-files',
    title: msg('Add a value from a file'),
    steps: [
      { target: 'data.values', say: msg('Values: what CargoFrame reads in the files of each capture.'), page: 'rules', click: true },
      { target: 'data.new', say: msg('Make one by selecting it in a file of the last capture, like the map in a game log.'), click: true },
      { target: 'data.viewer', say: msg('Click a word or drag over the text. Name it, check each file, save. Layouts write {map}.') },
    ],
  },
  {
    id: 'destination-fields',
    title: msg('Fill a field on the service (like Labels)'),
    steps: [
      { target: 'layouts.fields', say: msg('Fill fields: what goes in a field of the service on each share.'), page: 'layouts', click: true },
      { target: 'fields.add', say: msg('Fill a field, like Jira Labels, from values found in files.'), click: true },
      { target: 'fields.connection', say: msg('The service it goes to.') },
      { target: 'fields.field', say: msg('The field. Search the ones the service offers.') },
      { target: 'fields.steps', say: msg('Steps: if {gpu} is found, add gpu-{gpu}. Add more with "+ and".') },
      { target: 'fields.layouts', say: msg('Every layout that shares there, or only some.') },
      { target: 'fields.save', say: msg('Save. It fills the field on the next share.') },
    ],
  },
]);

/** The guides of the downloaded connectors, made from what each pack says (already translated). */
const PACK_TOURS = new Map<string, Tour>();

/** Where a pack's guide step points: one of its settings, its secret, or the card's buttons. */
const packTarget = (target: string): string =>
  target === 'sign_in' ? 'conn.signin' : target === 'test' ? 'conn.test' : target === 'secret' ? 'pack.secret' : target ? `pack.${target}` : 'conn.name';

/** Make (or remake) the guide of a downloaded connector, as `connect-pack:<id>`. */
export function setPackTour(pack: { id: string; name: string; guide: { title: string; text: string; link: string; target: string }[] }): Tour {
  const tour: Tour = {
    id: `connect-pack:${pack.id}`,
    title: pack.name,
    steps: [
      // the same first step as every service's guide: where the connection is added
      { target: `add-pack-${pack.id}`, page: SETUP, arg: 'new', say: pack.name, click: true },
      ...pack.guide.map((g) => ({
        target: packTarget(g.target),
        say: g.text,
        ...(g.link ? { link: { label: g.title || pack.name, url: g.link } } : {}),
      })),
    ],
  };
  PACK_TOURS.set(tour.id, tour);
  return tour;
}

export const tourById = (id: string): Tour | undefined => TOURS.find((t) => t.id === id) ?? PACK_TOURS.get(id);

/** The guide of one service, shown by the Guide button of its connections (not in the Guides menu). */
export const serviceTour = (kind: string): Tour | undefined => tourById(`connect-${kind}`);

/** The CSS selector for a step's target. */
export const selectorOf = (target: string): string => `[data-tour="${target}"]`;

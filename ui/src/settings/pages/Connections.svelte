<script lang="ts">
  // The Connections page, in two tabs (#92): the connections made, one card per service whose
  // accounts are its tabs (#101), opening in place to change their settings, saved as they are
  // typed (#91), with its own Guide (#96); and New connection, one list of every connector, built
  // in or to download, to search, sort, star, download and uninstall (#99).
  import Managed from '../../lib/components/Managed.svelte';
  import { t } from '../../lib/i18n/index.svelte';
  import { onDestroy, onMount, untrack } from 'svelte';
  import PageTabs from '../../lib/components/PageTabs.svelte';
  import { route } from '../route.svelte';
  import { startTour } from '../guide/tourState.svelte';
  import { serviceTour } from '../guide/tours';
  import Chip from '../../lib/components/Chip.svelte';
  import { createItems } from '../../lib/items.svelte';
  import { getApi } from '../../lib/ipc';
  import type { CatalogItem, CatalogView, Connection, ConnectionsView, ConnectionView, PackView, ServiceKind } from '../../lib/types';
  import { setPackTour } from '../guide/tours';
  import ConnectionForm from '../connections/ConnectionForm.svelte';
  import SecretInput from '../connections/SecretInput.svelte';
  import type { HookStore } from '../connections/DiscordForm.svelte';
  import { getLinkFor } from '../../lib/connectorHelp';
  import ClaudeChats from '../connections/ClaudeChats.svelte';
  import { serviceIcon } from '../../lib/serviceIcons';

  const items = createItems<Connection>('connection');
  let view = $state<ConnectionsView | null>(null);
  /** False when the organisation provides the connections and people cannot add their own. */
  let ownAllowed = $state(true);
  /** The connection whose card is open: `id` null while a new one has not been saved yet. */
  let draft = $state<{ id: string | null; value: Connection } | null>(null);
  /** The card last open: its Test and Sign in buttons are the ones the guides point at. */
  let lastId = $state<string | null>(null);
  type Tab = 'list' | 'new';
  let tab = $state<Tab>(route.arg === 'new' ? 'new' : 'list');
  let query = $state('');
  /** The connection being edited is the organisation's: only the person's own token can be set. */
  const draftManaged = $derived(!!draft?.id && items.items.some((e) => e.id === draft!.id && e.managed));
  let formError = $state('');
  let note = $state('');
  let busy = $state(false);
  let confirming = $state<string | null>(null);
  let signingIn = $state<string | null>(null);
  let messages = $state<Record<string, { kind: 'ok' | 'err'; text: string }>>({});

  const KINDS: { kind: ServiceKind; label: string; blurb: string; category: string }[] = [
    { kind: 'jira', label: t('Jira'), category: t('Issue tracker'), blurb: t('Create an issue or comment on one, with the screenshot attached.') },
    { kind: 'github', label: 'GitHub', category: t('Issue tracker'), blurb: t('Open an issue in a repository, or comment on one, with the screenshot shown in it.') },
    { kind: 'notion', label: 'Notion', category: t('Wiki'), blurb: t('Add a page to a Notion database, with its tags, the text, the screenshot and the files. Needs only an integration’s secret.') },
    { kind: 'google', label: t('Google'), category: t('File storage'), blurb: t('Save the screenshot and files to Drive, and optionally log a row in a sheet.') },
    { kind: 'reddit', label: t('Reddit'), category: t('Social network'), blurb: t('Post the screenshot to a subreddit you choose.') },
    { kind: 'claude', label: t('Claude'), category: t('AI assistant'), blurb: t('Open a chat and paste the screenshot, the ticked files and your message into it.') },
    { kind: 'slack', label: t('Slack'), category: t('Team chat'), blurb: t('Post a message with the screenshot and files into a channel or thread.') },
    { kind: 'discord', label: t('Discord'), category: t('Team chat'), blurb: t('Post a message with the screenshot and files into a channel, thread or forum.') },
    { kind: 'teams', label: t('Teams'), category: t('Team chat'), blurb: t('Post a message with the screenshot into a chat, channel or channel thread, as you.') },
    { kind: 'x', label: 'X', category: t('Social network'), blurb: t('Post the screenshot with a short text to your X account.') },
    { kind: 'bluesky', label: t('Bluesky'), category: t('Social network'), blurb: t('Post the screenshot with a short text to your Bluesky account. Needs only an app password.') },
    { kind: 'instagram', label: t('Instagram'), category: t('Social network'), blurb: t('Post the screenshot with a caption to your Instagram professional account.') },
    { kind: 'custom', label: t('Custom API'), category: '', blurb: t('Send to any web service that has an HTTP API.') },
  ];

  // a company build can leave services out: only the ones this copy has are offered
  let built = $state<ServiceKind[] | null>(null);
  const offered = $derived(built ? KINDS.filter((k) => built!.includes(k.kind)) : KINDS);
  /** Your own API, on its own line above the search; the services below it, as searched. */
  const custom = $derived(offered.find((k) => k.kind === 'custom'));
  const fold = (s: string) => s.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase();
  const matches = (text: string) => fold(query).split(/\s+/).filter(Boolean).every((w) => fold(text).includes(w));

  // ----- downloaded connectors -----
  /** The downloaded connectors on this computer. */
  const packs = $derived<PackView[]>(view?.packs ?? []);
  const packOf = (id: string | null | undefined): PackView | null => packs.find((p) => p.id === id) ?? null;
  /** The catalog, as last downloaded; asked for again when New connection opens. */
  let catalog = $state<CatalogView | null>(null);
  let catalogBusy = $state<string | null>(null);
  let catalogNote = $state<{ kind: 'ok' | 'err'; text: string } | null>(null);
  /** The catalog was asked for since the page opened. */
  let asked = false;
  /** onMount has read the policy: before it, nothing is asked of the network. */
  let ready = $state(false);

  // ----- New connection: one list, built in and to download (#99) -----
  /** The services the organisation allows (empty: all), as `jira` or `pack:gitlab`. */
  let policyServices = $state<string[]>([]);
  const allows = (key: string) =>
    policyServices.length === 0 ||
    policyServices.some((s) => s.toLowerCase() === key.toLowerCase() || (key.startsWith('pack:') && s.toLowerCase() === 'pack'));
  let favourites = $state<string[]>([]);
  /** The program's own services installed from this list; none in a new copy (#99). */
  let installedServices = $state<string[]>([]);
  type Sort = 'favourites' | 'name' | 'name_desc' | 'installed' | 'not_installed';
  let sort = $state<Sort>('favourites');
  type Row = {
    key: string;
    kind: ServiceKind;
    packId: string;
    name: string;
    category: string;
    summary: string;
    /** A downloaded connector's SVG; a built-in service shows its colour and initial. */
    icon: string;
    builtIn: boolean;
    /** Installed (or downloaded): it can be set up. */
    installed: boolean;
    state: 'builtin' | 'installed' | 'update' | 'available' | 'needs_newer';
    /** Comes with this copy (a pack put in with CF_PACKS): never uninstalled. */
    bundled: boolean;
    item: CatalogItem | null;
    pack: PackView | null;
    accounts: number;
  };
  const accountsOf = (key: string) => items.items.filter((e) => keyOf(e.item, e.id) === key).length;
  const rows = $derived.by((): Row[] => {
    const listed = new Map((catalog?.items ?? []).map((i) => [i.id, i]));
    const out: Row[] = [];
    for (const k of offered) {
      if (k.kind === 'custom' || !allows(k.kind)) continue;
      // the program's own services start uninstalled like any other; one with a connection is installed
      const accounts = accountsOf(k.kind);
      out.push({
        key: k.kind, kind: k.kind, packId: '', name: k.label, category: k.category, summary: k.blurb, icon: '',
        builtIn: true, installed: accounts > 0 || installedServices.includes(k.kind), state: 'builtin', item: null, pack: null,
        accounts, bundled: false,
      });
    }
    for (const p of packs) {
      if (!p.allowed) continue;
      const item = listed.get(p.id) ?? null;
      out.push({
        key: `pack:${p.id}`, kind: 'pack', packId: p.id, name: p.name, category: p.category, summary: p.summary, icon: p.icon,
        builtIn: false, installed: true, state: item?.state === 'update' ? 'update' : 'installed', item, pack: p,
        accounts: accountsOf(`pack:${p.id}`), bundled: p.bundled,
      });
    }
    const here = new Set(packs.map((p) => p.id));
    for (const i of catalog?.items ?? []) {
      // on this computer already (above, even when the list was read before it was), or left out by
      // the organisation (not shown at all)
      if (here.has(i.id) || (i.state !== 'available' && i.state !== 'needs_newer')) continue;
      out.push({
        key: `pack:${i.id}`, kind: 'pack', packId: i.id, name: i.name, category: i.category, summary: i.summary, icon: i.icon,
        builtIn: false, installed: false, state: i.state, item: i, pack: null, accounts: accountsOf(`pack:${i.id}`),
        bundled: false,
      });
    }
    return out;
  });
  const isFav = (key: string) => favourites.includes(key);
  const shownRows = $derived.by(() => {
    const byName = (a: Row, b: Row) => a.name.localeCompare(b.name, undefined, { sensitivity: 'base' });
    const n = (b: boolean) => (b ? 1 : 0);
    const order: Record<Sort, (a: Row, b: Row) => number> = {
      favourites: (a, b) => n(isFav(b.key)) - n(isFav(a.key)) || byName(a, b),
      name: byName,
      name_desc: (a, b) => byName(b, a),
      installed: (a, b) => n(b.installed) - n(a.installed) || byName(a, b),
      not_installed: (a, b) => n(a.installed) - n(b.installed) || byName(a, b),
    };
    return rows.filter((r) => matches(`${r.name} ${r.key} ${r.category} ${r.summary}`)).sort(order[sort]);
  });
  async function toggleFavourite(key: string) {
    favourites = isFav(key) ? favourites.filter((k) => k !== key) : [...favourites, key];
    try {
      const api = await getApi();
      const g = await api.getGeneral();
      await api.setGeneral({ ...g, favourite_connectors: [...favourites] });
    } catch (e) {
      catalogNote = { kind: 'err', text: String(e) };
    }
  }
  async function keepInstalled(list: string[]) {
    installedServices = list;
    try {
      const api = await getApi();
      const g = await api.getGeneral();
      await api.setGeneral({ ...g, installed_services: [...list] });
    } catch (e) {
      catalogNote = { kind: 'err', text: String(e) };
    }
  }
  /** Install one of the program's own services: nothing to download, its card opens at once. */
  function installService(kind: ServiceKind) {
    add(kind);
    if (!installedServices.includes(kind)) void keepInstalled([...installedServices, kind]);
  }
  /** The connector whose Uninstall waits for a second press (it has connections). */
  let uninstalling = $state<string | null>(null);
  let debugOn = $state(false);
  const iconSrc = (svg: string) => (svg ? `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}` : '');

  async function showCatalog() {
    catalogBusy = 'list';
    catalogNote = null;
    try {
      catalog = await (await getApi()).refreshConnectorCatalog();
      if (catalog.problem) catalogNote = { kind: 'err', text: catalog.problem };
    } catch (e) {
      catalogNote = { kind: 'err', text: String(e) };
    }
    catalogBusy = null;
  }
  async function download(item: CatalogItem) {
    catalogBusy = item.id;
    catalogNote = null;
    try {
      const api = await getApi();
      catalogNote = { kind: 'ok', text: await api.installConnector(item.id) };
      uninstalling = null;
      catalog = await api.connectorCatalog();
      await refresh();
    } catch (e) {
      catalogNote = { kind: 'err', text: String(e) };
    }
    catalogBusy = null;
  }
  async function removePack(p: PackView) {
    catalogBusy = p.id;
    uninstalling = null;
    catalogNote = null;
    try {
      const api = await getApi();
      await api.removeConnector(p.id);
      catalog = await api.connectorCatalog();
      await refresh();
    } catch (e) {
      catalogNote = { kind: 'err', text: String(e) };
    }
    catalogBusy = null;
  }
  async function loadFolder() {
    catalogNote = null;
    try {
      const api = await getApi();
      const folder = await api.pickFolder(t('The folder of the connector (its connector.toml)'));
      if (!folder) return;
      catalogNote = { kind: 'ok', text: await api.loadConnectorFolder(folder) };
      await refresh();
    } catch (e) {
      catalogNote = { kind: 'err', text: String(e) };
    }
  }

  function blank(kind: ServiceKind, packId = ''): Connection {
    switch (kind) {
      case 'pack': {
        const p = packOf(packId);
        const values: Record<string, string> = {};
        for (const st of p?.settings ?? []) if (st.default) values[st.key] = st.default;
        if ((p?.auth.length ?? 0) > 1) values['auth'] = p!.auth[0]!.id;
        return { kind, name: p?.name ?? packId, enabled: true, pack: packId, values };
      }
      case 'jira':
        return { kind, name: 'Jira', enabled: true, site_url: 'https://', auth: 'api_token', email: '', client_id: '', redirect_port: 53683 };
      case 'google':
        return { kind, name: t('Google Drive'), enabled: true, client_id: '', sheets: false, full_drive: false };
      case 'reddit':
        return { kind, name: 'Reddit', enabled: true, client_id: '', redirect_port: 53682 };
      case 'claude':
        return { kind, name: 'Claude', enabled: true, open_with: 'auto', send_automatically: true, extra_wait_seconds: 0 };
      case 'slack':
        return { kind, name: 'Slack', enabled: true };
      case 'discord':
        return { kind, name: 'Discord', enabled: true, mode: 'webhook', shown_as: '', hooks: [] };
      case 'teams':
        return { kind, name: 'Teams', enabled: true, client_id: '', tenant: 'organizations' };
      case 'x':
        return { kind, name: 'X', enabled: true, client_id: '', redirect_port: 53683 };
      case 'bluesky':
        return { kind, name: 'Bluesky', enabled: true, handle: '', service: 'https://bsky.social' };
      case 'github':
        return { kind, name: 'GitHub', enabled: true, repository: '', api_url: 'https://api.github.com', files: 'branch', branch: 'cargoframe-attachments' };
      case 'notion':
        return { kind, name: 'Notion', enabled: true, database: '', api_url: 'https://api.notion.com' };
      case 'instagram':
        return { kind, name: 'Instagram', enabled: true, upload_url: 'https://', public_url: 'https://', host_header: '' };
      case 'custom':
        return {
          kind, name: t('My API'), enabled: true, base_url: 'https://', auth: { type: 'none' },
          send: { method: 'POST', path: '', headers: [], body: { type: 'json', template: '{\n  "text": "{{prompt}}"\n}' } },
          lists: [], test_path: '', result_url_path: '',
        };
    }
  }

  async function refresh() {
    await items.reload();
    try {
      view = await (await getApi()).listConnections();
    } catch (e) {
      formError = String(e);
    }
  }
  onMount(async () => {
    const info = await (await getApi()).appInfo().catch(() => null);
    built = info?.connectors ?? null;
    ownAllowed = info?.policy?.own_connections !== false;
    policyServices = info?.policy?.services ?? [];
    const api = await getApi();
    const general = await api.getGeneral().catch(() => null);
    debugOn = general?.debug ?? false;
    favourites = general?.favourite_connectors ?? [];
    installedServices = general?.installed_services ?? [];
    // the list as last downloaded, shown at once; New connection asks for it again
    catalog = await api.connectorCatalog().catch(() => null);
    if (catalog && !catalog.fetched && !catalog.disabled) catalog = null;
    await refresh();
    ready = true;
  });
  // opening New connection asks for the list of connectors to download, once per visit (#99)
  $effect(() => {
    if (tab !== 'new' || !ready || !ownAllowed || asked) return;
    asked = true;
    untrack(() => void showCatalog());
  });

  // The tab follows the address (a guide opens New connection), and the address the tab.
  $effect(() => {
    if (route.page !== 'connections') return;
    const arg = route.arg;
    untrack(() => {
      if (arg === 'new' && ownAllowed) tab = 'new';
      else if (arg === 'list') tab = 'list';
    });
  });
  $effect(() => {
    const now = tab;
    untrack(() => {
      if (route.page === 'connections' && route.arg !== (now === 'new' ? 'new' : null)) route.arg = now === 'new' ? 'new' : null;
    });
  });
  // nothing made yet: straight to New connection
  $effect(() => {
    if (items.loaded && items.items.length === 0 && !draft && ownAllowed) untrack(() => (tab = 'new'));
  });

  const viewOf = (id: string): ConnectionView | undefined => view?.items.find((c) => c.id === id);
  /** Signed in in the browser rather than with a pasted token: some services, and Jira or a custom API set up for it. */
  const packAuth = (c: Connection) => {
    if (c.kind !== 'pack') return undefined;
    const p = packOf(c.pack);
    return p?.auth.find((a) => a.id === c.values['auth']) ?? p?.auth[0];
  };
  const oauth = (c: Connection) =>
    c.kind === 'google' || c.kind === 'reddit' || c.kind === 'teams' || c.kind === 'x' ||
    (c.kind === 'jira' && c.auth === 'oauth') || (c.kind === 'custom' && c.auth.type === 'oauth2') ||
    packAuth(c)?.kind === 'oauth2';

  function stateChip(c: ConnectionView, saved: Connection): { kind: 'ok' | 'warn' | 'err' | 'dbg'; label: string } {
    switch (c.state) {
      case 'connected': return { kind: 'ok', label: c.kind === 'claude' ? t('Ready') : t('Connected') };
      case 'expired': return { kind: 'err', label: t('Sign-in expired') };
      case 'disabled': return { kind: 'dbg', label: t('Turned off') };
      case 'not_in_build': return { kind: 'dbg', label: t('Not in this copy of CargoFrame') };
      case 'not_allowed': return { kind: 'dbg', label: t('Not allowed by your organisation') };
      case 'not_installed': return { kind: 'warn', label: t('Connector not downloaded') };
      default: return { kind: 'warn', label: oauth(saved) ? t('Not signed in') : saved.kind === 'discord' && saved.mode === 'webhook' ? t('Needs a webhook link') : t('Needs its token') };
    }
  }

  function secretLabel(c: Connection, name: string): string {
    if (name === 'client_secret') return t('Client secret');
    if (c.kind === 'jira') return c.auth === 'pat' ? t('Personal access token') : t('API token');
    if (c.kind === 'custom' && (c.auth.type === 'oauth2' || c.auth.type === 'client_credentials')) return t('Client secret');
    if (c.kind === 'slack') return t('Bot token (starts with xoxb-)');
    if (c.kind === 'discord') return t('Bot token');
    if (c.kind === 'bluesky') return t('App password');
    if (c.kind === 'github') return t('Personal access token');
    if (c.kind === 'notion') return t('Internal integration secret');
    if (c.kind === 'instagram') return name === 'host_key' ? t('Key of the picture server') : t('Access token');
    if (c.kind === 'pack') {
      if (name === 'host_key') return t('Key of the picture server');
      return packAuth(c)?.secret_label || t('Token');
    }
    if (c.kind === 'custom') {
      return { bearer: t('Token'), header: t('Key'), basic: t('Password'), query: t('Key'), none: t('Key'), oauth2: t('Client secret'), client_credentials: t('Client secret') }[c.auth.type];
    }
    return t('Secret');
  }
  const needsSecret = (c: Connection, name: string) => {
    if (c.kind === 'custom' && name === 'secret' && c.auth.type === 'none') return false;
    // Jira: the token for a token sign-in, the incoming link's secret for OAuth
    if (c.kind === 'jira') return name === 'client_secret' ? c.auth === 'oauth' : c.auth !== 'oauth';
    // Discord: the bot token only for a bot; each webhook link has its own box in the channel list
    if (c.kind === 'discord') return c.mode === 'bot' && name === 'token';
    // the picture server's key only when it says which header carries one
    if (c.kind === 'instagram' && name === 'host_key') return c.host_header.trim() !== '';
    if (c.kind === 'pack') {
      const a = packAuth(c);
      if (!a) return false;
      if (name === 'host_key') return (c.values['host_header'] ?? '').trim() !== '';
      if (name === 'client_secret') return a.client_secret;
      return a.kind === 'token' && name === a.secret;
    }
    return true;
  };

  async function act(id: string, f: (api: Awaited<ReturnType<typeof getApi>>) => Promise<string | void>) {
    delete messages[id];
    try {
      const text = await f(await getApi());
      if (text) messages[id] = { kind: 'ok', text };
    } catch (e) {
      messages[id] = { kind: 'err', text: String(e) };
    }
    await refresh();
  }

  async function signIn(id: string) {
    signingIn = id;
    await act(id, (api) => api.connectConnection(id));
    signingIn = null;
  }

  // ----- the open card: saved as it is typed -----

  /** What was last saved of the open card, to save only what changed. */
  let savedJson = '';
  /** A new card as it opened: saved at once when it is complete as it is (Slack, Claude), and
   *  never scolded for what is not typed yet. */
  let blankJson = '';
  let pending: ReturnType<typeof setTimeout> | undefined;
  /** The save under way: one at a time, so a new connection is never made twice. */
  let running: Promise<boolean> | null = null;
  const snapshot = (v: Connection) => JSON.stringify($state.snapshot(v));

  async function open(id: string | null, value: Connection) {
    if (draft && draft.id !== id) await done();
    formError = '';
    note = '';
    draft = { id, value };
    blankJson = id ? '' : snapshot(value);
    savedJson = id ? snapshot(value) : '';
    if (id) lastId = id;
  }
  function add(kind: ServiceKind, packId = '') {
    const key = kind === 'pack' ? `pack:${packId}` : kind;
    const g = kind === 'custom' ? undefined : groups.find((x) => x.key === key);
    void (g ? addAccount(g) : open(null, blank(kind, packId))).then(() => {
      tab = 'list';
      query = '';
    });
  }
  function edit(id: string, c: Connection) {
    if (draft?.id === id) return;
    void open(id, structuredClone($state.snapshot(c)) as Connection);
  }

  // a change saves itself half a second after the last key
  $effect(() => {
    const d = draft;
    if (!d || draftManaged) return;
    const now = snapshot(d.value);
    if (now === savedJson) return;
    clearTimeout(pending);
    pending = setTimeout(() => void save(), 500);
    return () => clearTimeout(pending);
  });

  async function save(): Promise<boolean> {
    while (running) await running;
    const d = draft;
    if (!d || draftManaged) return true;
    const now = snapshot(d.value);
    if (now === savedJson) return true;
    running = (async () => {
      busy = true;
      try {
        const wasNew = d.id === null;
        const id = await items.save(d.id, d.value);
        savedJson = now;
        formError = '';
        if (draft === d) d.id = id;
        lastId = id;
        chosen[keyOf(d.value, id)] = id;
        await refresh();
        const v = viewOf(id);
        if (wasNew) {
          // the token or the links can only be kept once the connection exists: their boxes appear now
          const wantsLinks = d.value.kind === 'discord' && d.value.mode === 'webhook';
          const wantsSecret = v?.secrets.some((s) => !s.stored && needsSecret(d.value, s.name));
          note = wantsLinks ? t('Saved. Now add a channel and paste its webhook link.') : wantsSecret ? t('Saved. Now add the token below.') : '';
        }
        return true;
      } catch (e) {
        formError = d.id === null && now === blankJson ? '' : String(e);
        return false;
      } finally {
        busy = false;
      }
    })();
    const ok = await running;
    running = null;
    return ok;
  }

  /** Close the open card once what it holds is saved; one that cannot be saved stays open. */
  async function done() {
    clearTimeout(pending);
    const d = draft;
    if (!d) return;
    const saved = await save();
    // a new card left as it opened is simply let go
    if ((saved || (d.id === null && snapshot(d.value) === blankJson)) && draft === d) {
      draft = null;
      note = '';
    }
  }
  function cancel() {
    clearTimeout(pending);
    draft = null;
    formError = '';
    note = '';
  }

  // a click elsewhere on the page closes the open card (the guide's bubble and an open list do not)
  function onPointer(e: PointerEvent) {
    if (!draft) return;
    const at = e.target as Element | null;
    if (!at || !at.isConnected || at.closest('.card.open, [role="dialog"], [role="listbox"]')) return;
    void done();
  }
  onDestroy(() => {
    // leaving the page keeps what was typed
    if (draft && !draftManaged) void save();
  });

  const tourOf = (c: Connection) => {
    if (c.kind !== 'pack') return serviceTour(c.kind);
    const p = packOf(c.pack);
    return p && p.guide.length ? setPackTour(p) : undefined;
  };
  function guideFor(id: string, c: Connection) {
    const tour = tourOf(c);
    if (!tour) return;
    edit(id, c);
    // past the step that adds it: it is here already
    startTour(tour.id, 1);
  }

  async function remove(id: string) {
    if (draft?.id === id) cancel();
    confirming = null;
    await act(id, async (api) => {
      await api.deleteItem('connection', id);
    });
  }

  /** Where a Discord webhook link is kept, once the connection exists (and not before). */
  function hookStore(): HookStore | null {
    const d = draft;
    if (!d?.id) return null;
    const id = d.id;
    const set = async (slot: number, link: string) => {
      await (await getApi()).setConnectionSecret(id, `hook${slot}`, link);
      note = '';
      await refresh();
    };
    return {
      stored: (slot) => viewOf(id)?.secrets.some((s) => s.name === `hook${slot}` && s.stored) ?? false,
      save: set,
      clear: (slot) => set(slot, ''),
    };
  }

  // ----- several accounts of one service on one card (#101) -----
  /** What puts connections on one card: their service. Each custom API is a service of its own. */
  function keyOf(c: Connection, id: string | null): string {
    if (c.kind === 'pack') return `pack:${c.pack}`;
    return c.kind === 'custom' ? `custom:${id ?? 'new'}` : c.kind;
  }
  type Group = { key: string; ids: string[] };
  const groups = $derived.by(() => {
    const out: Group[] = [];
    for (const e of items.items) {
      const key = keyOf(e.item, e.id);
      const g = out.find((x) => x.key === key);
      if (g) g.ids.push(e.id);
      else out.push({ key, ids: [e.id] });
    }
    return out;
  });
  /** The account each card shows. */
  let chosen = $state<Record<string, string>>({});
  const entryOf = (id: string) => items.items.find((e) => e.id === id);
  const draftGroup = $derived(draft ? keyOf(draft.value, draft.id) : null);
  /** A new account being added to a card already there (not a card of its own). */
  const draftJoins = $derived(!!draft && draft.id === null && groups.some((g) => g.key === draftGroup));
  /** The account a card shows: the new one being added (null), the one picked, else the first. */
  function shownOf(g: Group): string | null {
    if (draft && draft.id === null && draftGroup === g.key) return null;
    const c = chosen[g.key];
    return c && g.ids.includes(c) ? c : g.ids[0]!;
  }
  /** ＋: another account of the same service, named so the tabs tell them apart. */
  async function addAccount(g: Group) {
    const first = entryOf(g.ids[0]!)?.item;
    if (!first) return;
    const value = blank(first.kind, first.kind === 'pack' ? first.pack : '');
    value.name = `${labelOf(first)} ${g.ids.length + 1}`;
    await open(null, value);
  }
  /** A tab picked: that account shown, and opened in its place when the card is open. */
  async function pick(g: Group, id: string) {
    chosen[g.key] = id;
    if (draft && draftGroup === g.key && draft.id !== id) {
      const e = entryOf(id);
      if (e) await open(id, structuredClone($state.snapshot(e.item)) as Connection);
    }
  }
  /** ＋ waits while an account is being added: until it is saved, with a name. */
  const addBlocked = $derived(!!draft && (draft.id === null || !draft.value.name.trim()));

  const labelOf = (c: Connection) => (c.kind === 'pack' ? packOf(c.pack)?.name ?? c.pack : KINDS.find((k) => k.kind === c.kind)?.label ?? c.kind);
  /** The person's connections, for a downloaded connector that borrows one's sign-in. */
  const others = $derived(items.items.map((e) => ({ id: e.id, name: e.item.name, kind: e.item.kind })));
  /** The card whose buttons the guides point at: the open one, else the last open. */
  const focusId = $derived(draft?.id ?? lastId);
</script>

<svelte:document onpointerdown={onPointer} />

<!-- a service's logo: a downloaded connector's own icon, the program's own service's file in
     src/assets/services/ when there is one, else its initial in its colour (#104) -->
{#snippet logo(kind: ServiceKind, packId: string, name: string, svg: string, size: number)}
  {@const url = kind === 'pack' ? iconSrc(svg || (packOf(packId)?.icon ?? '')) : serviceIcon(kind)}
  {#if url}
    <img class="icon" src={url} alt="" width={size} height={size} style={`width:${size}px;height:${size}px`} />
  {:else}
    <span class="icon mono" style={`background: var(--kind-${kind}); width:${size}px; height:${size}px; font-size:${Math.round(size / 2)}px`} aria-hidden="true">{name.slice(0, 1)}</span>
  {/if}
{/snippet}

{#snippet editor()}
  {#if draft}
    <form class="editor" onsubmit={(e) => { e.preventDefault(); void done(); }}>
      {#if draftManaged}
        <Managed />
        <fieldset class="locked" disabled><ConnectionForm bind:value={draft.value} hooks={hookStore()} pack={draft.value.kind === 'pack' ? packOf(draft.value.pack) : null} connections={others} /></fieldset>
      {:else}
        <ConnectionForm bind:value={draft.value} hooks={hookStore()} pack={draft.value.kind === 'pack' ? packOf(draft.value.pack) : null} connections={others} />
      {/if}
      {#if draft.id}
        {@const v = viewOf(draft.id)}
        {#each v?.secrets ?? [] as s (s.name)}
          {#if needsSecret(draft.value, s.name)}
            <div class="secret" data-tour={draft.value.kind === 'pack' && s.name !== 'client_secret' && s.name !== 'host_key' ? 'pack.secret' : undefined}><SecretInput
              label={secretLabel(draft.value, s.name)}
              hint={t('Kept in your system\'s password store. You cannot read it back from here.')}
              stored={s.stored}
              get={draft.value.kind === 'pack' ? (packAuth(draft.value)?.help_url ? { label: t('Get it'), url: packAuth(draft.value)!.help_url } : null) : getLinkFor(draft.value, s.name === 'client_secret' ? 'client_secret' : s.name === 'app_password' ? 'app_password' : 'token')}
              onsave={async (value) => {
                await (await getApi()).setConnectionSecret(draft!.id!, s.name, value);
                note = '';
                await refresh();
              }}
              onclear={async () => {
                await (await getApi()).setConnectionSecret(draft!.id!, s.name, '');
                note = '';
                await refresh();
              }}
            /></div>
          {/if}
        {/each}
      {/if}
      {#if draft.value.kind === 'claude' && draft.id}
        <!-- the chats are the Claude connection's own settings (#91) -->
        <div class="sub"><ClaudeChats /></div>
      {/if}
      {#if note}<div role="status"><Chip kind="ok" label={note} /></div>{/if}
      {#if formError}<p class="error" role="alert">{formError}</p>{/if}
      <!-- Done, how it is saved beside it, and Delete at the other end (#101) -->
      <div class="buttons">
        <button class="primary" type="submit" data-tour="conn.done" disabled={busy && !draft.id}>{t('Done')}</button>
        {#if draft.id === null}<button type="button" onclick={cancel}>{t('Cancel')}</button>{/if}
        <span class="quiet saved" role="status" aria-live="polite">
          {#if draftManaged}{''}{:else if busy}{t('Saving…')}{:else if draft.id && !formError}{t('Saved as you type')}{/if}
        </span>
        {#if draft.id && !draftManaged}
          {@const id = draft.id}
          <span class="end">
            {#if confirming === id}
              <button type="button" class="danger" onclick={() => remove(id)}>{t('Delete for good')}</button>
              <button type="button" onclick={() => (confirming = null)}>{t('Keep')}</button>
            {:else}
              <button type="button" onclick={() => (confirming = id)}>{t('Delete')}</button>
            {/if}
          </span>
        {/if}
      </div>
    </form>
  {/if}
{/snippet}

{#if ownAllowed}
  <PageTabs
    label={t('Connections')}
    bind:value={tab}
    tabs={[
      { id: 'list', label: t('Connections'), count: items.items.length, tour: 'conn.list' },
      { id: 'new', label: t('New connection'), tour: 'conn.new' },
    ]}
  />
{/if}

<div class="page" id="panel-{tab}" role={ownAllowed ? 'tabpanel' : undefined} aria-labelledby={ownAllowed ? `tab-${tab}` : undefined}>
  {#if view?.store_problem}
    <div class="problem" role="alert">
      <Chip kind="err" label={t('No password store')} />
      <span>
        {t('{store_problem}. Tokens and sign-ins cannot be saved until it works. On Linux, install and unlock GNOME Keyring or KDE Wallet.', { store_problem: view.store_problem })}
      </span>
    </div>
  {/if}
  {#if items.failure}<Chip kind="err" label={items.failure} />{/if}
  {#each items.problems as p (p)}<Chip kind="warn" label={t('Could not read a connection file: {problem}', { problem: p })} />{/each}
  {#each view?.problems ?? [] as p (p)}<Chip kind="warn" label={p} />{/each}

  {#if tab === 'list' || !ownAllowed}
    {#if items.loaded && items.items.length === 0 && !draft}
      <div class="empty">
        <h2>{t('No connections yet')}</h2>
        <p class="quiet">
          {t('A connection tells CargoFrame where a sharing button sends your capture. Passwords and tokens are kept in your system\'s password store, never in a file.')}
        </p>
      </div>
    {/if}
    {#if !ownAllowed}<p class="quiet">{t('Your organisation provides the connections: new ones cannot be added here.')}</p>{/if}

    {#if draft && draft.id === null && !draftJoins}
      <article class="card open">
        <div class="top">
          <div class="main">
            <div class="head">
              <h2>{t('New {service} connection', { service: labelOf(draft.value) })}</h2>
            </div>
          </div>
        </div>
        {@render editor()}
      </article>
    {/if}

    {#each groups as g (g.key)}
      {@const sid = shownOf(g)}
      {@const entry = sid ? entryOf(sid) : undefined}
      {@const first = entryOf(g.ids[0]!)!.item}
      {@const item = entry?.item ?? draft?.value ?? first}
      {@const managed = entry?.managed ?? false}
      {@const v = sid ? viewOf(sid) : undefined}
      {@const isOpen = !!draft && draftGroup === g.key && (draft.id === null || g.ids.includes(draft.id))}
      {@const adding = isOpen && draft?.id === null}
      {@const tabsShown = g.ids.length > 1 || adding}
      {@const focus = !!sid && focusId === sid}
      <article class="card" class:open={isOpen} class:off={!item.enabled}>
        <div class="top">
          <div class="main">
            <div class="head">
              {@render logo(first.kind, first.kind === 'pack' ? first.pack : '', labelOf(first), '', 22)}
              <h2>{tabsShown ? labelOf(first) : isOpen && draft ? draft.value.name || item.name : item.name}</h2>
              {#if !tabsShown}<span class="quiet">{v?.kind_label ?? item.kind}</span>{/if}
              {#if v}{@const chip = stateChip(v, item)}<Chip kind={chip.kind} label={chip.label} />{/if}
            </div>
            {#if v?.describe.summary && !isOpen}<p class="quiet">{v.describe.summary}</p>{/if}
            {#if sid && messages[sid]}
              <div role="status"><Chip kind={messages[sid]!.kind} label={messages[sid]!.text} /></div>
            {/if}
          </div>
          <!-- Closed: Edit and Test (or Sign in), on the right. Open: ＋ (another account, #101) and Guide
               in Edit's place, Test where it was, Sign out; Delete at the end of the open card (#103) -->
          <div class="actions">
            {#if !isOpen && sid}
              {#if managed}
                <Managed />
                {#if !oauth(item) && item.kind !== 'claude'}
                  <!-- its settings are the organisation's, the token is the person's own -->
                  <button onclick={() => edit(sid, item)}>{t('Your token')}</button>
                {/if}
              {:else}
                <button onclick={() => edit(sid, item)}>{t('Edit')}</button>
              {/if}
            {/if}
            {#if isOpen && ownAllowed && !g.key.startsWith('custom:')}
              <button
                class="plus"
                aria-label={t('Add account')}
                title={addBlocked ? t('Save the account being added first, with a name') : t('Add account')}
                disabled={addBlocked}
                onclick={() => addAccount(g)}
              >＋</button>
            {/if}
            {#if isOpen && sid && tourOf(item) && !managed}
              <button onclick={() => guideFor(sid, item)}>{t('Guide')}</button>
            {/if}
            {#if sid && v && item.enabled && v.state !== 'not_in_build' && v.state !== 'not_installed'}
              {#if oauth(item)}
                {#if signingIn === sid}
                  <span class="quiet">{t('Waiting for your browser…')}</span>
                  <button onclick={() => (void (async () => (await getApi()).cancelSignIn())())}>{t('Cancel')}</button>
                {:else if v.state === 'connected'}
                  <button data-tour={focus ? 'conn.test' : undefined} onclick={() => act(sid, (api) => api.testConnection(sid))}>{t('Test')}</button>
                  {#if isOpen}<button onclick={() => act(sid, (api) => api.disconnectConnection(sid))}>{t('Sign out')}</button>{/if}
                {:else}
                  <button class="primary" data-tour={focus ? 'conn.signin' : undefined} onclick={() => signIn(sid)}>{v.state === 'expired' ? t('Sign in again') : t('Sign in')}</button>
                {/if}
              {:else if item.kind !== 'claude'}
                {#if v.state === 'connected' || v.state === 'expired'}
                  <button data-tour={focus ? 'conn.test' : undefined} onclick={() => act(sid, (api) => api.testConnection(sid))}>{t('Test')}</button>
                {/if}
              {/if}
            {/if}
          </div>
        </div>
        {#if tabsShown}
          <div class="accounts" role="tablist" aria-label={t('Accounts of {service}', { service: labelOf(first) })}>
            {#each g.ids as aid (aid)}
              {@const name = isOpen && draft?.id === aid ? draft.value.name : entryOf(aid)?.item.name}
              <button role="tab" class="account" aria-selected={aid === sid} onclick={() => pick(g, aid)}>{name || t('No name yet')}</button>
            {/each}
            {#if adding && draft}
              <button role="tab" class="account" aria-selected="true">{draft.value.name || t('New account')}</button>
            {/if}
          </div>
        {/if}
        {#if isOpen}{@render editor()}{/if}
      </article>
    {/each}
  {:else}
    <section class="adders" aria-label={t('New connection')}>
      {#if custom}
        <!-- your own API first, on one line (#92) -->
        <div class="custom">
          <div class="main">
            <strong>{custom.label}</strong>
            <span class="quiet">{custom.blurb}</span>
          </div>
          <button class="primary" data-tour="add-custom" onclick={() => add('custom')}>＋ {t('Add')}</button>
        </div>
      {/if}
      <div class="find">
        <input
          type="search"
          class="search"
          bind:value={query}
          placeholder={t('Search connectors')}
          aria-label={t('Search connectors')}
          data-tour="conn.search"
        />
        <label class="sort">
          <span class="quiet">{t('Sort')}</span>
          <select bind:value={sort} aria-label={t('Sort connectors')}>
            <option value="favourites">{t('Favourites first')}</option>
            <option value="name">{t('Name, A to Z')}</option>
            <option value="name_desc">{t('Name, Z to A')}</option>
            <option value="installed">{t('Installed first')}</option>
            <option value="not_installed">{t('Not installed first')}</option>
          </select>
        </label>
      </div>
      {#if catalogNote && catalogNote.kind === 'ok'}<div role="status"><Chip kind="ok" label={catalogNote.text} /></div>{/if}
      <!-- one list, built in and to download, like a store (#99); it scrolls inside its box -->
      <ul class="store" data-tour="conn.kinds" aria-label={t('Connectors')}>
        {#each shownRows as r (r.key)}
          {@const fav = isFav(r.key)}
          <li class="row" class:off={!r.installed}>
            <button
              class="star"
              class:on={fav}
              aria-pressed={fav}
              aria-label={fav ? t('Remove {name} from favourites', { name: r.name }) : t('Add {name} to favourites', { name: r.name })}
              title={fav ? t('Favourite') : t('Add to favourites')}
              onclick={() => toggleFavourite(r.key)}
            >{fav ? '★' : '☆'}</button>
            {#snippet about()}
              {@render logo(r.kind, r.packId, r.name, r.icon, 28)}
              <span class="text">
                <span class="name">
                  <strong>{r.name}</strong>
                  {#if r.category}<span class="quiet small">{r.category}</span>{/if}
                </span>
                <span class="quiet summary">{r.summary}</span>
              </span>
            {/snippet}
            {#if r.installed}
              <button class="add" data-tour={`add-${r.builtIn ? r.kind : `pack-${r.packId}`}`} onclick={() => add(r.kind, r.packId)}>{@render about()}</button>
            {:else}
              <div class="add">{@render about()}</div>
            {/if}
            <div class="side">
              {#if r.bundled}
                <span class="tag">{t('Comes with this copy')}</span>
              {:else if r.pack && !r.pack.signed}
                <Chip kind="warn" label={t('Not signed')} />
              {/if}
              {#if r.accounts > 0}
                <span class="quiet small">{r.accounts === 1 ? t('1 account') : t('{count} accounts', { count: r.accounts })}</span>
              {/if}
              {#if r.builtIn && !r.installed}
                <!-- nothing to download: it is in the program, installed at once and its card opened -->
                <button class="primary" data-tour={`add-${r.kind}`} aria-label={t('Install {name}', { name: r.name })} onclick={() => installService(r.kind)}>{t('Install')}</button>
              {:else if r.builtIn}
                <button
                  disabled={r.accounts > 0}
                  title={r.accounts > 0 ? t('Delete its accounts first to uninstall it') : undefined}
                  onclick={() => keepInstalled(installedServices.filter((k) => k !== r.kind))}
                >{t('Uninstall')}</button>
              {/if}
              {#if r.state === 'needs_newer'}
                <Chip kind="dbg" label={t('Needs a newer CargoFrame')} />
              {:else if (r.state === 'available' || r.state === 'update') && r.item}
                {@const it = r.item}
                <button class="primary" data-tour={`get-pack-${r.packId}`} disabled={catalogBusy !== null} onclick={() => download(it)}>
                  {catalogBusy === r.packId ? t('Downloading…') : r.state === 'update' ? t('Update to {version}', { version: it.version }) : t('Download')}
                </button>
              {/if}
              {#if r.pack && !r.bundled}
                {@const p = r.pack}
                {#if uninstalling === r.key}
                  <button class="danger" disabled={catalogBusy !== null} onclick={() => removePack(p)}>{t('Uninstall')}</button>
                  <button onclick={() => (uninstalling = null)}>{t('Keep')}</button>
                {:else}
                  <button
                    disabled={catalogBusy !== null}
                    title={r.accounts > 0 ? t('Its connections wait until it is downloaded again') : undefined}
                    onclick={() => (r.accounts > 0 ? (uninstalling = r.key) : removePack(p))}
                  >{catalogBusy === r.packId ? t('Uninstalling…') : t('Uninstall')}</button>
                {/if}
              {/if}
            </div>
          </li>
        {/each}
        {#if catalogBusy === 'list'}
          <li class="row note" role="status">{t('Asking for the connectors you can download…')}</li>
        {:else if catalog?.disabled}
          <li class="row note">{t('Your organisation does not allow downloading connectors.')}</li>
        {:else if catalog?.problem || (catalogNote && catalogNote.kind === 'err')}
          <li class="row note" role="alert">
            <Chip kind="err" label={catalogNote?.kind === 'err' ? catalogNote.text : catalog!.problem!} />
            <button class="link" onclick={showCatalog}>{t('Try again')}</button>
          </li>
        {:else if catalog && catalog.items.length === 0 && !query}
          <li class="row note">{t('No connector is offered for download yet.')}</li>
        {/if}
        {#if shownRows.length === 0 && query}
          <li class="row note">{t('No service matches “{query}”.', { query })}</li>
        {/if}
      </ul>
      {#if debugOn}
        <div><button class="link" onclick={loadFolder}>{t('Load a connector from a folder (debug mode)')}</button></div>
      {/if}
    </section>
  {/if}
</div>

<style>
  .page { display: grid; gap: 12px; }
  .locked { border: 0; padding: 0; margin: 0; display: grid; gap: 12px; }
  .empty, .card, .adders {
    background: var(--surface); border: 1px solid var(--border); border-radius: var(--radius); padding: 16px;
  }
  .empty, .adders { display: grid; gap: 10px; }
  .card { display: grid; gap: 14px; }
  .card.open { border-color: var(--accent); }
  /* the buttons stay on the right of the card, open or closed (#103) */
  .top { display: grid; grid-template-columns: minmax(0, 1fr) auto; gap: 16px; align-items: start; }
  .card.off .main { opacity: 0.6; }
  .sub { border-top: 1px solid var(--border); padding-top: 12px; }
  .saved { font-size: 12.5px; }
  .end { margin-left: auto; display: flex; gap: 8px; align-items: center; }
  .plus { font-size: 16px; line-height: 1; min-width: 34px; }
  .accounts { display: flex; gap: 2px; flex-wrap: wrap; border-bottom: 1px solid var(--border); margin-top: -4px; }
  .account {
    background: none; border: 0; border-bottom: 2px solid transparent; border-radius: 0; padding: 6px 12px;
    max-width: 220px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--quiet);
  }
  .account[aria-selected='true'] { border-bottom-color: var(--accent); color: var(--text); font-weight: 600; }
  /* the tabs' line is the editor's top edge */
  .accounts + .editor { border-top: 0; padding-top: 4px; }
  .custom {
    display: flex; gap: 12px; align-items: center; justify-content: space-between; flex-wrap: wrap;
    padding: 10px 12px; border: 1px solid var(--border); border-radius: var(--radius-sm);
  }
  .custom .main { display: grid; gap: 2px; min-width: 0; }
  .search { width: 100%; box-sizing: border-box; }
  .main { display: grid; gap: 6px; min-width: 0; }
  .head { display: flex; gap: 10px; align-items: center; flex-wrap: wrap; }
  .actions { display: flex; gap: 8px; align-items: center; justify-content: flex-end; flex-wrap: wrap; align-self: start; max-width: 46ch; }
  .find { display: flex; gap: 10px; align-items: center; }
  .find .search { flex: 1; min-width: 0; }
  .sort { display: flex; gap: 6px; align-items: center; flex: none; font-size: 13px; }
  .store {
    list-style: none; margin: 0; padding: 0; display: grid; align-content: start;
    border: 1px solid var(--border); border-radius: var(--radius-sm);
    max-height: max(260px, calc(100vh - 330px)); overflow-y: auto; overscroll-behavior: contain;
  }
  .row {
    display: grid; grid-template-columns: auto minmax(0, 1fr) auto; gap: 10px; align-items: center;
    padding: 8px 12px; border-bottom: 1px solid var(--border); min-width: 0;
  }
  .row:last-child { border-bottom: 0; }
  .row:hover { background: var(--surface-2); }
  .row.note { display: flex; gap: 10px; flex-wrap: wrap; font-size: 13px; color: var(--quiet); }
  .row.note:hover { background: none; }
  .star { background: none; border: 0; padding: 2px 4px; font-size: 18px; line-height: 1; color: var(--quiet); cursor: pointer; }
  .star.on { color: #d4a017; }
  .add {
    display: flex; gap: 12px; align-items: center; min-width: 0; text-align: left;
    background: none; border: 0; padding: 0; color: inherit; font: inherit;
  }
  button.add { cursor: pointer; }
  .icon { flex: none; width: 28px; height: 28px; border-radius: 6px; }
  .mono { display: grid; place-items: center; color: var(--on-kind); font-weight: 700; font-size: 14px; }
  .text { display: grid; gap: 2px; min-width: 0; }
  .summary { font-size: 12.5px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .name { display: flex; gap: 8px; align-items: baseline; flex-wrap: wrap; min-width: 0; }
  .side { display: flex; gap: 6px; align-items: center; justify-content: flex-end; flex-wrap: wrap; }
  .tag { font-size: 12px; padding: 2px 8px; border-radius: 999px; border: 1px solid var(--border-strong); color: var(--quiet); white-space: nowrap; }
  .small { font-size: 12px; }
  .link { background: none; border: 0; padding: 0; color: var(--accent-text); text-decoration: underline; cursor: pointer; justify-self: start; }
  .editor { display: grid; gap: 14px; border-top: 1px solid var(--border); padding-top: 14px; }
  .buttons { display: flex; gap: 8px; align-items: center; }
  .error { color: var(--err-text); font-size: 13px; }
  .danger { border-color: var(--err); background: color-mix(in srgb, var(--err) 14%, transparent); }
  .problem {
    display: flex; gap: 10px; align-items: center; flex-wrap: wrap; padding: 10px 12px;
    border: 1px solid var(--err); border-radius: var(--radius);
    background: color-mix(in srgb, var(--err) 10%, transparent);
  }
</style>

<script lang="ts">
  // The Connections page, in two tabs (#92): the connections made, each a card that opens in
  // place to change its settings, saved as they are typed (#91), with its own Guide (#96); and
  // New connection, every service this copy can send to, to search.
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

  const KINDS: { kind: ServiceKind; label: string; blurb: string }[] = [
    { kind: 'jira', label: t('Jira'), blurb: t('Create an issue or comment on one, with the screenshot attached.') },
    { kind: 'github', label: 'GitHub', blurb: t('Open an issue in a repository, or comment on one, with the screenshot shown in it.') },
    { kind: 'notion', label: 'Notion', blurb: t('Add a page to a Notion database, with its tags, the text, the screenshot and the files. Needs only an integration’s secret.') },
    { kind: 'google', label: t('Google'), blurb: t('Save the screenshot and files to Drive, and optionally log a row in a sheet.') },
    { kind: 'reddit', label: t('Reddit'), blurb: t('Post the screenshot to a subreddit you choose.') },
    { kind: 'claude', label: t('Claude'), blurb: t('Open a chat and paste the screenshot, the ticked files and your message into it.') },
    { kind: 'slack', label: t('Slack'), blurb: t('Post a message with the screenshot and files into a channel or thread.') },
    { kind: 'discord', label: t('Discord'), blurb: t('Post a message with the screenshot and files into a channel, thread or forum.') },
    { kind: 'teams', label: t('Teams'), blurb: t('Post a message with the screenshot into a chat, channel or channel thread, as you.') },
    { kind: 'x', label: 'X', blurb: t('Post the screenshot with a short text to your X account.') },
    { kind: 'bluesky', label: t('Bluesky'), blurb: t('Post the screenshot with a short text to your Bluesky account. Needs only an app password.') },
    { kind: 'instagram', label: t('Instagram'), blurb: t('Post the screenshot with a caption to your Instagram professional account.') },
    { kind: 'custom', label: t('Custom API'), blurb: t('Send to any web service that has an HTTP API.') },
  ];
  // a company build can leave services out: only the ones this copy has are offered
  let built = $state<ServiceKind[] | null>(null);
  const offered = $derived(built ? KINDS.filter((k) => built!.includes(k.kind)) : KINDS);
  /** Your own API, on its own line above the search; the services below it, as searched. */
  const custom = $derived(offered.find((k) => k.kind === 'custom'));
  const fold = (s: string) => s.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase();
  const matches = (text: string) => fold(query).split(/\s+/).filter(Boolean).every((w) => fold(text).includes(w));
  const found = $derived(offered.filter((k) => k.kind !== 'custom' && matches(`${k.label} ${k.kind} ${k.blurb}`)));

  // ----- downloaded connectors -----
  /** The downloaded connectors on this computer. */
  const packs = $derived<PackView[]>(view?.packs ?? []);
  const packOf = (id: string | null | undefined): PackView | null => packs.find((p) => p.id === id) ?? null;
  const foundPacks = $derived(packs.filter((p) => p.allowed && matches(`${p.name} ${p.category} ${p.summary}`)));
  /** The catalog, once the person asked for it (or as last downloaded). */
  let catalog = $state<CatalogView | null>(null);
  let catalogBusy = $state<string | null>(null);
  let catalogNote = $state<{ kind: 'ok' | 'err'; text: string } | null>(null);
  /** What the catalog offers that is not on this computer yet (or has a newer version). */
  const toDownload = $derived(
    (catalog?.items ?? []).filter((i) => i.state !== 'installed' && matches(`${i.name} ${i.category} ${i.summary}`)),
  );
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
      catalog = await api.connectorCatalog();
      await refresh();
    } catch (e) {
      catalogNote = { kind: 'err', text: String(e) };
    }
    catalogBusy = null;
  }
  async function removePack(p: PackView) {
    catalogBusy = p.id;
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
    const api = await getApi();
    debugOn = (await api.getGeneral().catch(() => null))?.debug ?? false;
    // the list as last downloaded: nothing goes to the network until the person asks
    catalog = await api.connectorCatalog().catch(() => null);
    if (catalog && !catalog.fetched) catalog = null;
    await refresh();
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
    void open(null, blank(kind, packId)).then(() => {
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
    await act(id, async (api) => {
      await api.deleteItem('connection', id);
    });
    confirming = null;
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

  const labelOf = (c: Connection) => (c.kind === 'pack' ? packOf(c.pack)?.name ?? c.pack : KINDS.find((k) => k.kind === c.kind)?.label ?? c.kind);
  /** The person's connections, for a downloaded connector that borrows one's sign-in. */
  const others = $derived(items.items.map((e) => ({ id: e.id, name: e.item.name, kind: e.item.kind })));
  /** The card whose buttons the guides point at: the open one, else the last open. */
  const focusId = $derived(draft?.id ?? lastId);
</script>

<svelte:document onpointerdown={onPointer} />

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
      <div class="buttons">
        <button class="primary" type="submit" data-tour="conn.done" disabled={busy && !draft.id}>{t('Done')}</button>
        {#if draft.id === null}<button type="button" onclick={cancel}>{t('Cancel')}</button>{/if}
        <span class="quiet saved" role="status" aria-live="polite">
          {#if draftManaged}{''}{:else if busy}{t('Saving…')}{:else if draft.id && !formError}{t('Saved as you type')}{/if}
        </span>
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

    {#if draft && draft.id === null}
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

    {#each items.items as { id, item, managed } (id)}
      {@const v = viewOf(id)}
      {@const isOpen = draft?.id === id}
      {@const focus = focusId === id}
      <article class="card" class:open={isOpen} class:off={!item.enabled}>
        <div class="top">
          <div class="main">
            <div class="head">
              <h2>{isOpen && draft ? draft.value.name || item.name : item.name}</h2>
              <span class="quiet">{v?.kind_label ?? item.kind}</span>
              {#if v}{@const chip = stateChip(v, item)}<Chip kind={chip.kind} label={chip.label} />{/if}
            </div>
            {#if v?.describe.summary && !isOpen}<p class="quiet">{v.describe.summary}</p>{/if}
            {#if messages[id]}
              <div role="status"><Chip kind={messages[id]!.kind} label={messages[id]!.text} /></div>
            {/if}
          </div>
          <!-- Edit, Guide, Test (or Sign in), Delete (#96) -->
          <div class="actions">
            {#if !isOpen}
              {#if managed}
                <Managed />
                {#if !oauth(item) && item.kind !== 'claude'}
                  <!-- its settings are the organisation's, the token is the person's own -->
                  <button onclick={() => edit(id, item)}>{t('Your token')}</button>
                {/if}
              {:else}
                <button onclick={() => edit(id, item)}>{t('Edit')}</button>
              {/if}
            {/if}
            {#if tourOf(item) && !managed}
              <button onclick={() => guideFor(id, item)}>{t('Guide')}</button>
            {/if}
            {#if v && item.enabled && v.state !== 'not_in_build' && v.state !== 'not_installed'}
              {#if oauth(item)}
                {#if signingIn === id}
                  <span class="quiet">{t('Waiting for your browser…')}</span>
                  <button onclick={() => (void (async () => (await getApi()).cancelSignIn())())}>{t('Cancel')}</button>
                {:else if v.state === 'connected'}
                  <button data-tour={focus ? 'conn.test' : undefined} onclick={() => act(id, (api) => api.testConnection(id))}>{t('Test')}</button>
                  <button onclick={() => act(id, (api) => api.disconnectConnection(id))}>{t('Sign out')}</button>
                {:else}
                  <button class="primary" data-tour={focus ? 'conn.signin' : undefined} onclick={() => signIn(id)}>{v.state === 'expired' ? t('Sign in again') : t('Sign in')}</button>
                {/if}
              {:else if item.kind !== 'claude'}
                {#if v.state === 'connected' || v.state === 'expired'}
                  <button data-tour={focus ? 'conn.test' : undefined} onclick={() => act(id, (api) => api.testConnection(id))}>{t('Test')}</button>
                {/if}
              {/if}
            {/if}
            {#if !managed}
              {#if confirming === id}
                <button class="danger" onclick={() => remove(id)}>{t('Delete for good')}</button>
                <button onclick={() => (confirming = null)}>{t('Keep')}</button>
              {:else}
                <button onclick={() => (confirming = id)}>{t('Delete')}</button>
              {/if}
            {/if}
          </div>
        </div>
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
      <input
        type="search"
        class="search"
        bind:value={query}
        placeholder={t('Search existing connectors')}
        aria-label={t('Search existing connectors')}
        data-tour="conn.search"
      />
      <div class="kinds" data-tour="conn.kinds">
        {#each found as k (k.kind)}
          <button class="kind" data-tour={`add-${k.kind}`} onclick={() => add(k.kind)}>
            <strong>{k.label}</strong>
            <span class="quiet">{k.blurb}</span>
          </button>
        {/each}
      </div>
      {#if foundPacks.length > 0}
        <h3 class="sub-title">{t('Downloaded connectors')}</h3>
        <div class="kinds" data-tour="conn.packs">
          {#each foundPacks as p (p.id)}
            <div class="kind pack">
              <button class="add" data-tour={`add-pack-${p.id}`} onclick={() => add('pack', p.id)}>
                <span class="name">
                  {#if p.icon}<img src={iconSrc(p.icon)} alt="" width="18" height="18" />{/if}
                  <strong>{p.name}</strong>
                  {#if !p.signed}<Chip kind="warn" label={t('Not signed')} />{/if}
                </span>
                <span class="quiet">{p.summary}</span>
              </button>
              <button class="link" disabled={catalogBusy === p.id} onclick={() => removePack(p)}>{t('Remove')}</button>
            </div>
          {/each}
        </div>
      {/if}
      {#if found.length === 0 && foundPacks.length === 0 && toDownload.length === 0}<p class="quiet">{t('No service matches “{query}”.', { query })}</p>{/if}

      <div class="catalog" data-tour="conn.catalog">
        <h3 class="sub-title">{t('More connectors to download')}</h3>
        {#if catalog?.disabled}
          <p class="quiet">{t('Your organisation does not allow downloading connectors.')}</p>
        {:else if !catalog}
          <p class="quiet">
            {t('GitLab, Azure DevOps, Linear, Trello, Asana and more, kept by the CargoFrame project and downloaded when you pick one. The list is asked for only when you press the button.')}
          </p>
          <div><button onclick={showCatalog} disabled={catalogBusy === 'list'}>{catalogBusy === 'list' ? t('Asking…') : t('Show connectors to download')}</button></div>
        {:else}
          <div class="kinds">
            {#each toDownload as item (item.id)}
              <div class="kind pack">
                <span class="name">
                  {#if item.icon}<img src={iconSrc(item.icon)} alt="" width="18" height="18" />{/if}
                  <strong>{item.name}</strong>
                  {#if item.category}<span class="quiet small">{item.category}</span>{/if}
                </span>
                <span class="quiet">{item.summary}</span>
                {#if item.state === 'needs_newer'}
                  <Chip kind="dbg" label={t('Needs a newer CargoFrame')} />
                {:else if item.state === 'not_allowed'}
                  <Chip kind="dbg" label={t('Not allowed by your organisation')} />
                {:else}
                  <div>
                    <button class="primary" data-tour={`get-pack-${item.id}`} disabled={catalogBusy !== null} onclick={() => download(item)}>
                      {catalogBusy === item.id ? t('Downloading…') : item.state === 'update' ? t('Update to {version}', { version: item.version }) : t('Download')}
                    </button>
                  </div>
                {/if}
              </div>
            {/each}
          </div>
          {#if toDownload.length === 0 && !catalogNote}<p class="quiet">{t('Every connector of the list is on this computer.')}</p>{/if}
          <div><button class="link" onclick={showCatalog} disabled={catalogBusy !== null}>{t('Look again')}</button></div>
        {/if}
        {#if catalogNote}<div role="status"><Chip kind={catalogNote.kind} label={catalogNote.text} /></div>{/if}
        {#if debugOn}
          <div><button class="link" onclick={loadFolder}>{t('Load a connector from a folder (debug mode)')}</button></div>
        {/if}
      </div>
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
  .top { display: flex; gap: 16px; justify-content: space-between; flex-wrap: wrap; }
  .card.off .main { opacity: 0.6; }
  .sub { border-top: 1px solid var(--border); padding-top: 12px; }
  .saved { font-size: 12.5px; margin-left: auto; }
  .custom {
    display: flex; gap: 12px; align-items: center; justify-content: space-between; flex-wrap: wrap;
    padding: 10px 12px; border: 1px solid var(--border); border-radius: var(--radius-sm);
  }
  .custom .main { display: grid; gap: 2px; min-width: 0; }
  .search { width: 100%; box-sizing: border-box; }
  .main { display: grid; gap: 6px; min-width: 0; }
  .head { display: flex; gap: 10px; align-items: center; flex-wrap: wrap; }
  .actions { display: flex; gap: 8px; align-items: center; flex-wrap: wrap; align-self: start; }
  .kinds { display: grid; grid-template-columns: repeat(auto-fill, minmax(200px, 1fr)); gap: 8px; }
  .kind { display: grid; gap: 4px; text-align: left; padding: 10px 12px; }
  .kind .quiet { font-size: 12.5px; }
  .kind.pack { display: grid; gap: 6px; align-content: start; border: 1px solid var(--border); border-radius: var(--radius-sm); padding: 10px 12px; }
  .kind.pack .add { display: grid; gap: 4px; text-align: left; padding: 0; border: 0; background: none; }
  .name { display: flex; gap: 8px; align-items: center; flex-wrap: wrap; min-width: 0; }
  .name img { flex: none; }
  .small { font-size: 12px; }
  .sub-title { font-size: 13px; margin: 6px 0 0; }
  .catalog { display: grid; gap: 8px; border-top: 1px solid var(--border); padding-top: 10px; }
  .link { background: none; border: 0; padding: 0; color: var(--accent); text-decoration: underline; cursor: pointer; justify-self: start; }
  .editor { display: grid; gap: 14px; border-top: 1px solid var(--border); padding-top: 14px; }
  .buttons { display: flex; gap: 8px; align-items: center; }
  .error { color: var(--err); font-size: 13px; }
  .danger { border-color: var(--err); background: color-mix(in srgb, var(--err) 14%, transparent); }
  .problem {
    display: flex; gap: 10px; align-items: center; flex-wrap: wrap; padding: 10px 12px;
    border: 1px solid var(--err); border-radius: var(--radius);
    background: color-mix(in srgb, var(--err) 10%, transparent);
  }
</style>

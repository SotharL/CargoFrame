import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import Connections from './Connections.svelte';
import { setApiForTests, type Api } from '../../lib/ipc';
import { memoryApi } from '../../lib/memoryApi';
import { go } from '../route.svelte';

let api: Api;

beforeEach(() => {
  api = memoryApi();
  setApiForTests(api);
  // the tab follows the address, which one test leaves for the next
  go('connections');
});
afterEach(() => {
  cleanup();
  setApiForTests(undefined);
});

async function addJira() {
  render(Connections);
  await fireEvent.click(await screen.findByRole('button', { name: 'Install Jira' }));
  await fireEvent.input(await screen.findByLabelText('Jira address'), { target: { value: 'https://acme.atlassian.net' } });
  await fireEvent.input(screen.getByLabelText('Account e-mail'), { target: { value: 'me@example.com' } });
  // no Save button: it saves itself as it is typed
}

describe('Connections page', () => {
  it('saves a connection (a live form value, not a plain object) and asks for its token', async () => {
    await addJira();
    expect(await screen.findByText('Saved. Now add the token below.')).toBeTruthy();
    expect(screen.getByText('Needs its token')).toBeTruthy();
    const saved = await api.listItems('connection');
    expect(saved.items).toHaveLength(1);
  });

  it('stores the token and never shows it again; the connection becomes ready', async () => {
    await addJira();
    const box = await screen.findByPlaceholderText('Paste it here');
    await fireEvent.input(box, { target: { value: 'tok-secret' } });
    await fireEvent.click(screen.getByRole('button', { name: 'Save API token' }));
    expect(await screen.findByText("Stored in your system's password store")).toBeTruthy();
    expect(screen.queryByDisplayValue('tok-secret')).toBeNull();
    expect(document.body.textContent).not.toContain('tok-secret');
    const view = await api.listConnections();
    expect(view.items[0]!.secrets.every((s) => s.stored)).toBe(true);
    await fireEvent.click(screen.getByRole('button', { name: 'Done' }));
    expect(await screen.findByText('Connected')).toBeTruthy();
  });

  it('pressing Enter in the token box stores the token instead of saving the connection form', async () => {
    await addJira();
    const box = await screen.findByPlaceholderText('Paste it here');
    await fireEvent.input(box, { target: { value: 'tok-2' } });
    await fireEvent.keyDown(box, { key: 'Enter' });
    expect(await screen.findByText("Stored in your system's password store")).toBeTruthy();
  });

  it('keeps Claude chats on the page once a Claude connection exists', async () => {
    render(Connections);
    await fireEvent.click(await screen.findByRole('button', { name: 'Install Claude' }));
    await waitFor(() => expect(screen.getByText('Claude chats')).toBeTruthy());
  });

  it('adds a Teams connection: app registration steps, the app id, then a browser sign-in', async () => {
    render(Connections);
    await fireEvent.click(await screen.findByRole('button', { name: 'Install Teams' }));
    // The steps for registering the app are on the form, with what to give it.
    const steps = screen.getByText('How to register the app').closest('details')!;
    for (const word of ['http://localhost', 'ChatMessage.Send', 'ChannelMessage.Send', 'Chat.ReadBasic', 'Files.ReadWrite.All', 'public client flows']) {
      expect(steps.textContent).toContain(word);
    }
    // There is no token to paste: the person signs in with the browser.
    expect(screen.queryByText('Needs its token')).toBeNull();
    const id = screen.getByLabelText('Application (client) ID');
    await fireEvent.input(id, { target: { value: '3f2a1b4c-5d6e-4f70-8a9b-0c1d2e3f4a5b' } });
    expect((screen.getByLabelText('Directory') as HTMLInputElement).value).toBe('organizations');

    expect(await screen.findByText('Not signed in')).toBeTruthy();
    await fireEvent.click(screen.getByRole('button', { name: 'Sign in' }));
    expect(await screen.findByText('Connected')).toBeTruthy();
    const saved = await api.listItems('connection');
    expect(saved.items[0]!.item).toMatchObject({
      kind: 'teams',
      name: 'Teams',
      client_id: '3f2a1b4c-5d6e-4f70-8a9b-0c1d2e3f4a5b',
      tenant: 'organizations',
    });
  });

  it('adds a Discord connection with a webhook: no bot, a link per channel, then it is ready', async () => {
    render(Connections);
    await fireEvent.click(await screen.findByRole('button', { name: 'Install Discord' }));
    // The easy way is the one shown first, with the steps to make a webhook.
    const steps = screen.getByText('How to make a webhook').closest('details')!;
    for (const word of ['Copy Webhook URL', 'Manage Webhooks', 'Forums work too']) {
      expect(steps.textContent).toContain(word);
    }
    expect(screen.queryByLabelText('Bot token')).toBeNull();
    await fireEvent.click(screen.getByRole('button', { name: 'Add a channel' }));
    await fireEvent.input(screen.getByPlaceholderText('bugs'), { target: { value: 'bugs' } });
    expect(await screen.findByText('Saved. Now add a channel and paste its webhook link.')).toBeTruthy();
    expect(screen.getByText('Needs a webhook link')).toBeTruthy();

    const box = await screen.findByLabelText('Webhook link');
    await fireEvent.input(box, { target: { value: 'https://discord.com/api/webhooks/1/secret-part' } });
    await fireEvent.click(screen.getByRole('button', { name: 'Save Webhook link' }));
    expect(await screen.findByText("Stored in your system's password store")).toBeTruthy();
    expect(document.body.textContent).not.toContain('secret-part');
    await fireEvent.click(screen.getByRole('button', { name: 'Done' }));
    expect(await screen.findByText('Connected')).toBeTruthy();
    const saved = await api.listItems('connection');
    expect(saved.items[0]!.item).toMatchObject({
      kind: 'discord',
      name: 'Discord',
      enabled: true,
      mode: 'webhook',
      hooks: [{ slot: 0, name: 'bugs' }],
    });
  });

  it('adds a Discord bot: the steps, a bot token, then it is ready', async () => {
    render(Connections);
    await fireEvent.click(await screen.findByRole('button', { name: 'Install Discord' }));
    await fireEvent.click(screen.getByRole('radio', { name: 'Bot (advanced)' }));
    const steps = screen.getByText('How to get the token').closest('details')!;
    for (const word of ['Reset Token', 'Attach Files', 'Create Public', 'URL Generator']) {
      expect(steps.textContent).toContain(word);
    }
    expect(await screen.findByText('Saved. Now add the token below.')).toBeTruthy();
    const box = await screen.findByLabelText('Bot token');
    await fireEvent.input(box, { target: { value: 'discord-secret' } });
    await fireEvent.click(screen.getByRole('button', { name: 'Save Bot token' }));
    expect(await screen.findByText("Stored in your system's password store")).toBeTruthy();
    expect(document.body.textContent).not.toContain('discord-secret');
    await fireEvent.click(screen.getByRole('button', { name: 'Done' }));
    expect(await screen.findByText('Connected')).toBeTruthy();
    const saved = await api.listItems('connection');
    expect(saved.items[0]!.item).toMatchObject({ kind: 'discord', name: 'Discord', enabled: true, mode: 'bot' });
  });

  it('adds a Slack connection: setup steps, then a bot token, then it is ready', async () => {
    render(Connections);
    await fireEvent.click(await screen.findByRole('button', { name: 'Install Slack' }));
    // The steps for getting a token are on the form, with the scopes to give the app.
    const steps = screen.getByText('How to get the token').closest('details')!;
    for (const scope of ['chat:write', 'files:write', 'channels:read', 'groups:read']) {
      expect(steps.textContent).toContain(scope);
    }
    expect(steps.textContent).toContain('/invite @');

    expect(await screen.findByText('Saved. Now add the token below.')).toBeTruthy();
    expect(screen.getByText('Needs its token')).toBeTruthy();
    const box = await screen.findByLabelText('Bot token (starts with xoxb-)');
    await fireEvent.input(box, { target: { value: 'xoxb-secret' } });
    await fireEvent.click(screen.getByRole('button', { name: 'Save Bot token (starts with xoxb-)' }));
    expect(await screen.findByText("Stored in your system's password store")).toBeTruthy();
    expect(document.body.textContent).not.toContain('xoxb-secret');

    await fireEvent.click(screen.getByRole('button', { name: 'Done' }));
    expect(await screen.findByText('Connected')).toBeTruthy();
    expect(screen.getByRole('button', { name: 'Test' })).toBeTruthy();
    const saved = await api.listItems('connection');
    expect(saved.items[0]!.item).toMatchObject({ kind: 'slack', name: 'Slack', enabled: true });
  });
  it('puts a button to the page where each secret is obtained beside its box', async () => {
    const opened: string[] = [];
    api = memoryApi();
    api.openLink = async (url) => void opened.push(url);
    setApiForTests(api);
    render(Connections);
    await fireEvent.click(await screen.findByRole('button', { name: 'Install Slack' }));
    await screen.findByLabelText('Bot token (starts with xoxb-)');
    await fireEvent.click(screen.getByRole('button', { name: /Open Slack apps/ }));
    expect(opened).toEqual(['https://api.slack.com/apps']);
  });

  it('puts the same button beside an app id', async () => {
    render(Connections);
    await fireEvent.click(await screen.findByRole('button', { name: 'Install Teams' }));
    expect(screen.getByRole('button', { name: /Open app registrations/ })).toBeTruthy();
  });

  it('adds an X connection: the app steps, the Client ID, then a browser sign-in', async () => {
    render(Connections);
    await fireEvent.click(await screen.findByRole('button', { name: 'Install X' }));
    const steps = screen.getByText('How to make the app').closest('details')!;
    for (const word of ['Read and write', 'Native App', 'http://127.0.0.1:53683/callback']) expect(steps.textContent).toContain(word);
    await fireEvent.input(screen.getByLabelText('Client ID'), { target: { value: 'abc123' } });
    expect(await screen.findByText('Not signed in')).toBeTruthy();
    const saved = await api.listItems('connection');
    expect(saved.items[0]!.item).toMatchObject({ kind: 'x', client_id: 'abc123', redirect_port: 53683 });
  });

  it('adds a Bluesky connection: the handle, then an app password', async () => {
    render(Connections);
    await fireEvent.click(await screen.findByRole('button', { name: 'Install Bluesky' }));
    await fireEvent.input(screen.getByLabelText('Handle'), { target: { value: 'jane.bsky.social' } });
    expect(await screen.findByText('Saved. Now add the token below.')).toBeTruthy();
    expect(screen.getByText('App password')).toBeTruthy();
    expect(screen.getByRole('button', { name: /Make an app password/ })).toBeTruthy();
  });

  it('adds an Instagram connection: the two addresses, and the key box only when a header is named', async () => {
    render(Connections);
    await fireEvent.click(await screen.findByRole('button', { name: 'Install Instagram' }));
    await fireEvent.input(screen.getByLabelText('Upload address'), { target: { value: 'https://up.example.com/{name}' } });
    await fireEvent.input(screen.getByLabelText('Public address'), { target: { value: 'https://cdn.example.com/{name}' } });
    expect(await screen.findByText('Access token')).toBeTruthy();
    expect(screen.queryByText('Key of the picture server')).toBeNull();
  });

  it('offers only the services this copy of CargoFrame was built with', async () => {
    setApiForTests(memoryApi({ connectors: ['jira', 'teams'] }));
    render(Connections);
    await screen.findByRole('button', { name: 'Install Jira' });
    const offered = screen.getAllByRole('button', { name: /^Install / }).map((b) => b.getAttribute('aria-label'));
    expect(offered).toEqual(['Install Jira', 'Install Teams']);
  });
});


describe('Connections in two tabs, each card opening in place (#91, #92, #96)', () => {
  async function jiraCard() {
    await api.saveItem('connection', 'work', {
      kind: 'jira', name: 'Work Jira', enabled: true, site_url: 'https://acme.atlassian.net', auth: 'api_token', email: 'me@example.com', client_id: '', redirect_port: 53683,
    });
    render(Connections);
    return screen.findByText('Work Jira');
  }

  it('opens on New connection when there is none, with your own API first and a search', async () => {
    render(Connections);
    const tab = await screen.findByRole('tab', { name: /New connection/ });
    await waitFor(() => expect(tab.getAttribute('aria-selected')).toBe('true'));
    const region = screen.getByRole('region', { name: 'New connection' });
    expect(region.querySelector('.custom')?.textContent).toContain('Custom API');
    await fireEvent.input(screen.getByPlaceholderText('Search connectors'), { target: { value: 'notion' } });
    expect([...region.querySelectorAll('.store strong')].map((b) => b.textContent)).toEqual(['Notion']);
    await fireEvent.input(screen.getByPlaceholderText('Search connectors'), { target: { value: 'zzz' } });
    expect(screen.getByText('No service matches “zzz”.')).toBeTruthy();
  });

  it('starts on the connections made, and adding one opens its card there', async () => {
    await jiraCard();
    expect(screen.getByRole('tab', { name: /Connections/ }).getAttribute('aria-selected')).toBe('true');
    await fireEvent.click(screen.getByRole('tab', { name: /New connection/ }));
    await fireEvent.click(await screen.findByRole('button', { name: 'Install Slack' }));
    expect(screen.getByRole('tab', { name: /Connections/ }).getAttribute('aria-selected')).toBe('true');
    expect(await screen.findByLabelText('Bot token (starts with xoxb-)')).toBeTruthy();
  });

  it('edits a card in place, saved as it is typed, closed by Done or a click elsewhere', async () => {
    await jiraCard();
    const card = screen.getByText('Work Jira').closest('article')!;
    // closed: only Edit (and Test once it can be tested); open: ＋ and Guide in Edit's place (#103)
    const names = () => [...card.querySelectorAll('.actions button')].map((b) => b.getAttribute('aria-label') ?? b.textContent);
    expect(names()).toEqual(['Edit']);
    await fireEvent.click(screen.getByRole('button', { name: 'Edit' }));
    expect(card.classList.contains('open')).toBe(true);
    expect(names()).toEqual(['Add account', 'Guide']);
    // Done, then how it is saved, then Delete at the far end
    const bottom = [...card.querySelectorAll('.buttons > button, .buttons > span')].map((b) => b.textContent?.trim());
    expect(bottom).toEqual(['Done', 'Saved as you type', 'Delete']);
    await fireEvent.input(screen.getByLabelText('Account e-mail'), { target: { value: 'new@example.com' } });
    await waitFor(async () => expect((await api.listItems('connection')).items[0]!.item).toMatchObject({ email: 'new@example.com' }));
    await fireEvent.click(screen.getByRole('button', { name: 'Done' }));
    await waitFor(() => expect(card.classList.contains('open')).toBe(false));
    // opened again, a click outside it closes it
    await fireEvent.click(screen.getByRole('button', { name: 'Edit' }));
    await fireEvent.pointerDown(document.body);
    await waitFor(() => expect(card.classList.contains('open')).toBe(false));
  });

  it('keeps Claude chats inside the Claude card', async () => {
    render(Connections);
    await fireEvent.click(await screen.findByRole('button', { name: 'Install Claude' }));
    const chats = await screen.findByText('Claude chats');
    expect(chats.closest('article.card.open')).toBeTruthy();
  });

  it('a card\'s Guide opens it and walks through its own service', async () => {
    const { guide, stopTour } = await import('../guide/tourState.svelte');
    await jiraCard();
    expect(screen.queryByRole('button', { name: 'Guide' })).toBeNull();
    await fireEvent.click(screen.getByRole('button', { name: 'Edit' }));
    await fireEvent.click(screen.getByRole('button', { name: 'Guide' }));
    expect(guide.tour?.id).toBe('connect-jira');
    expect(guide.index).toBe(1);
    expect(screen.getByText('Work Jira').closest('article')!.classList.contains('open')).toBe(true);
    stopTour();
  });
});

describe('Connections the organisation provides', () => {
  it('hides adding new ones when the policy says so, and locks theirs', async () => {
    const org = memoryApi({ managed: ['company'], policy: { services: [], check_updates: null, debug_mode: null, own_connections: false, connector_catalog: '', catalog_keys: [] } });
    await org.saveItem('connection', 'company', {
      kind: 'jira', name: 'Company Jira', enabled: true, site_url: 'https://acme.atlassian.net', auth: 'api_token', email: 'me@example.com', client_id: '', redirect_port: 53683,
    });
    setApiForTests(org);
    render(Connections);
    await screen.findByText('Company Jira');
    expect(screen.getByText(/Your organisation provides the connections/)).toBeTruthy();
    expect(screen.queryByRole('button', { name: /^Delete$/ })).toBeNull();
    await fireEvent.click(screen.getByRole('button', { name: 'Your token' }));
    expect(screen.queryByRole('tab', { name: /New connection/ })).toBeNull();
    expect(screen.getByLabelText('Jira address').matches(':disabled')).toBe(true);
    expect(screen.getAllByLabelText(/API token/).some((e) => !e.matches(':disabled'))).toBe(true);
  });

  it('asks for the connectors to download when New connection opens, then adds a connection of one', async () => {
    go('connections', 'new');
    render(Connections);
    // one list: the built-in services and the ones to download, side by side (#99)
    expect(await screen.findByText('GitLab')).toBeTruthy();
    expect(screen.getByRole('button', { name: 'Install Jira' })).toBeTruthy();
    await fireEvent.click(screen.getAllByRole('button', { name: 'Download' })[0]!);
    expect(await screen.findByText('GitLab is ready')).toBeTruthy();
    // it can now be set up, with its own settings and token
    await fireEvent.click(await screen.findByRole('button', { name: /GitLab Issue tracker Opens an issue/ }));
    expect(await screen.findByLabelText('Address *')).toBeTruthy();
    expect(await screen.findByText('Saved. Now add the token below.')).toBeTruthy();
    const view = await api.listConnections();
    expect(view.items[0]!.kind).toBe('pack');
    expect(view.items[0]!.service).toBe('pack:gitlab');
    // removing the connector leaves the connection waiting for it
    await api.removeConnector('gitlab');
    expect((await api.listConnections()).items[0]!.state).toBe('not_installed');
  });
});

describe('New connection as a store (#99)', () => {
  const names = () => [...document.querySelectorAll('.store .row strong')].map((e) => e.textContent);

  it('sorts by name either way, installed first, and favourites first, kept in the settings', async () => {
    api = memoryApi({ general: { installed_services: ['slack'] } });
    setApiForTests(api);
    go('connections', 'new');
    render(Connections);
    await screen.findByText('GitLab');
    const sort = screen.getByLabelText('Sort connectors');
    await fireEvent.change(sort, { target: { value: 'name' } });
    const az = names();
    expect(az).toEqual([...az].sort((a, b) => a!.localeCompare(b!, undefined, { sensitivity: 'base' })));
    await fireEvent.change(sort, { target: { value: 'name_desc' } });
    expect(names()).toEqual([...az].reverse());
    await fireEvent.change(sort, { target: { value: 'installed' } });
    expect(names()[0]).toBe('Slack');
    await fireEvent.change(sort, { target: { value: 'not_installed' } });
    expect(names()[names().length - 1]).toBe('Slack');
    await fireEvent.change(sort, { target: { value: 'favourites' } });
    await fireEvent.click(screen.getByRole('button', { name: 'Add Jira to favourites' }));
    expect(names()[0]).toBe('Jira');
    await waitFor(async () => expect((await api.getGeneral()).favourite_connectors).toEqual(['jira']));
    expect(screen.getByRole('button', { name: 'Remove Jira from favourites' }).getAttribute('aria-pressed')).toBe('true');
  });

  it('starts with nothing installed; Install opens the card, Uninstall takes it back while it has no account', async () => {
    go('connections', 'new');
    render(Connections);
    await screen.findByText('GitLab');
    // nothing comes installed: every service has Install or Download, none has Uninstall
    expect(screen.queryByRole('button', { name: 'Uninstall' })).toBeNull();
    await fireEvent.click(screen.getByRole('button', { name: 'Install Jira' }));
    expect(await screen.findByLabelText('Jira address')).toBeTruthy();
    await waitFor(async () => expect((await api.getGeneral()).installed_services).toEqual(['jira']));
    // its card left as it opened: installed, with no account, so it can be uninstalled
    await fireEvent.click(screen.getByRole('button', { name: 'Cancel' }));
    await fireEvent.click(screen.getByRole('tab', { name: /New connection/ }));
    await fireEvent.click(await screen.findByRole('button', { name: 'Uninstall' }));
    await waitFor(async () => expect((await api.getGeneral()).installed_services ?? []).toEqual([]));
    expect(await screen.findByRole('button', { name: 'Install Jira' })).toBeTruthy();
  });

  it('a service with an account is installed, and keeps it until its accounts are deleted', async () => {
    await api.saveItem('connection', 'b1', { kind: 'bluesky', name: 'Me', enabled: true, handle: 'me.bsky.social', service: 'https://bsky.social' });
    go('connections', 'new');
    render(Connections);
    const row = (await screen.findByText('1 account')).closest('li')!;
    const un = [...row.querySelectorAll('button')].find((b) => b.textContent === 'Uninstall') as HTMLButtonElement;
    expect(un.disabled).toBe(true);
    expect(un.title).toBe('Delete its accounts first to uninstall it');
  });

  it('uninstalls a downloaded connector, asking first when it has connections', async () => {
    go('connections', 'new');
    render(Connections);
    await screen.findByText('GitLab');
    await fireEvent.click(screen.getAllByRole('button', { name: 'Download' })[0]!);
    await screen.findByText('GitLab is ready');
    await api.saveItem('connection', 'gl', { kind: 'pack', name: 'GitLab', enabled: true, pack: 'gitlab', values: {} });
    cleanup();
    render(Connections);
    await screen.findByText('1 account');
    await fireEvent.click(await screen.findByRole('button', { name: 'Uninstall' }));
    // its connection would wait for it: a second press
    expect((await api.listConnections()).packs).toHaveLength(1);
    await fireEvent.click(screen.getByRole('button', { name: 'Keep' }));
    await fireEvent.click(screen.getByRole('button', { name: 'Uninstall' }));
    await fireEvent.click(screen.getAllByRole('button', { name: 'Uninstall' }).find((b) => b.classList.contains('danger'))!);
    await waitFor(async () => expect((await api.listConnections()).packs).toHaveLength(0));
    // back among the ones to download
    await waitFor(() => expect(screen.getAllByRole('button', { name: 'Download' })).toHaveLength(3));
  });

  it('says why when the list cannot be had, with a way to try again', async () => {
    const failing = memoryApi();
    failing.refreshConnectorCatalog = async () => ({ items: [], fetched: false, problem: 'The list of connectors could not be downloaded: no list of connectors is published at https://example.com/catalog.json yet', disabled: false });
    setApiForTests(failing);
    go('connections', 'new');
    render(Connections);
    expect(await screen.findByText(/no list of connectors is published/)).toBeTruthy();
    expect(screen.getByRole('button', { name: 'Try again' })).toBeTruthy();
    // the built-in services are still there to set up
    expect(screen.getByRole('button', { name: 'Install Jira' })).toBeTruthy();
  });

  it('leaves out what the organisation does not allow', async () => {
    setApiForTests(memoryApi({ policy: { services: ['jira', 'pack:gitlab'], check_updates: null, debug_mode: null, own_connections: null, connector_catalog: '', catalog_keys: [] } }));
    go('connections', 'new');
    render(Connections);
    await screen.findByText('GitLab');
    expect(names()).toEqual(['GitLab', 'Jira']);
  });
});

describe('Several accounts of one service (#101)', () => {
  const bluesky = (name: string, handle: string) => ({ kind: 'bluesky', name, enabled: true, handle, service: 'https://bsky.social' }) as const;

  it('shows the accounts of a service as tabs of one card', async () => {
    await api.saveItem('connection', 'b1', bluesky('Me', 'me.bsky.social'));
    await api.saveItem('connection', 'b2', bluesky('Studio', 'studio.bsky.social'));
    render(Connections);
    const tabs = await screen.findAllByRole('tab', { name: /Me|Studio/ });
    expect(tabs.map((t) => t.textContent)).toEqual(['Me', 'Studio']);
    expect(document.querySelectorAll('article.card')).toHaveLength(1);
    await fireEvent.click(screen.getByRole('tab', { name: 'Studio' }));
    await fireEvent.click(screen.getByRole('button', { name: 'Edit' }));
    expect((screen.getByLabelText('Handle') as HTMLInputElement).value).toBe('studio.bsky.social');
    // another tab while it is open: that account opens in its place
    await fireEvent.click(screen.getByRole('tab', { name: 'Me' }));
    await waitFor(() => expect((screen.getByLabelText('Handle') as HTMLInputElement).value).toBe('me.bsky.social'));
  });

  it('＋ adds an account as a new tab, and waits until it is saved with a name', async () => {
    await api.saveItem('connection', 'b1', bluesky('Me', 'me.bsky.social'));
    render(Connections);
    await screen.findByText('Me');
    expect(screen.queryByRole('tablist', { name: /^Accounts of/ })).toBeNull();
    expect(screen.queryByRole('button', { name: 'Add account' })).toBeNull();
    await fireEvent.click(screen.getByRole('button', { name: 'Edit' }));
    await fireEvent.click(screen.getByRole('button', { name: 'Add account' }));
    const added = await screen.findByRole('tab', { name: 'Bluesky 2' });
    expect(added.getAttribute('aria-selected')).toBe('true');
    expect((screen.getByRole('button', { name: 'Add account' }) as HTMLButtonElement).disabled).toBe(true);
    await fireEvent.input(screen.getByLabelText('Handle'), { target: { value: 'work.bsky.social' } });
    await waitFor(async () => expect((await api.listItems('connection')).items).toHaveLength(2));
    await waitFor(() => expect((screen.getByRole('button', { name: 'Add account' }) as HTMLButtonElement).disabled).toBe(false));
    // a name taken away holds ＋ back again
    await fireEvent.input(screen.getByLabelText(/^Name/), { target: { value: '' } });
    expect((screen.getByRole('button', { name: 'Add account' }) as HTMLButtonElement).disabled).toBe(true);
  });

  it('picking a service that has an account already adds a tab to its card', async () => {
    await api.saveItem('connection', 'b1', bluesky('Me', 'me.bsky.social'));
    render(Connections);
    await screen.findByText('Me');
    await fireEvent.click(screen.getByRole('tab', { name: /New connection/ }));
    await fireEvent.click(await screen.findByRole('button', { name: /^Bluesky/ }));
    expect(await screen.findByRole('tab', { name: 'Bluesky 2' })).toBeTruthy();
    expect(document.querySelectorAll('article.card')).toHaveLength(1);
  });

  it('Delete removes the account open, and the card with the last one', async () => {
    await api.saveItem('connection', 'b1', bluesky('Me', 'me.bsky.social'));
    await api.saveItem('connection', 'b2', bluesky('Studio', 'studio.bsky.social'));
    render(Connections);
    await fireEvent.click(await screen.findByRole('tab', { name: 'Studio' }));
    await fireEvent.click(screen.getByRole('button', { name: 'Edit' }));
    await fireEvent.click(screen.getByRole('button', { name: 'Delete' }));
    await fireEvent.click(screen.getByRole('button', { name: 'Delete for good' }));
    await waitFor(async () => expect((await api.listItems('connection')).items.map((e) => e.id)).toEqual(['b1']));
    await waitFor(() => expect(screen.queryByRole('tablist', { name: /^Accounts of/ })).toBeNull());
    await fireEvent.click(screen.getByRole('button', { name: 'Edit' }));
    await fireEvent.click(screen.getByRole('button', { name: 'Delete' }));
    await fireEvent.click(screen.getByRole('button', { name: 'Delete for good' }));
    await waitFor(() => expect(document.querySelectorAll('article.card')).toHaveLength(0));
  });
});

describe('A connection card keeps its buttons on the right (#103)', () => {
  it('shows Edit and Test closed, then ＋, Guide, Test and Sign out open, Test in the same place', async () => {
    const tested = memoryApi();
    setApiForTests(tested);
    await tested.saveItem('connection', 'x1', { kind: 'x', name: 'Studio X', enabled: true, client_id: 'abc', redirect_port: 53683 });
    await tested.connectConnection('x1');
    render(Connections);
    const card = (await screen.findByText('Studio X')).closest('article')!;
    const names = () => [...card.querySelectorAll('.actions button')].map((b) => b.getAttribute('aria-label') ?? b.textContent);
    await waitFor(() => expect(names()).toEqual(['Edit', 'Test']));
    // the buttons sit in their own column, beside the text, never under it
    expect(card.querySelector('.top > .actions')).toBeTruthy();
    await fireEvent.click(screen.getByRole('button', { name: 'Edit' }));
    expect(names()).toEqual(['Add account', 'Guide', 'Test', 'Sign out']);
    expect(names()[names().length - 2]).toBe('Test');
  });
});

describe('Logos (#104)', () => {
  it('shows a downloaded connector\'s own icon, and a service\'s initial in its colour when no logo file is there', async () => {
    go('connections', 'new');
    render(Connections);
    await screen.findByText('GitLab');
    const row = (name: string) => [...document.querySelectorAll('.store .row')].find((r) => r.querySelector('strong')?.textContent === name)!;
    expect(row('GitLab').querySelector('img.icon')?.getAttribute('src')).toMatch(/^data:image\/svg\+xml/);
    const jira = row('Jira').querySelector('.icon.mono') as HTMLElement;
    expect(jira.textContent).toBe('J');
    expect(jira.getAttribute('style')).toContain('var(--kind-jira)');
  });
});


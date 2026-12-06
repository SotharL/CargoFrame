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
  await fireEvent.click(await screen.findByRole('button', { name: /Jira/ }));
  await fireEvent.input(screen.getByLabelText('Jira address'), { target: { value: 'https://acme.atlassian.net' } });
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
    await fireEvent.click(await screen.findByRole('button', { name: /^Claude/ }));
    await waitFor(() => expect(screen.getByText('Claude chats')).toBeTruthy());
  });

  it('adds a Teams connection: app registration steps, the app id, then a browser sign-in', async () => {
    render(Connections);
    await fireEvent.click(await screen.findByRole('button', { name: /^Teams/ }));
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
    await fireEvent.click(await screen.findByRole('button', { name: /^Discord/ }));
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
    await fireEvent.click(await screen.findByRole('button', { name: /^Discord/ }));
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
    await fireEvent.click(await screen.findByRole('button', { name: /^Slack/ }));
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
    await fireEvent.click(await screen.findByRole('button', { name: /^Slack/ }));
    await screen.findByLabelText('Bot token (starts with xoxb-)');
    await fireEvent.click(screen.getByRole('button', { name: /Open Slack apps/ }));
    expect(opened).toEqual(['https://api.slack.com/apps']);
  });

  it('puts the same button beside an app id', async () => {
    render(Connections);
    await fireEvent.click(await screen.findByRole('button', { name: /^Teams/ }));
    expect(screen.getByRole('button', { name: /Open app registrations/ })).toBeTruthy();
  });

  it('adds an X connection: the app steps, the Client ID, then a browser sign-in', async () => {
    render(Connections);
    await fireEvent.click(await screen.findByRole('button', { name: /^X\b/ }));
    const steps = screen.getByText('How to make the app').closest('details')!;
    for (const word of ['Read and write', 'Native App', 'http://127.0.0.1:53683/callback']) expect(steps.textContent).toContain(word);
    await fireEvent.input(screen.getByLabelText('Client ID'), { target: { value: 'abc123' } });
    expect(await screen.findByText('Not signed in')).toBeTruthy();
    const saved = await api.listItems('connection');
    expect(saved.items[0]!.item).toMatchObject({ kind: 'x', client_id: 'abc123', redirect_port: 53683 });
  });

  it('adds a Bluesky connection: the handle, then an app password', async () => {
    render(Connections);
    await fireEvent.click(await screen.findByRole('button', { name: /^Bluesky/ }));
    await fireEvent.input(screen.getByLabelText('Handle'), { target: { value: 'jane.bsky.social' } });
    expect(await screen.findByText('Saved. Now add the token below.')).toBeTruthy();
    expect(screen.getByText('App password')).toBeTruthy();
    expect(screen.getByRole('button', { name: /Make an app password/ })).toBeTruthy();
  });

  it('adds an Instagram connection: the two addresses, and the key box only when a header is named', async () => {
    render(Connections);
    await fireEvent.click(await screen.findByRole('button', { name: /^Instagram/ }));
    await fireEvent.input(screen.getByLabelText('Upload address'), { target: { value: 'https://up.example.com/{name}' } });
    await fireEvent.input(screen.getByLabelText('Public address'), { target: { value: 'https://cdn.example.com/{name}' } });
    expect(await screen.findByText('Access token')).toBeTruthy();
    expect(screen.queryByText('Key of the picture server')).toBeNull();
  });

  it('offers only the services this copy of CargoFrame was built with', async () => {
    setApiForTests(memoryApi({ connectors: ['jira', 'teams'] }));
    render(Connections);
    await screen.findByRole('button', { name: /^Jira/ });
    await waitFor(() => expect(screen.queryByRole('button', { name: /^Bluesky/ })).toBeNull());
    const offered = [...screen.getByRole('region', { name: 'New connection' }).querySelectorAll('button strong')].map((b) => b.textContent);
    expect(offered).toEqual(['Jira', 'Teams']);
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
    await fireEvent.input(screen.getByPlaceholderText('Search existing connectors'), { target: { value: 'notion' } });
    expect([...region.querySelectorAll('.kinds strong')].map((b) => b.textContent)).toEqual(['Notion']);
    await fireEvent.input(screen.getByPlaceholderText('Search existing connectors'), { target: { value: 'zzz' } });
    expect(screen.getByText('No service matches “zzz”.')).toBeTruthy();
  });

  it('starts on the connections made, and adding one opens its card there', async () => {
    await jiraCard();
    expect(screen.getByRole('tab', { name: /Connections/ }).getAttribute('aria-selected')).toBe('true');
    await fireEvent.click(screen.getByRole('tab', { name: /New connection/ }));
    await fireEvent.click(screen.getByRole('button', { name: /^Slack/ }));
    expect(screen.getByRole('tab', { name: /Connections/ }).getAttribute('aria-selected')).toBe('true');
    expect(await screen.findByLabelText('Bot token (starts with xoxb-)')).toBeTruthy();
  });

  it('edits a card in place, saved as it is typed, closed by Done or a click elsewhere', async () => {
    await jiraCard();
    const card = screen.getByText('Work Jira').closest('article')!;
    // Edit, Guide, Test (or Sign in), Delete, in that order
    const names = [...card.querySelectorAll('.actions button')].map((b) => b.textContent);
    expect(names.slice(0, 2)).toEqual(['Edit', 'Guide']);
    expect(names[names.length - 1]).toBe('Delete');
    await fireEvent.click(screen.getByRole('button', { name: 'Edit' }));
    expect(card.classList.contains('open')).toBe(true);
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
    await fireEvent.click(await screen.findByRole('button', { name: /^Claude/ }));
    const chats = await screen.findByText('Claude chats');
    expect(chats.closest('article.card.open')).toBeTruthy();
  });

  it('a card\'s Guide opens it and walks through its own service', async () => {
    const { guide, stopTour } = await import('../guide/tourState.svelte');
    await jiraCard();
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

  it('downloads a connector only when asked, then adds a connection of it with its own settings', async () => {
    go('connections', 'new');
    render(Connections);
    // nothing is asked of the network until the button is pressed
    expect(await screen.findByRole('button', { name: 'Show connectors to download' })).toBeTruthy();
    expect(screen.queryByText('GitLab')).toBeNull();
    await fireEvent.click(screen.getByRole('button', { name: 'Show connectors to download' }));
    expect(await screen.findByText('GitLab')).toBeTruthy();
    const downloads = screen.getAllByRole('button', { name: 'Download' });
    await fireEvent.click(downloads[0]!);
    expect(await screen.findByText('GitLab is ready')).toBeTruthy();
    // it is now one of the services to add, with its own settings and token
    await fireEvent.click(await screen.findByRole('button', { name: /GitLab Opens an issue/ }));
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

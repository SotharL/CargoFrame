import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import Layouts from './Layouts.svelte';
import { setApiForTests, type Api } from '../../lib/ipc';
import { memoryApi } from '../../lib/memoryApi';
import type { Layout } from '../../lib/types';

let api: Api;

beforeEach(() => {
  api = memoryApi();
  setApiForTests(api);
});
afterEach(() => {
  cleanup();
  setApiForTests(undefined);
});

const names = async () => (await api.listItems<Layout>('layout')).items.map((e) => e.item.name).sort();

async function signedInJira() {
  await api.saveItem('connection', 'work', { name: 'Work Jira', kind: 'jira', enabled: true, site_url: 'https://a.atlassian.net', auth: 'api_token', email: 'me@a.com' });
  await api.setConnectionSecret('work', 'token', 'x');
}

describe('Layouts: templates', () => {
  it('offers the local template when there is no connection, and writes nothing until saved', async () => {
    render(Layouts);
    await fireEvent.click(await screen.findByRole('button', { name: 'Start from a template' }));
    expect(await screen.findByText('Save a capture locally')).toBeTruthy();
    expect(screen.queryByText('Jira ticket')).toBeNull();
    await fireEvent.click(screen.getByRole('button', { name: 'Use Save a capture locally' }));
    expect(await screen.findByRole('button', { name: 'Save as my layout' })).toBeTruthy();
    expect(screen.getByText(/saving makes your own copy/)).toBeTruthy();
    expect(await names()).toEqual([]);
  });

  it('saving a template makes a copy of it, and using it again makes another', async () => {
    render(Layouts);
    for (let round = 0; round < 2; round++) {
      // The panel closes once a template is chosen, so each round opens it again.
      await fireEvent.click((await screen.findAllByRole('button', { name: 'Start from a template' }))[0]!);
      await fireEvent.click(await screen.findByRole('button', { name: 'Use Save a capture locally' }));
      await fireEvent.click(await screen.findByRole('button', { name: 'Save as my layout' }));
      await waitFor(async () => expect((await names()).length).toBe(round + 1));
    }
    expect(await names()).toEqual(['Save a capture locally', 'Save a capture locally']);
    const ids = (await api.listItems('layout')).items.map((e) => e.id).sort();
    expect(ids).toEqual(['save-a-capture-locally', 'save-a-capture-locally-2']);
  });

  it('builds a template for the signed-in connection and offers it by that connection\'s name', async () => {
    await signedInJira();
    render(Layouts);
    await fireEvent.click(await screen.findByRole('button', { name: 'Start from a template' }));
    expect(await screen.findByText('Work Jira')).toBeTruthy();
    await fireEvent.click(screen.getByRole('button', { name: 'Use Jira ticket for Work Jira' }));
    await fireEvent.click(await screen.findByRole('button', { name: 'Save as my layout' }));
    await waitFor(async () => expect((await names()).length).toBe(1));
    const saved = (await api.listItems<Layout>('layout')).items[0]!.item;
    const button = saved.blocks.find((b) => b.type === 'sharing_button');
    expect(button && 'connection_id' in button ? button.connection_id : null).toBe('work');
  });

  it('discarding a template leaves nothing behind', async () => {
    render(Layouts);
    await fireEvent.click(await screen.findByRole('button', { name: 'Start from a template' }));
    await fireEvent.click(await screen.findByRole('button', { name: 'Use Save a capture locally' }));
    await fireEvent.click(await screen.findByRole('button', { name: 'Discard' }));
    expect(screen.queryByRole('button', { name: 'Save as my layout' })).toBeNull();
    expect(await names()).toEqual([]);
  });
});

describe('Layouts: save as copy', () => {
  it('writes a second layout and leaves the first as it was saved', async () => {
    await api.saveItem('layout', 'bug', { id: 'bug', name: 'Bug report', blocks: [] });
    render(Layouts);
    const nameBox = (await screen.findByLabelText('Layout name')) as HTMLInputElement;
    await fireEvent.input(nameBox, { target: { value: 'Bug report v2' } });
    await fireEvent.click(screen.getByRole('button', { name: 'Save as copy' }));
    await waitFor(async () => expect((await names()).length).toBe(2));
    expect(await names()).toEqual(['Bug report', 'Bug report v2 (copy)']);
  });
});

describe('Layouts: what a button sends', () => {
  it('shows what the chosen destination can take, what each block does, and greys out what cannot be sent', async () => {
    await api.saveItem('connection', 'rd', { name: 'My Reddit', kind: 'reddit', enabled: true, client_id: 'x', redirect_port: 8080 });
    await api.connectConnection('rd');
    await api.saveItem('layout', 'post', {
      id: 'post', name: 'Post',
      blocks: [
        { id: 'shot', type: 'screenshot', rect: { x: 0, y: 0, w: 6, h: 4 } },
        { id: 'logs', type: 'files', rect: { x: 6, y: 0, w: 6, h: 4 }, title: 'Logs', include: ['*.log'], preselect: [], look_in: { folders: ['project'], subfolder: '' } },
        { id: 'send', type: 'sharing_button', rect: { x: 0, y: 4, w: 6, h: 1 }, label: 'Post it', connection_id: 'rd', prompt_block_id: null, mappings: [], on_success: 'keep_open' },
      ],
    });
    render(Layouts);
    // The layout opens from the picker; the shared canvas then tags what the button cannot send.
    const logs = await screen.findByRole('group', { name: /Files block Logs/ });
    await waitFor(() => expect(logs.classList.contains('greyed')).toBe(true));

    // Focusing a block selects it, the way the keyboard does.
    (await screen.findByRole('group', { name: /Sharing button block Post it/ })).focus();
    expect(await screen.findByText('Reddit can take')).toBeTruthy();
    expect(screen.getAllByText(/Reddit cannot take files on a post/).length).toBeGreaterThan(0);
    expect(screen.getByLabelText('Ticked files')).toHaveProperty('disabled', true);
  });
});

describe('Layouts: other programs', () => {
  it('a layout accepts values from other programs only once that is switched on, and shows how', async () => {
    render(Layouts);
    await fireEvent.click(await screen.findByRole('button', { name: 'Start from a template' }));
    await fireEvent.click(await screen.findByRole('button', { name: 'Use Save a capture locally' }));
    await fireEvent.click(await screen.findByRole('button', { name: 'Save as my layout' }));
    // nothing to read about the save itself (#171): the layout is the person's now
    await screen.findByRole('button', { name: 'Save as copy' });
    expect(screen.queryByText('Saved as your own layout')).toBeNull();
    // the gear opens how other programs fill it, and closes it again (#172)
    const gear = screen.getByRole('button', { name: 'Other programs' });
    await fireEvent.click(gear);
    const box = screen.getByRole('switch', { name: 'Other programs can fill this layout' }) as HTMLInputElement;
    expect(box.checked).toBe(false);
    expect(document.querySelector('.example')).toBeNull();
    await fireEvent.click(box);
    await waitFor(() => expect(document.querySelector('.example')?.textContent ?? '').toContain('cargoframe open --trigger'));
    // saved with no button
    await waitFor(async () => expect((await api.listItems<Layout>('layout')).items[0]!.item.accepts_input).toBe(true), { timeout: 2000 });
    await fireEvent.click(gear);
    expect(screen.queryByRole('switch', { name: 'Other programs can fill this layout' })).toBeNull();
  });
});

const stored = async (id: string) => (await api.listItems<Layout>('layout')).items.find((e) => e.id === id)!.item;
const settle = () => new Promise((r) => setTimeout(r, 700));

describe('Layouts: every change is saved, and Ctrl+Z goes back (0.9.4)', () => {
  const bug: Layout = { id: 'bug', name: 'Bug report', blocks: [
    { id: 'shot', type: 'screenshot', rect: { x: 0, y: 0, w: 6, h: 4 } },
    { id: 'note', type: 'text', rect: { x: 6, y: 0, w: 6, h: 2 }, title: 'Note', default_text: '' },
  ] } as Layout;

  it('saves a change after a pause and on the way out, with no Save button', async () => {
    await api.saveItem('layout', 'bug', bug);
    await api.saveItem('layout', 'other', { id: 'other', name: 'Other', blocks: [] });
    render(Layouts);
    const pick = (await screen.findByLabelText('Layout to edit')) as HTMLSelectElement;
    await screen.findByRole('option', { name: 'Bug report' });
    pick.value = 'bug';
    await fireEvent.change(pick);
    const nameBox = (await screen.findByLabelText('Layout name')) as HTMLInputElement;
    expect(screen.queryByRole('button', { name: 'Save' })).toBeNull();
    // nothing to read about it: it is saved (#165)
    expect(screen.queryByText('Every change is saved')).toBeNull();
    await fireEvent.input(nameBox, { target: { value: 'Bug report v2' } });
    await waitFor(async () => expect((await stored('bug')).name).toBe('Bug report v2'), { timeout: 2000 });

    // leaving for another layout saves what was not yet
    await fireEvent.input(nameBox, { target: { value: 'Bug report v3' } });
    pick.value = 'other';
    await fireEvent.change(pick);
    await waitFor(async () => expect((await stored('bug')).name).toBe('Bug report v3'));
  });

  it('a layout with no name says so and is saved once it has one', async () => {
    await api.saveItem('layout', 'bug', bug);
    render(Layouts);
    const nameBox = (await screen.findByLabelText('Layout name')) as HTMLInputElement;
    await fireEvent.input(nameBox, { target: { value: ' ' } });
    expect(await screen.findByText(/Give the layout a name/, {}, { timeout: 2000 })).toBeTruthy();
    expect((await stored('bug')).name).toBe('Bug report');
    await fireEvent.input(nameBox, { target: { value: 'Named' } });
    await waitFor(async () => expect((await stored('bug')).name).toBe('Named'), { timeout: 2000 });
  });

  it('Ctrl+Z undoes the last changes and Ctrl+Shift+Z redoes them; a box being typed in keeps its own', async () => {
    await api.saveItem('layout', 'bug', bug);
    render(Layouts);
    const nameBox = (await screen.findByLabelText('Layout name')) as HTMLInputElement;
    const undo = screen.getByRole('button', { name: 'Undo' });
    expect(undo.hasAttribute('disabled')).toBe(true);
    await fireEvent.input(nameBox, { target: { value: 'One' } });
    await settle();
    await fireEvent.input(nameBox, { target: { value: 'Two' } });
    await settle();
    // in the box, Ctrl+Z is the box's
    await fireEvent.keyDown(nameBox, { key: 'z', ctrlKey: true });
    expect(nameBox.value).toBe('Two');
    await fireEvent.keyDown(document.body, { key: 'z', ctrlKey: true });
    await waitFor(() => expect(nameBox.value).toBe('One'));
    await fireEvent.click(undo);
    await waitFor(() => expect(nameBox.value).toBe('Bug report'));
    await waitFor(async () => expect((await stored('bug')).name).toBe('Bug report'));
    await fireEvent.keyDown(document.body, { key: 'z', ctrlKey: true, shiftKey: true });
    await waitFor(() => expect(nameBox.value).toBe('One'));
    await fireEvent.keyDown(document.body, { key: 'y', ctrlKey: true });
    await waitFor(() => expect(nameBox.value).toBe('Two'));
    expect(screen.getByRole('button', { name: 'Redo' }).hasAttribute('disabled')).toBe(true);
    // a block removed comes back
    (await screen.findByRole('group', { name: /^Text block Note/ })).focus();
    await fireEvent.keyDown(screen.getByRole('group', { name: /^Text block Note/ }), { key: 'Delete' });
    await waitFor(() => expect(screen.queryByRole('group', { name: /^Text block Note/ })).toBeNull());
    await settle();
    await fireEvent.keyDown(document.body, { key: 'z', ctrlKey: true });
    expect(await screen.findByRole('group', { name: /^Text block Note/ })).toBeTruthy();
  });

  it('a template becomes your own layout at its first change, where you are', async () => {
    render(Layouts);
    await fireEvent.click(await screen.findByRole('button', { name: 'Start from a template' }));
    await fireEvent.click(await screen.findByRole('button', { name: 'Use Save a capture locally' }));
    await settle();
    expect(await names()).toEqual([]);
    const nameBox = (await screen.findByLabelText('Layout name')) as HTMLInputElement;
    await fireEvent.input(nameBox, { target: { value: 'My capture' } });
    await waitFor(async () => expect(await names()).toEqual(['My capture']), { timeout: 2000 });
    expect(screen.queryByText('Saved as your own layout')).toBeNull();
    expect(screen.getByRole('button', { name: 'Save as copy' })).toBeTruthy();
    // and the change can still be undone, saved again
    await fireEvent.keyDown(document.body, { key: 'z', ctrlKey: true });
    await waitFor(async () => expect(await names()).toEqual(['Save a capture locally']));
  });
});

describe('Layouts: picking a block changes nothing in it (0.9.4)', () => {
  it('every block of every template, in every tab, is picked and the layout stays as it was saved', async () => {
    await signedInJira();
    await api.saveItem('connection', 'gh', { name: 'GH', kind: 'github', enabled: true, owner: 'me', repo: 'app' });
    await api.setConnectionSecret('gh', 'token', 'x');
    await api.saveItem('connection', 'sl', { name: 'Slack', kind: 'slack', enabled: true });
    await api.setConnectionSecret('sl', 'token', 'x');
    await api.saveItem('connection', 'rd', { name: 'My Reddit', kind: 'reddit', enabled: true, client_id: 'x', redirect_port: 8080 });
    await api.connectConnection('rd');
    const conns = (await api.listConnections()).items;
    let n = 0;
    for (const o of await api.listLayoutTemplates()) {
      const conn = o.service ? conns.find((c) => c.kind === o.service)?.id : null;
      if (o.service && !conn) continue;
      const l = await api.layoutFromTemplate(o.key, conn ?? null);
      await api.saveItem('layout', `t${n}`, { ...l, id: `t${n}` });
      n++;
    }
    const before = (await api.listItems<Layout>('layout')).items;
    expect(before.length).toBeGreaterThan(6);
    render(Layouts);
    const pick = (await screen.findByLabelText('Layout to edit')) as HTMLSelectElement;
    await screen.findByRole('option', { name: before[0]!.item.name });
    let picked = 0;
    const pickAll = async () => {
      for (const g of screen.getAllByRole('group').filter((e) => e.getAttribute('aria-roledescription') === 'block')) {
        g.focus();
        picked++;
        await new Promise((r) => setTimeout(r, 10));
      }
    };
    for (const l of before) {
      pick.value = l.id;
      await fireEvent.change(pick);
      await waitFor(() => expect((screen.getByLabelText('Layout name') as HTMLInputElement).value).toBe(l.item.name));
      await pickAll();
      for (const tab of screen.queryAllByRole('tab')) {
        await fireEvent.click(tab);
        await pickAll();
      }
      await settle();
      expect(screen.getByRole('button', { name: 'Undo' }).hasAttribute('disabled'), l.item.name).toBe(true);
    }
    expect(picked).toBeGreaterThan(40);
    const after = (await api.listItems<Layout>('layout')).items;
    expect(after.map((e) => e.item)).toEqual(before.map((e) => e.item));
  }, 60_000);
});

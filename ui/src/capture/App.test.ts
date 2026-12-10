// The whole CargoFrame window, drawn from the sample captures: it must get past "Loading…" for
// every kind of layout. A bound value missing at the start once stopped it for every layout
// with a dropdown, and no test of a single block could see it.
import { afterEach, describe, expect, it } from 'vitest';
import { cleanup, fireEvent, render, screen } from '@testing-library/svelte';
import App from './App.svelte';
import { setApiForTests } from '../lib/ipc';
import { memoryApi } from '../lib/memoryApi';

// jsdom draws no pictures: the screenshot block says so instead, and the window still opens
globalThis.createImageBitmap ??= (() => Promise.reject(new Error('no pictures here'))) as typeof createImageBitmap;

afterEach(() => {
  cleanup();
  setApiForTests(undefined);
  history.replaceState(null, '', '/');
});

async function opens(search: string) {
  history.replaceState(null, '', `/capture.html${search}`);
  setApiForTests(memoryApi());
  render(App);
  // the trigger's name heads the window once it has drawn
  expect(await screen.findByRole('heading', { level: 1 })).toBeTruthy();
  expect(screen.queryByText('Loading…')).toBeNull();
  expect(screen.queryByText('CargoFrame could not open this capture')).toBeNull();
}

describe('the CargoFrame window', () => {
  it('greys a Jira button while a field Jira needs for the issue type is not sent', async () => {
    const blocks = [
      { id: 'proj', type: 'dropdown', rect: { x: 0, y: 0, w: 4, h: 1 }, title: 'Project', source: { type: 'web_api', connection_id: 'jira', options_id: 'projects' } },
      { id: 'env', type: 'text', rect: { x: 0, y: 1, w: 4, h: 1 }, title: 'Environment', placement: 'above', role: 'plain', default_text: '' },
      {
        id: 'send', type: 'sharing_button', rect: { x: 0, y: 2, w: 4, h: 1 }, label: 'Send to Jira', connection_id: 'jira', prompt_block_id: null, on_success: 'keep_open',
        mappings: [
          { field: 'project', source: { kind: 'block', value: 'proj' } },
          { field: 'issuetype', source: { kind: 'fixed', value: '10001' } },
          { field: 'environment', source: { kind: 'block', value: 'env' } },
        ],
      },
    ];
    const asked: string[] = [];
    history.replaceState(null, '', `/capture.html?blocks=${encodeURIComponent(JSON.stringify(blocks))}`);
    setApiForTests(memoryApi({
      options: (_c, list) => {
        asked.push(list);
        if (list === 'proj') return [{ value: 'SP', label: 'Skeleton Patch (SP)', group: null }];
        if (list === 'send:SP/10001') return [
          { value: 'summary', label: 'Summary', group: null },
          { value: 'environment', label: 'Environment', group: null },
          { value: 'components', label: 'Component/s', group: null },
        ];
        return [];
      },
    }));
    render(App);
    expect(await screen.findByText('Jira needs “Component/s” for this issue type, and no block sends it')).toBeTruthy();
    // Environment is sent, and its box holds the demo's text: Jira has it
    expect(screen.queryByText(/Jira needs “Environment”/)).toBeNull();
    expect((screen.getByRole('button', { name: /Send to Jira/ }) as HTMLButtonElement).disabled).toBe(true);
    // asked once for the pair, however often the window redraws
    expect(asked.filter((l) => l === 'send:SP/10001')).toHaveLength(1);
  });


  it('opens a screenshot layout with dropdowns', () => opens(''));
  it('opens a layout with a Discord path that goes down to threads', () => opens('?demo=discord'));
  it('opens a recording', () => opens('?media=video'));
  it('opens a layout with both a screenshot and a recording', () => opens('?media=both'));
  it('opens one whose screenshot was taken when the recording stopped', () => opens('?media=both&end=1'));
});

describe('tabs in the window', () => {
  it('shows the blocks of the open tab and keeps the others, only hidden', async () => {
    const text = (id: string, y: number, title: string) => ({ id, type: 'text', rect: { x: 0, y, w: 6, h: 1 }, title, placement: 'above', role: 'plain', default_text: '' });
    const blocks = [
      { id: 'tabs', type: 'tabs', rect: { x: 0, y: 0, w: 6, h: 3 }, tabs: [{ name: 'Details', blocks: ['a'] }, { name: 'More', blocks: ['b'] }] },
      text('a', 0, 'Summary'),
      text('b', 1, 'Build'),
    ];
    await opens(`?blocks=${encodeURIComponent(JSON.stringify(blocks))}`);
    const hidden = (title: string) => screen.getByText(title).closest('.slot')!.classList.contains('hidden');
    expect([hidden('Summary'), hidden('Build')]).toEqual([false, true]);
    await fireEvent.click(screen.getByRole('tab', { name: 'More' }));
    expect([hidden('Summary'), hidden('Build')]).toEqual([true, false]);
  });
});

describe('a list that comes after another choice (#82)', () => {
  it('waits for the project, lists its own issue types, and again when it changes', async () => {
    const blocks = [
      { id: 'proj', type: 'dropdown', rect: { x: 0, y: 0, w: 4, h: 1 }, title: 'Project', source: { type: 'web_api', connection_id: 'jira', options_id: 'projects' } },
      { id: 'type', type: 'dropdown', rect: { x: 4, y: 0, w: 4, h: 1 }, title: 'Issue type', source: { type: 'web_api', connection_id: 'jira', options_id: 'issue_types' } },
    ];
    const asked: string[] = [];
    history.replaceState(null, '', `/capture.html?blocks=${encodeURIComponent(JSON.stringify(blocks))}&after=${encodeURIComponent(JSON.stringify({ type: ['proj'] }))}`);
    setApiForTests(memoryApi({
      options: (_c, list) => {
        asked.push(list);
        if (list === 'proj') return [
          { value: 'OOP', label: 'OOPSIES (OOP)', group: null },
          { value: 'SP', label: 'Skeleton Patch (SP)', group: null },
        ];
        if (list === 'type:OOP') return [{ value: '20', label: 'Oopsie', group: null }, { value: '21', label: 'Big oof', group: null }];
        if (list === 'type:SP') return [{ value: '1', label: 'Bug', group: null }];
        return [];
      },
    }));
    render(App);
    const type = (await screen.findByLabelText('Issue type')) as HTMLSelectElement;
    // the project's own types once it is chosen, never every type of the site
    await screen.findByRole('option', { name: 'Big oof' });
    expect([...type.options].map((o) => o.text)).toEqual(['Oopsie', 'Big oof']);
    expect(asked).not.toContain('type');
    // another project: its types, and the choice made for the first is not kept
    await fireEvent.change(screen.getByLabelText('Project'), { target: { value: 'SP' } });
    await screen.findByRole('option', { name: 'Bug' });
    expect([...type.options].map((o) => o.text)).toEqual(['Bug']);
    expect(asked).toEqual(['proj', 'type:OOP', 'type:SP']);
  });
  it('sends one press to every place of the button, and again only to the ones that did not go', async () => {
    history.replaceState(null, '', '/capture.html?kind=jira&also=discord');
    const sent: string[] = [];
    let discordUp = false;
    setApiForTests(memoryApi({
      share: async (req) => {
        sent.push(req.button_id);
        if (req.button_id === 'send#1' && !discordUp)
          return { status: 'failed', label: 'Service error', message: 'Discord answered 503', reconnect: false, attempts: 1, saved: null };
        return { status: 'sent', summary: `Sent ${req.button_id}`, url: null, notes: [], close: false };
      },
    }));
    render(App);
    const button = await screen.findByRole('button', { name: /^Share/ });
    expect(button.textContent).toContain('Also sends to Discord');
    await fireEvent.click(button);
    expect(await screen.findByText('Sent to Jira; Discord did not go')).toBeTruthy();
    expect(sent).toEqual(['send', 'send#1']);
    // the destination is in the button's box, not a button of its own
    expect(screen.getAllByRole('button', { name: /^Share/ })).toHaveLength(1);
    discordUp = true;
    await fireEvent.click(button);
    expect(await screen.findByText('Sent to Jira, Discord')).toBeTruthy();
    expect(sent).toEqual(['send', 'send#1', 'send#1']);
  });
});

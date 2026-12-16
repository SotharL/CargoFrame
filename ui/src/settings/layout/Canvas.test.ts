import { afterEach, describe, expect, it } from 'vitest';
import { cleanup, fireEvent, render, screen } from '@testing-library/svelte';
import Canvas from './Canvas.svelte';
import type { Block, ConnectionView, Reach } from '../../lib/types';
import { demoCapabilities } from '../../lib/demoReach';

const blocks: Block[] = [
  { id: 'desc', type: 'text', rect: { x: 0, y: 0, w: 3, h: 1 }, title: 'Description of the problem seen', placement: 'above', role: 'prompt', default_text: '' },
  { id: 'send', type: 'sharing_button', rect: { x: 3, y: 0, w: 3, h: 1 }, label: 'Send', connection_id: null, prompt_block_id: null, mappings: [], on_success: 'close_window' },
];

describe('Layout canvas', () => {
  afterEach(cleanup);

  it('a block one row high keeps its title and its small (type) on one line', () => {
    render(Canvas, { blocks, selected: null });
    const lines = [...document.querySelectorAll('.block .line')];
    expect(lines).toHaveLength(2);
    expect(lines[0]!.querySelector('.name')?.textContent).toBe('Description of the problem seen');
    expect(lines[0]!.querySelector('.kind')?.textContent).toBe('(text)');
    expect(lines[0]!.querySelector('.tag')?.textContent).toBe('Prompt');
    expect(lines[1]!.querySelector('.name')?.textContent).toBe('Send');
    expect(lines[1]!.querySelector('.kind')?.textContent).toBe('(sharing button)');
  });
});

describe('Layout canvas: what the button sends', () => {
  afterEach(cleanup);

  const layout: Block[] = [
    { id: 'shot', type: 'screenshot', rect: { x: 0, y: 0, w: 4, h: 2 } },
    { id: 'logs', type: 'files', rect: { x: 4, y: 0, w: 4, h: 2 }, title: 'Logs', include: [], preselect: [], look_in: { folders: ['project'], subfolder: '' } },
    { id: 'note', type: 'text', rect: { x: 0, y: 2, w: 4, h: 1 }, title: 'Note', placement: 'above', role: 'plain', default_text: '' },
    { id: 'send', type: 'sharing_button', rect: { x: 4, y: 2, w: 4, h: 1 }, label: 'Post', connection_id: 'r', prompt_block_id: null, mappings: [], on_success: 'keep_open' },
  ];
  const reach = {
    send: {
      capabilities: demoCapabilities('reddit'),
      blocks: [
        { block_id: 'shot', state: 'sent', role: 'screenshot' },
        { block_id: 'logs', state: 'cannot_send', why: 'Reddit cannot take files on a post' },
        { block_id: 'note', state: 'not_used' },
      ],
    },
  } satisfies Record<string, Reach>;
  const connections: ConnectionView[] = [
    { id: 'r', name: 'Reddit', kind: 'reddit', kind_label: 'Reddit', enabled: true, state: 'connected', secrets: [], describe: { summary: '', fields: [], lists: [] }, capabilities: demoCapabilities('reddit') },
  ];

  it('greys out a block the destination cannot take and says why', () => {
    render(Canvas, { blocks: layout, selected: null, reach, connections });
    const logs = [...document.querySelectorAll('.block')].find((b) => b.textContent!.includes('Logs'))!;
    expect(logs.classList.contains('greyed')).toBe(true);
    expect(logs.querySelector('.reach')?.textContent).toBe('✕ Cannot send');
    expect(logs.querySelector('.reach')?.getAttribute('title')).toBe('Cannot be sent: Reddit cannot take files on a post');
    expect(logs.getAttribute('aria-label')).toContain('Cannot be sent: Reddit cannot take files on a post');
  });

  it('tags what is sent and what is not used, without greying the first', () => {
    render(Canvas, { blocks: layout, selected: null, reach, connections });
    const shot = [...document.querySelectorAll('.block')].find((b) => b.textContent!.includes('Screenshot'))!;
    expect(shot.classList.contains('greyed')).toBe(false);
    expect(shot.querySelector('.reach')?.textContent).toBe('✓ Sent');
    const note = [...document.querySelectorAll('.block')].find((b) => b.textContent!.includes('Note'))!;
    expect(note.classList.contains('unused')).toBe(true);
    expect(note.querySelector('.reach')?.textContent).toBe('– Not used');
  });

  it('gives the sharing button its destination colour', () => {
    render(Canvas, { blocks: layout, selected: null, reach, connections });
    const button = document.querySelector('.block.sharing')!;
    expect(button.getAttribute('style')).toContain('var(--kind-reddit)');
    expect(button.querySelector('.reach')).toBeNull();
  });

  it('shows nothing about reach when two buttons are in play and none is selected', () => {
    const two: Block[] = [...layout, { ...layout[3]!, id: 'send2', rect: { x: 0, y: 3, w: 4, h: 1 } } as Block];
    render(Canvas, { blocks: two, selected: null, reach, connections });
    expect(document.querySelectorAll('.reach')).toHaveLength(0);
  });

  it('follows the selected button when there are two', () => {
    const two: Block[] = [...layout, { ...layout[3]!, id: 'send2', rect: { x: 0, y: 3, w: 4, h: 1 } } as Block];
    render(Canvas, { blocks: two, selected: 'send', reach, connections });
    expect(document.querySelectorAll('.block.greyed')).toHaveLength(1);
  });

  it('shows a button with no active connection in the colour of this computer', () => {
    const off = connections.map((c) => ({ ...c, state: 'disconnected' as const }));
    render(Canvas, { blocks: layout, selected: null, reach, connections: off });
    expect(document.querySelector('.block.sharing')!.getAttribute('style')).toContain('var(--kind-local)');
  });
});

describe('Layout canvas: the limit of sharing buttons', () => {
  afterEach(cleanup);

  const button = (i: number): Block => ({
    id: `send${i}`, type: 'sharing_button', rect: { x: (i % 3) * 4, y: Math.floor(i / 3), w: 4, h: 1 },
    label: `Go ${i}`, connection_id: null, prompt_block_id: null, mappings: [], on_success: 'keep_open',
  });

  it('offers the button until the window has five, and then says why it does not', () => {
    const { unmount } = render(Canvas, { blocks: [0, 1, 2, 3].map(button), selected: null });
    const add = () => document.querySelector('.palette button[title^="Sends everything"], .palette button[title^="A window has room"]') as HTMLButtonElement;
    expect(add().disabled).toBe(false);
    unmount();
    render(Canvas, { blocks: [0, 1, 2, 3, 4].map(button), selected: null });
    expect(add().disabled).toBe(true);
    expect(add().title).toBe('A window has room for 5 sharing buttons. Remove one to add another.');
  });
});

describe('Canvas columns', () => {
  afterEach(cleanup);
  const shot = (x: number, w: number): Block => ({ id: 'shot', type: 'screenshot', rect: { x, y: 0, w, h: 2 } });

  it('adds a column on the side, and takes the last one off only while it is empty', async () => {
    const { component, container } = render(Canvas, { blocks: [shot(0, 12)], selected: null });
    const grid = () => container.querySelector<HTMLElement>('.grid')!;
    const add = () => screen.getByRole('button', { name: 'Add a column on the side' }) as HTMLButtonElement;
    const remove = () => screen.getByRole('button', { name: 'Remove the last column' }) as HTMLButtonElement;
    expect(grid().style.gridTemplateColumns).toBe('repeat(12,minmax(0,1fr))');
    expect(remove().disabled).toBe(true);
    await fireEvent.click(add());
    expect(grid().style.gridTemplateColumns).toBe('repeat(13,minmax(0,1fr))');
    expect(screen.getByRole('group', { name: 'Columns' }).textContent).toContain('13');
    // the last column is empty: it can go again, and 12 is written as no column count at all
    expect(remove().disabled).toBe(false);
    await fireEvent.click(remove());
    expect(grid().style.gridTemplateColumns).toBe('repeat(12,minmax(0,1fr))');
    void component;
  });

  it('keeps a column a block is in', () => {
    render(Canvas, { blocks: [shot(10, 6)], selected: null, columns: 16 });
    const remove = screen.getByRole('button', { name: 'Remove the last column' }) as HTMLButtonElement;
    expect(remove.disabled).toBe(true);
    expect(remove.title).toContain('Move the blocks out of the last column');
  });

  it('stops at 24 columns', () => {
    render(Canvas, { blocks: [], selected: null, columns: 24 });
    expect((screen.getByRole('button', { name: 'Add a column on the side' }) as HTMLButtonElement).disabled).toBe(true);
  });
});

describe('Layout canvas: tabs', () => {
  afterEach(cleanup);

  const layout: Block[] = [
    { id: 'tabs', type: 'tabs', rect: { x: 0, y: 0, w: 6, h: 3 }, tabs: [{ name: 'One', blocks: ['big'] }, { name: 'Two', blocks: ['note'] }] },
    // fills its whole tab: the Tabs block is only reached by its grip
    { id: 'big', type: 'screenshot', rect: { x: 0, y: 0, w: 6, h: 3 } },
    { id: 'note', type: 'text', rect: { x: 0, y: 0, w: 3, h: 1 }, title: 'Note', placement: 'above', role: 'plain', default_text: '' },
  ];
  // a block is a group (its tabs, grip and handles are buttons in it), marked current when picked
  const pressed = (name: RegExp) => String(screen.getByRole('group', { name }).getAttribute('aria-current') === 'true');

  it('shows the blocks of the open tab, and opens another on a click', async () => {
    render(Canvas, { blocks: layout, selected: null });
    expect(screen.queryByRole('group', { name: /^Text block Note/ })).toBeNull();
    await fireEvent.click(screen.getByRole('tab', { name: 'Two' }));
    expect(screen.getByRole('group', { name: /^Text block Note/ })).toBeTruthy();
    expect(screen.queryByRole('group', { name: /^Screenshot block/ })).toBeNull();
  });

  it('picks the Tabs block by its grip when a block fills the tab', async () => {
    render(Canvas, { blocks: layout, selected: 'big' });
    expect(pressed(/^Tabs block/)).toBe('false');
    await fireEvent.pointerDown(screen.getByRole('button', { name: 'Move Tabs' }), { button: 0 });
    window.dispatchEvent(new Event('pointerup'));
    expect(pressed(/^Tabs block/)).toBe('true');
  });
});


describe('Layout canvas: copy, paste, delete and locked tabs', () => {
  afterEach(cleanup);
  const names = () => [...document.querySelectorAll('.block .name')].map((n) => n.textContent);

  it('copies, pastes and duplicates the block chosen, by its buttons and their keys, and deletes it', async () => {
    render(Canvas, { blocks: [blocks[0]!], selected: 'desc' });
    await fireEvent.click(screen.getByRole('button', { name: 'Copy' }));
    await fireEvent.click(screen.getByRole('button', { name: 'Paste' }));
    expect(names()).toHaveLength(2);
    const block = document.querySelectorAll<HTMLElement>('.block')[1]!;
    await fireEvent.keyDown(block, { key: 'd', ctrlKey: true });
    expect(names()).toHaveLength(3);
    await fireEvent.keyDown(block, { key: 'v', ctrlKey: true });
    expect(names()).toHaveLength(4);
    await fireEvent.click(screen.getByRole('button', { name: 'Delete' }));
    expect(names()).toHaveLength(3);
  });

  it('a block clicked takes the keys: Delete removes it (#164)', async () => {
    render(Canvas, { blocks: [blocks[0]!], selected: null });
    const block = document.querySelector<HTMLElement>('.block')!;
    await fireEvent.pointerDown(block, { button: 0, clientX: 5, clientY: 5 });
    await fireEvent.pointerUp(window);
    expect(document.activeElement).toBe(block);
    await fireEvent.keyDown(document.activeElement!, { key: 'Delete' });
    expect(names()).toHaveLength(0);
  });

  it('a locked tab is greyed and still opens; a block in it cannot be deleted', async () => {
    const tabbed: Block[] = [
      { id: 'tabs', type: 'tabs', rect: { x: 0, y: 0, w: 8, h: 4 }, tabs: [{ name: 'Logs', blocks: ['desc'], locked: true }, { name: 'Other' }] },
      { ...blocks[0]!, rect: { x: 0, y: 1, w: 3, h: 1 } },
    ];
    render(Canvas, { blocks: tabbed, selected: 'desc' });
    const logs = screen.getByRole('tab', { name: 'Logs' });
    expect(logs.classList.contains('locked')).toBe(true);
    expect(screen.getByRole('tab', { name: 'Other' }).classList.contains('locked')).toBe(false);
    // the lock is in the block's properties, not on the grid
    expect(screen.queryByRole('button', { name: /^(Lock|Unlock) / })).toBeNull();
    expect((screen.getByRole('button', { name: 'Delete' }) as HTMLButtonElement).disabled).toBe(true);
    const block = [...document.querySelectorAll<HTMLElement>('.block')].find((b) => b.textContent?.includes('Description'))!;
    expect(block.classList.contains('fixed')).toBe(true);
    await fireEvent.keyDown(block, { key: 'Delete' });
    expect(names()).toContain('Description of the problem seen');
    // still responsive: the other tab opens, and the locked one again
    await fireEvent.click(screen.getByRole('tab', { name: 'Other' }));
    expect(screen.getByRole('tab', { name: 'Other' }).getAttribute('aria-selected')).toBe('true');
    await fireEvent.click(logs);
    expect(logs.getAttribute('aria-selected')).toBe('true');
  });
});

import { afterEach, describe, expect, it } from 'vitest';
import { cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
import DropdownBlock from './DropdownBlock.svelte';
import { setApiForTests } from '../../lib/ipc';
import { memoryApi } from '../../lib/memoryApi';
import type { Block, DropdownState } from '../../lib/types';

type Dropdown = Extract<Block, { type: 'dropdown' }>;
const block: Dropdown = {
  id: 'labels', type: 'dropdown', rect: { x: 0, y: 0, w: 4, h: 2 }, title: 'Label',
  source: { type: 'web_api', connection_id: 'work', options_id: 'labels' },
};
const info = (n: number): DropdownState => ({
  status: 'ready',
  options: Array.from({ length: n }, (_, i) => ({ value: `label-${i}`, label: `Label ${i}`, group: null })),
  selected: null,
  message: null,
});

describe('DropdownBlock', () => {
  afterEach(cleanup);

  it('a short list with nothing used yet stays a plain drop down', () => {
    render(DropdownBlock, { block, info: info(5), value: null });
    expect(screen.getByRole('combobox', { name: 'Label' }).tagName).toBe('SELECT');
  });

  it('a long list can be searched', async () => {
    render(DropdownBlock, { block, info: info(40), value: null });
    const box = screen.getByRole('combobox', { name: 'Label' });
    expect(box.tagName).toBe('INPUT');
    await fireEvent.focus(box);
    await fireEvent.input(box, { target: { value: 'label 3' } });
    // Label 3, and Label 30 to 39.
    expect(screen.getAllByRole('option')).toHaveLength(11);
    await fireEvent.pointerDown(screen.getByRole('option', { name: 'Label 34' }));
    expect((box as HTMLInputElement).value).toBe('Label 34');
  });
});

describe('DropdownBlock that the service searches', () => {
  afterEach(() => {
    cleanup();
    setApiForTests(undefined);
  });

  it('asks the service with what is typed, keeps the choice, and starts on the first entry', async () => {
    const asked: string[] = [];
    setApiForTests(
      memoryApi({
        options: async (_c, list) => {
          asked.push(list);
          return list.endsWith('?ana') ? [{ value: 'a1', label: 'Ana Lopez (ana@x.io)', group: null }] : [];
        },
      }),
    );
    const people: Dropdown = { ...block, id: 'assignee', title: 'Assignee', remember: false };
    const start: DropdownState = { status: 'ready', options: [{ value: '@me', label: 'Me', group: null }], selected: '@me', message: null, search: true };
    render(DropdownBlock, { block: people, info: start, value: '@me', sessionId: 3 });
    const box = screen.getByRole('combobox', { name: 'Assignee' }) as HTMLInputElement;
    // a list the service searches is a search box even with one entry
    expect(box.tagName).toBe('INPUT');
    await fireEvent.focus(box);
    await fireEvent.input(box, { target: { value: 'ana' } });
    // the service is asked once the typing pauses, with what is typed
    await waitFor(() => expect(asked).toEqual(['assignee?ana']), { timeout: 2000 });
    // what it found is shown as it is (found by e-mail too, which the label alone might not match)
    await waitFor(() => expect(screen.getByRole('option', { name: 'Ana Lopez (ana@x.io)' })).toBeTruthy());
    await fireEvent.pointerDown(screen.getByRole('option', { name: 'Ana Lopez (ana@x.io)' }));
    expect(box.value).toBe('Ana Lopez (ana@x.io)');
  });
});

const channel: Dropdown = { ...block, id: 'channel', title: 'Channel', rect: { x: 0, y: 0, w: 5, h: 1 } };
const o = (value: string, label: string, server: string, category: string | null = null) => ({
  value, label, group: null, server, category,
});
const discord = (options: ReturnType<typeof o>[]): DropdownState => ({ status: 'ready', options, selected: null, message: null });
const twoServers = discord([
  o('1', '#general', 'Acme'),
  o('2', '#bugs', 'Acme', 'Support'),
  o('3', '#ideas', 'Acme', 'Product'),
  o('4', '#lounge', 'Friends'),
  o('5', '#games', 'Friends'),
]);
const select = (name: string) => screen.queryByRole('combobox', { name }) as HTMLSelectElement | null;
const listed = () => within(screen.getByRole('listbox')).getAllByRole('option');
const shown = () => (screen.getByRole('combobox', { name: 'Channel' }) as HTMLInputElement).value;

describe('DropdownBlock with servers and categories', () => {
  afterEach(cleanup);

  it('asks which server, then which category, then which channel', async () => {
    render(DropdownBlock, { block: channel, info: twoServers, value: '1' });
    expect(select('Server')!.value).toBe('Acme');
    expect(select('Category')!.value).toBe('');
    expect(shown()).toBe('#general');

    // Another server: its channels only, and the first one is chosen.
    await fireEvent.change(select('Server')!, { target: { value: 'Friends' } });
    expect(shown()).toBe('#lounge');
    // Friends has no categories, so that step is gone.
    expect(select('Category')).toBeNull();
    await fireEvent.focus(screen.getByRole('combobox', { name: 'Channel' }));
    expect(listed().map((x) => x.textContent?.trim())).toEqual(['#lounge', '#games']);
  });

  it('narrows to a category and picks its first channel', async () => {
    render(DropdownBlock, { block: channel, info: twoServers, value: '1' });
    await fireEvent.change(select('Category')!, { target: { value: 'Support' } });
    expect(shown()).toBe('#bugs');
  });

  it('skips the server step when there is one server, and the category step when there is one', () => {
    const one = discord([o('1', '#general', 'Acme', 'Only'), o('2', '#bugs', 'Acme', 'Only')]);
    render(DropdownBlock, { block: channel, info: one, value: '1' });
    expect(select('Server')).toBeNull();
    expect(select('Category')).toBeNull();
    expect(shown()).toBe('#general');
  });

  it('finds a channel of another server by typing its name', async () => {
    render(DropdownBlock, { block: channel, info: twoServers, value: '1' });
    const box = screen.getByRole('combobox', { name: 'Channel' });
    await fireEvent.focus(box);
    await fireEvent.input(box, { target: { value: 'games' } });
    await fireEvent.pointerDown(screen.getByRole('option', { name: /#games/ }));
    expect(shown()).toBe('#games');
    // The steps follow the choice.
    expect(select('Server')!.value).toBe('Friends');
  });

  it('lists the recent choices first, under a heading', async () => {
    const recent = [{ value: '4', label: '#lounge' }, { value: '2', label: '#bugs' }];
    render(DropdownBlock, { block: channel, info: twoServers, value: '1', recent });
    await fireEvent.focus(screen.getByRole('combobox', { name: 'Channel' }));
    expect(screen.getByText('Recently used')).toBeTruthy();
    const first = listed().slice(0, 2).map((x) => x.textContent?.replace(/\s+/g, ' ').trim());
    expect(first).toEqual(['#lounge Friends', '#bugs Acme · Support']);
  });

  it('says there is nothing to post in when the list is empty', () => {
    render(DropdownBlock, { block: channel, info: discord([]), value: null });
    expect(screen.getByText(/Nothing to post in yet/)).toBeTruthy();
  });
});

describe('an optional list (a thread to reply in)', () => {
  afterEach(cleanup);
  const thread: Dropdown = { ...block, id: 'thread', title: 'Thread', optional: true, narrow_by: 'title' };
  // the backend says an optional block may be left empty ("None") and typed in
  const optional = (info: DropdownState): DropdownState => ({ ...info, none: 'None', free: true });
  const threads = optional(discord([
    o('t1', 'Crash on save', 'Acme', '#bugs'),
    o('t2', 'Ideas', 'Acme', '#chat'),
    o('t3', 'crash in export', 'Acme', '#bugs'),
  ]));

  it('starts on none, and takes a pasted link', async () => {
    let value: string | null = '';
    const { component } = render(DropdownBlock, { block: thread, info: threads, value, narrowText: '' });
    void component;
    const box = screen.getByRole('combobox', { name: 'Thread' }) as HTMLInputElement;
    expect(box.value).toBe('None');
    await fireEvent.input(box, { target: { value: 'https://discord.com/channels/1/2' } });
    expect(box.value).toBe('https://discord.com/channels/1/2');
    void value;
  });

  it('is only "None" and a box to paste in when the service has no list', () => {
    render(DropdownBlock, { block: thread, info: optional(discord([])), value: '' });
    const box = screen.getByRole('combobox', { name: 'Thread' }) as HTMLInputElement;
    expect(box.value).toBe('None');
    expect(screen.queryByText(/Nothing to post in yet/)).toBeNull();
  });

  it('lists its entry for nothing first, as the list names it, and can go back to it (#140)', async () => {
    const parent: Dropdown = { ...block, id: 'parent', title: 'Parent' };
    const info: DropdownState = { ...discord([o('OOP-3', 'OOP-3  hey', 'Acme', '#x')]), none: 'No parent', free: true };
    render(DropdownBlock, { block: parent, info, value: 'OOP-3' });
    const box = screen.getByRole('combobox', { name: 'Parent' }) as HTMLInputElement;
    await fireEvent.focus(box);
    expect(screen.getAllByRole('option')[0]!.textContent).toContain('No parent');
    await fireEvent.pointerDown(screen.getByRole('option', { name: 'No parent' }));
    expect(box.value).toBe('No parent');
  });

  it('narrows to the threads named like the title, and can show all', async () => {
    render(DropdownBlock, { block: thread, info: threads, value: '', narrowText: 'crash' });
    expect(screen.getByText(/Showing the 2 with “crash” in the name/)).toBeTruthy();
    const box = screen.getByRole('combobox', { name: 'Thread' });
    await fireEvent.focus(box);
    // "None", then the two named like the title
    expect(listed()).toHaveLength(3);
    await fireEvent.click(screen.getByRole('button', { name: 'Show all' }));
    await fireEvent.focus(box);
    expect(listed()).toHaveLength(4);
  });

  it('says so when no thread has the title in its name', () => {
    render(DropdownBlock, { block: thread, info: threads, value: '', narrowText: 'zzz' });
    expect(screen.getByText(/None has “zzz” in the name, so all are shown/)).toBeTruthy();
  });
});

describe('the server and category the person picked', () => {
  afterEach(cleanup);
  const acme = discord([
    o('1', '#general', 'Acme'),
    o('2', '#bugs', 'Acme', 'Support'),
    o('3', '#help', 'Acme', 'Support'),
    o('4', '#ideas', 'Acme', 'Product'),
    o('5', '#lounge', 'Friends'),
  ]);
  const box = () => screen.getByRole('combobox', { name: 'Channel' });

  it('stay where they are while a channel is chosen inside them', async () => {
    render(DropdownBlock, { block: channel, info: acme, value: '2' });
    await fireEvent.change(select('Category')!, { target: { value: 'Support' } });
    await fireEvent.focus(box());
    await fireEvent.pointerDown(screen.getByRole('option', { name: /#help/ }));
    expect(shown()).toBe('#help');
    expect(select('Category')!.value).toBe('Support');
    expect(select('Server')!.value).toBe('Acme');
    // and again: choosing never resets what is above it
    await fireEvent.focus(box());
    await fireEvent.pointerDown(screen.getByRole('option', { name: /#bugs/ }));
    expect(select('Category')!.value).toBe('Support');
  });

  it('move to a category only when the channel found by searching is in another one', async () => {
    render(DropdownBlock, { block: channel, info: acme, value: '2' });
    await fireEvent.change(select('Category')!, { target: { value: 'Support' } });
    await fireEvent.focus(box());
    await fireEvent.input(box(), { target: { value: 'ideas' } });
    await fireEvent.pointerDown(screen.getByRole('option', { name: /#ideas/ }));
    expect(shown()).toBe('#ideas');
    expect(select('Category')!.value).toBe('Product');
  });

  it('move to a server only when the channel found by searching is in another one', async () => {
    render(DropdownBlock, { block: channel, info: acme, value: '2' });
    await fireEvent.change(select('Category')!, { target: { value: 'Support' } });
    await fireEvent.focus(box());
    await fireEvent.input(box(), { target: { value: 'lounge' } });
    await fireEvent.pointerDown(screen.getByRole('option', { name: /#lounge/ }));
    expect(select('Server')!.value).toBe('Friends');
    // the other server has no categories to choose between
    expect(select('Category')).toBeNull();
  });
});

describe('a path that goes on to the threads inside the channel', () => {
  afterEach(() => {
    cleanup();
    setApiForTests(undefined);
    localStorage.clear();
  });
  const path: Dropdown = { ...channel, id: 'where', title: 'Where to post', deeper: [{ list: 'threads', field: 'thread' }] };

  it('shows the second step once a channel is chosen, and none before', async () => {
    setApiForTests(memoryApi({ options: () => [{ value: 't1', label: 'Slow start', group: null }] }));
    render(DropdownBlock, { block: path, info: twoServers, value: null, sessionId: 4, layoutId: 'lay' });
    expect(screen.queryByRole('combobox', { name: 'Thread or post' })).toBeNull();
    cleanup();
    render(DropdownBlock, { block: path, info: twoServers, value: '2', sessionId: 4, layoutId: 'lay' });
    await waitFor(() => expect((screen.getByRole('combobox', { name: 'Thread or post' }) as HTMLInputElement).disabled).toBe(false));
  });

  it('shows no second step for a block that does not go deeper', () => {
    render(DropdownBlock, { block: channel, info: twoServers, value: '2' });
    expect(screen.queryByRole('combobox', { name: 'Thread or post' })).toBeNull();
  });

  it('leaves the channel list alone: the title narrows the threads, not the channels', async () => {
    setApiForTests(memoryApi({ options: () => [] }));
    render(DropdownBlock, { block: { ...path, narrow_by: 'title' }, info: twoServers, value: '2', narrowText: 'bugs', sessionId: 4, layoutId: 'lay' });
    await waitFor(() => expect(screen.queryByText(/with “bugs” in the name/)).toBeNull());
    expect(select('Server')).toBeTruthy();
  });
});

describe('DropdownBlock: a path of several steps (#136)', () => {
  afterEach(() => {
    cleanup();
    setApiForTests(undefined);
    localStorage.clear();
  });
  const project: Dropdown = {
    ...block, id: 'where', title: 'Project', rect: { x: 0, y: 0, w: 5, h: 2 },
    source: { type: 'web_api', connection_id: 'jira', options_id: 'projects' },
    deeper: [{ list: 'issue_types', field: 'issuetype' }, { list: 'parents', field: 'parent' }],
  };
  const info: DropdownState = {
    status: 'ready', selected: null, message: null,
    options: [{ value: 'OOP', label: 'OOPSIES (OOP)', group: null }],
    steps: [{ label: 'Issue type', none: null, free: false }, { label: 'Parent issue', none: 'No parent', free: true }],
  };

  it('asks each step for what is inside the choices before it, and starts a step that must be chosen on its first', async () => {
    const asked: string[] = [];
    setApiForTests(memoryApi({
      options: (_c, list) => {
        asked.push(list);
        return list === 'where:OOP'
          ? [{ value: '10001', label: 'Oopsie', group: null }, { value: '10002', label: 'Task', group: null }]
          : [{ value: 'OOP-7', label: 'OOP-7  Export', group: 'Assigned to you' }];
      },
    }));
    render(DropdownBlock, { block: project, info, value: 'OOP', sessionId: 4, layoutId: 'lay' });
    const type = () => screen.getByRole('combobox', { name: 'Issue type' }) as HTMLInputElement;
    await waitFor(() => expect(type().value).toBe('Oopsie'));
    // the issue type is chosen: its parents, "No parent" first
    const parent = () => screen.getByRole('combobox', { name: 'Parent issue' }) as HTMLInputElement;
    await waitFor(() => expect(parent().disabled).toBe(false));
    expect(parent().value).toBe('No parent');
    expect(asked).toEqual(['where:OOP', 'where:OOP/10001']);
    await fireEvent.focus(type());
    await fireEvent.pointerDown(screen.getByRole('option', { name: 'Task' }));
    await waitFor(() => expect(asked).toContain('where:OOP/10002'));
  });

  const lists = (list: string) =>
    list === 'where:OOP'
      ? [{ value: '10001', label: 'Oopsie', group: null }, { value: '10002', label: 'Task', group: null }]
      : [{ value: '@new', label: 'New parent issue', group: null }, { value: 'OOP-7', label: 'OOP-7  Export', group: null }];
  const pick = async (box: string, option: string | RegExp) => {
    await fireEvent.focus(screen.getByRole('combobox', { name: box }));
    await fireEvent.pointerDown(screen.getByRole('option', { name: option }));
  };
  const parent = () => screen.getByRole('combobox', { name: 'Parent issue' }) as HTMLInputElement;

  it('puts the steps side by side unless the layout stacks them (#145)', () => {
    setApiForTests(memoryApi({ options: () => [] }));
    const { container } = render(DropdownBlock, { block: project, info, value: 'OOP', sessionId: 4, layoutId: 'lay' });
    expect(container.querySelector('.dd.across')).toBeTruthy();
    cleanup();
    const stacked = render(DropdownBlock, { block: { ...project, stacked: true }, info, value: 'OOP', sessionId: 4, layoutId: 'lay' });
    expect(stacked.container.querySelector('.dd')).toBeTruthy();
    expect(stacked.container.querySelector('.dd.across')).toBeNull();
  });

  it('starts the later steps over when an earlier one changes (#145)', async () => {
    setApiForTests(memoryApi({ options: (_c, list) => lists(list) }));
    render(DropdownBlock, { block: project, info, value: 'OOP', sessionId: 4, layoutId: 'lay' });
    await waitFor(() => expect(parent().disabled).toBe(false));
    await pick('Parent issue', /OOP-7/);
    expect(parent().value).toBe('OOP-7  Export');
    await pick('Issue type', 'Task');
    await waitFor(() => expect(parent().value).toBe('No parent'));
  });

  it('asks for the name of a new parent under it (#146)', async () => {
    setApiForTests(memoryApi({ options: (_c, list) => lists(list) }));
    render(DropdownBlock, { block: project, info, value: 'OOP', sessionId: 4, layoutId: 'lay' });
    await waitFor(() => expect(parent().disabled).toBe(false));
    expect(screen.queryByRole('textbox', { name: 'Name of the new one' })).toBeNull();
    await pick('Parent issue', 'New parent issue');
    const name = screen.getByRole('textbox', { name: 'Name of the new one' }) as HTMLInputElement;
    await fireEvent.input(name, { target: { value: 'Checkout epic' } });
    // the choice keeps its name in the list, and the name stays typed
    expect(parent().value).toBe('New parent issue');
    expect(name.value).toBe('Checkout epic');
  });

  it('opens a list only from its box: its title is not a control (#151)', () => {
    setApiForTests(memoryApi({ options: () => [] }));
    render(DropdownBlock, { block: project, info, value: 'OOP', sessionId: 4, layoutId: 'lay' });
    const title = screen.getByText('Project');
    expect(title.tagName).toBe('SPAN');
    expect(title.closest('label')).toBeNull();
    // still the box's name for a screen reader
    expect(screen.getByRole('combobox', { name: 'Project' })).toBeTruthy();
  });
});

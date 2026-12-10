import { afterEach, describe, expect, it } from 'vitest';
import { cleanup, fireEvent, render, screen } from '@testing-library/svelte';
import Properties from './Properties.svelte';
import type { Block, ConnectionView } from '../../lib/types';
import { setApiForTests } from '../../lib/ipc';
import { memoryApi } from '../../lib/memoryApi';

afterEach(cleanup);

const rect = (y: number) => ({ x: 0, y, w: 4, h: 2 });
const jira = {
  id: 'work', name: 'Work', kind: 'jira', kind_label: 'Jira', enabled: true, state: 'connected', secrets: [],
  describe: { summary: '', fields: [{ key: 'summary', label: 'Summary', hint: '', list: null }, { key: 'description', label: 'Description', hint: '', list: null }], lists: [{ id: 'projects', label: 'Projects', param: null }] },
  capabilities: { text: true, files: true, screenshot: true, video: true },
} as unknown as ConnectionView;

function dropdown(extra: Record<string, unknown> = {}): Block {
  return {
    id: 'dropdown-1', rect: rect(2), type: 'dropdown', title: 'Channel',
    source: { type: 'web_api', connection_id: 'work', options_id: 'projects' }, ...extra,
  } as Block;
}
const title: Block = { id: 'text-1', rect: rect(0), type: 'text', title: 'Title', placement: 'above', role: 'plain', default_text: '' } as Block;

function open(block: Block, blocks: Block[] = [block]) {
  return render(Properties, {
    block, blocks, rules: [], infoTypes: [], connections: [jira], variables: [], issues: [],
    onrect: () => true, onremove: () => {},
  });
}

describe('Properties: a dropdown fed by a service', () => {
  it('remembers the last choices unless that is switched off', async () => {
    const block = dropdown() as Block & { remember?: boolean };
    open(block);
    const box = screen.getByRole('switch', { name: 'Remember the last choices' }) as HTMLInputElement;
    expect(box.checked).toBe(true);
    await fireEvent.click(box);
    expect(block.remember).toBe(false);
  });

  it('can be left empty', async () => {
    const block = dropdown() as Block & { optional?: boolean };
    open(block);
    const box = screen.getByRole('switch', { name: 'Allow no choice' }) as HTMLInputElement;
    expect(box.checked).toBe(false);
    await fireEvent.click(box);
    expect(block.optional).toBe(true);
  });

  it('can be narrowed by a text block, and back to nothing', async () => {
    const block = dropdown() as Block & { narrow_by?: string | null };
    open(block, [title, block]);
    const pick = screen.getByLabelText('Narrow the list by') as HTMLSelectElement;
    await fireEvent.change(pick, { target: { value: 'text-1' } });
    expect(block.narrow_by).toBe('text-1');
    await fireEvent.change(pick, { target: { value: '' } });
    expect(block.narrow_by).toBeNull();
  });

  it('offers no narrowing when the layout has no text block', () => {
    open(dropdown());
    expect(screen.queryByLabelText('Narrow the list by')).toBeNull();
  });

  it('can go on to what is inside the choice, when the service has something inside it', async () => {
    const discord = {
      ...jira, id: 'chat', kind: 'discord',
      describe: {
        summary: '', fields: [],
        lists: [{ id: 'channels', label: 'Channels', param: null, inside: { list: 'threads', field: 'thread', label: 'Thread or post' } }],
      },
    } as unknown as ConnectionView;
    const block = dropdown({ source: { type: 'web_api', connection_id: 'chat', options_id: 'channels' } }) as Block & { deeper?: unknown };
    render(Properties, {
      block, blocks: [block], rules: [], infoTypes: [], connections: [discord], variables: [], issues: [],
      onrect: () => true, onremove: () => {},
    });
    const box = screen.getByRole('switch', { name: 'Go on to the thread or post' }) as HTMLInputElement;
    expect(box.checked).toBe(false);
    await fireEvent.click(box);
    expect(block.deeper).toEqual([{ list: 'threads', field: 'thread', scope: null }]);
    await fireEvent.click(box);
    expect(block.deeper).toBeUndefined();
  });

  it('offers each step of a longer path, one after the other (#136)', async () => {
    const steps = {
      ...jira,
      describe: {
        summary: '', fields: [],
        lists: [
          { id: 'projects', label: 'Projects', param: null, inside: { list: 'issue_types', field: 'issuetype', label: 'Issue type', none: null } },
          { id: 'issue_types', label: 'Issue types', param: 'project key', inside: { list: 'parents', field: 'parent', label: 'Parent issue', none: 'No parent' } },
        ],
      },
    } as unknown as ConnectionView;
    const block = dropdown({ source: { type: 'web_api', connection_id: 'work', options_id: 'projects' }, deeper: [{ list: 'issue_types', field: 'issuetype' }] }) as Block & { deeper?: unknown };
    render(Properties, {
      block, blocks: [block], rules: [], infoTypes: [], connections: [steps], variables: [], issues: [],
      onrect: () => true, onremove: () => {},
    });
    const parent = screen.getByRole('switch', { name: 'Go on to the parent issue' }) as HTMLInputElement;
    expect(parent.checked).toBe(false);
    await fireEvent.click(parent);
    expect(block.deeper).toEqual([{ list: 'issue_types', field: 'issuetype', scope: null }, { list: 'parents', field: 'parent', scope: null }]);
    // the first off: the path stops at the project
    await fireEvent.click(screen.getByRole('switch', { name: 'Go on to the issue type' }));
    expect(block.deeper).toBeUndefined();
  });

  it('lets a step list only the narrower list the service offers (#140)', async () => {
    const steps = {
      ...jira,
      describe: {
        summary: '', fields: [],
        lists: [
          { id: 'projects', label: 'Projects', param: null, inside: { list: 'parents', field: 'parent', label: 'Parent issue' } },
          { id: 'parents', label: 'Parents', param: 'project key', none: 'No parent', scopes: [['mine', 'Only the ones assigned to you']] },
        ],
      },
    } as unknown as ConnectionView;
    const block = dropdown({ source: { type: 'web_api', connection_id: 'work', options_id: 'projects' }, deeper: [{ list: 'parents', field: 'parent' }] }) as Block & { deeper?: { scope?: string | null }[] };
    render(Properties, {
      block, blocks: [block], rules: [], infoTypes: [], connections: [steps], variables: [], issues: [],
      onrect: () => true, onremove: () => {},
    });
    await fireEvent.change(screen.getByRole('combobox', { name: 'Lists' }), { target: { value: 'mine' } });
    expect(block.deeper![0]!.scope).toBe('mine');
  });

  it('picks the field of a list of a field’s values by its name, never by an id (#115, #116)', async () => {
    const asked: string[] = [];
    setApiForTests(memoryApi({
      options: (_c, list) => (asked.push(list), list === 'fields' ? [{ value: 'customfield_10050', label: 'Platform', group: null }] : []),
    }));
    const values = { id: 'suggestions', label: 'Values of one of your Jira fields', param: 'field', search: true, param_from: 'fields' };
    const withFields = { ...jira, describe: { ...jira.describe, lists: [...jira.describe.lists, values] } } as ConnectionView;
    const block = dropdown({ source: { type: 'web_api', connection_id: 'work', options_id: 'suggestions' } }) as Block & { source: { options_id: string } };
    render(Properties, {
      block, blocks: [block], rules: [], infoTypes: [], connections: [withFields], variables: [], issues: [],
      onrect: () => true, onremove: () => {},
    });
    const field = screen.getByRole('combobox', { name: 'Field' });
    await fireEvent.focus(field);
    await fireEvent.pointerDown(await screen.findByRole('option', { name: 'Platform' }));
    expect(asked).toEqual(['fields']);
    expect(block.source.options_id).toBe('suggestions:customfield_10050');
    setApiForTests(undefined);
  });

  it('starts on a choice picked from the list, a team found by name (#122)', async () => {
    const asked: string[] = [];
    setApiForTests(memoryApi({
      options: (_c, list) => (asked.push(list), list === 'teams?web' ? [{ value: 't1', label: 'Web team', group: null }] : []),
    }));
    const teams = { id: 'teams', label: 'Teams (search by name)', param: null, search: true };
    const withTeams = { ...jira, describe: { ...jira.describe, lists: [...jira.describe.lists, teams] } } as ConnectionView;
    const block = dropdown({ source: { type: 'web_api', connection_id: 'work', options_id: 'teams' } }) as Block & { starts_on?: unknown };
    render(Properties, {
      block, blocks: [block], rules: [], infoTypes: [], connections: [withTeams], variables: [], issues: [],
      onrect: () => true, onremove: () => {},
    });
    const box = screen.getByRole('combobox', { name: 'Starts on' });
    await fireEvent.focus(box);
    await fireEvent.input(box, { target: { value: 'web' } });
    await fireEvent.pointerDown(await screen.findByRole('option', { name: 'Web team' }, { timeout: 2000 }));
    expect(asked).toContain('teams?web');
    expect(block.starts_on).toEqual({ value: 't1', label: 'Web team' });
    setApiForTests(undefined);
  });

  it('offers no second step for a list with nothing inside its choices', () => {
    open(dropdown());
    expect(screen.queryByRole('switch', { name: /Go on to/ })).toBeNull();
  });

  it('keeps these options off a list of Claude chats, which have their own order', () => {
    open(dropdown({ source: { type: 'claude_chats' } }));
    expect(screen.queryByRole('switch', { name: 'Remember the last choices' })).toBeNull();
  });
});

describe('Properties: a text block', () => {
  it('offers the formatting buttons for plain text, on unless switched off', async () => {
    const block = { ...title, role: 'plain' } as Block & { formatting?: boolean };
    open(block);
    const box = screen.getByRole('switch', { name: 'Formatting buttons' }) as HTMLInputElement;
    expect(box.checked).toBe(true);
    await fireEvent.click(box);
    expect(block.formatting).toBe(false);
    await fireEvent.click(box);
    expect(block.formatting).toBe(true);
  });

  it('sets a log viewer to start on the recording, and to read its times as UTC', async () => {
    const log = { id: 'l', type: 'log_view', rect: { x: 0, y: 0, w: 4, h: 3 }, title: 'Log' } as Block & { during?: boolean; utc?: boolean };
    open(log);
    await fireEvent.click(screen.getByRole('switch', { name: 'Start on the lines written during the recording' }));
    await fireEvent.click(screen.getByRole('switch', { name: 'The times in the files are UTC' }));
    expect([log.during, log.utc]).toEqual([true, true]);
    // how its lines write their time, with what a time looks like in it
    const format = screen.getByRole('combobox', { name: 'How the lines write their time' });
    await fireEvent.input(format, { target: { value: '[YYYY_MM_DD] HH:mm -' } });
    expect((log as { time_format?: string }).time_format).toBe('[YYYY_MM_DD] HH:mm -');
    expect(screen.getByText(/Lines start like/).textContent).toMatch(/\[\d{4}_\d{2}_\d{2}\] \d{2}:\d{2} -/);
    await fireEvent.input(format, { target: { value: '' } });
    expect((log as { time_format?: string }).time_format).toBeUndefined();
  });

  it('locks the box to one line high when ticked, for any role', async () => {
    const block = { ...title, role: 'prompt' } as Block & { one_line?: boolean };
    open(block);
    const box = screen.getByRole('switch', { name: 'One line high' }) as HTMLInputElement;
    expect(box.checked).toBe(false);
    await fireEvent.click(box);
    expect(block.one_line).toBe(true);
    await fireEvent.click(box);
    expect(block.one_line).toBeUndefined();
  });

  it('sends the box in the field chosen for each sharing button, one box per field', async () => {
    const box = { ...title, id: 'notes' } as Block;
    const other = { ...title, id: 'other' } as Block;
    const send = {
      id: 'send', rect: rect(4), type: 'sharing_button', label: 'Send to Jira', connection_id: 'work', prompt_block_id: null,
      mappings: [{ field: 'description', source: { kind: 'block', value: 'other' } }, { field: 'summary', source: { kind: 'block', value: 'other' } }],
      on_success: 'close_window',
    } as unknown as Extract<Block, { type: 'sharing_button' }>;
    open(box, [box, other, send]);
    const field = screen.getByRole('combobox', { name: 'Field of Send to Jira' }) as HTMLSelectElement;
    expect(field.value).toBe('');
    // the message field is marked: that is where formatting goes
    expect([...field.options].find((o) => o.value === 'description')?.textContent).toBe('Description (formatted)');
    await fireEvent.change(field, { target: { value: 'summary' } });
    expect(send.mappings).toEqual([
      { field: 'description', source: { kind: 'block', value: 'other' } },
      { field: 'summary', source: { kind: 'block', value: 'notes' } },
    ]);
    // moved to the description: out of the summary, and the description's box gives way
    await fireEvent.change(field, { target: { value: 'description' } });
    expect(send.mappings).toEqual([{ field: 'description', source: { kind: 'block', value: 'notes' } }]);
    await fireEvent.change(field, { target: { value: '' } });
    expect(send.mappings).toEqual([]);
  });

  it('says how to send the box when the layout has no sharing button', () => {
    open({ ...title } as Block);
    expect(screen.getByText(/Add a sharing button to the layout/)).toBeTruthy();
  });

  it('has no formatting for a prompt or a zip name', () => {
    open({ ...title, role: 'prompt' } as Block);
    expect(screen.queryByRole('switch', { name: 'Formatting buttons' })).toBeNull();
  });
});


describe('Properties: the places a sharing button sends to (#134)', () => {
  // no capabilities: the panel then says nothing of what the service takes
  const work = { ...jira, capabilities: null } as unknown as ConnectionView;
  const discord = { ...work, id: 'chat', name: 'Team chat', kind: 'discord', kind_label: 'Discord' } as unknown as ConnectionView;
  const button = () => ({
    id: 'send', rect: rect(4), type: 'sharing_button', label: 'Report', connection_id: 'work', prompt_block_id: null,
    mappings: [{ field: 'summary', source: { kind: 'block', value: 'notes' } }], on_success: 'keep_open',
    also: [{ connection_id: 'chat', mappings: [] }],
  }) as unknown as Extract<Block, { type: 'sharing_button' }>;
  const show = (b: Block, blocks: Block[] = [b]) =>
    render(Properties, { block: b, blocks, rules: [], infoTypes: [], connections: [work, discord], variables: [], issues: [], onrect: () => true, onremove: () => {} });

  it('has a tab per place; each edits where its place goes and its own fields', async () => {
    const send = button();
    show(send);
    const tabs = screen.getAllByRole('tab');
    expect(tabs.map((x) => x.textContent)).toEqual(['Work', 'Team chat']);
    expect((screen.getByRole('combobox', { name: 'Share to' }) as HTMLSelectElement).value).toBe('work');
    await fireEvent.click(tabs[1]!);
    const to = screen.getByRole('combobox', { name: 'Share to' }) as HTMLSelectElement;
    expect(to.value).toBe('chat');
    await fireEvent.change(to, { target: { value: 'work' } });
    // the place changed, not the button
    expect(send.also![0]!.connection_id).toBe('work');
    expect(send.connection_id).toBe('work');
    expect(send.mappings).toHaveLength(1);
  });

  it('adds a place with + and stops sending to one with its ✕', async () => {
    const send = button();
    show(send);
    await fireEvent.click(screen.getByRole('button', { name: 'Send to one more place' }));
    expect(send.also).toEqual([{ connection_id: 'chat', mappings: [] }, { connection_id: null, mappings: [] }]);
    await fireEvent.click(screen.getByRole('button', { name: 'Stop sending to Team chat' }));
    expect(send.also).toEqual([{ connection_id: null, mappings: [] }]);
  });

  it('opens what was made when asked', async () => {
    const send = button();
    show(send);
    await fireEvent.click(screen.getByRole('switch', { name: 'Open what was made (the ticket, the post) once it is sent' }));
    expect(send.open_link).toBe(true);
  });

  it('lets a text be sent in a field of each place', async () => {
    const notes = { ...title, id: 'notes' } as Block;
    const send = button();
    show(notes, [notes, send]);
    // the button's place and its other one: a field each
    expect(screen.getByRole('combobox', { name: 'Field of Report → Work' })).toBeTruthy();
    await fireEvent.change(screen.getByRole('combobox', { name: 'Field of Report → Team chat' }), { target: { value: 'description' } });
    expect(send.also![0]!.mappings).toEqual([{ field: 'description', source: { kind: 'block', value: 'notes' } }]);
  });
});

describe('Properties: a Tabs block', () => {
  it('locks and unlocks each tab with the lock beside its name', async () => {
    const tabs = {
      id: 'tabs', type: 'tabs', rect: { x: 0, y: 0, w: 8, h: 4 }, tabs: [{ name: 'Logs', blocks: [] as string[] }, { name: 'Other' }],
    } as Extract<Block, { type: 'tabs' }>;
    open(tabs);
    await fireEvent.click(screen.getByRole('button', { name: 'Lock Logs' }));
    expect(tabs.tabs[0]!.locked).toBe(true);
    expect(tabs.tabs[1]!.locked).toBeUndefined();
    cleanup();
    open(tabs);
    const unlock = screen.getByRole('button', { name: 'Unlock Logs' });
    expect(unlock.getAttribute('aria-pressed')).toBe('true');
    await fireEvent.click(unlock);
    expect('locked' in tabs.tabs[0]!).toBe(false);
  });
});

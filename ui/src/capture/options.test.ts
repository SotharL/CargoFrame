import { describe, expect, it } from 'vitest';
import { loadDropdowns, waitFor, waiting, withFailure, withOptions } from './options';
import { demoSession } from './demo';
import type { DropdownState, SessionView } from '../lib/types';

const loading: DropdownState = { status: 'loading', options: [], selected: null, message: null };
const opts = [
  { value: 'a', label: 'A', group: null },
  { value: 'b', label: 'B', group: null },
];

describe('dropdown lists', () => {
  it('picks the first option, or keeps a choice that is still offered', () => {
    expect(withOptions(loading, opts, null).selected).toBe('a');
    expect(withOptions(loading, opts, 'b').selected).toBe('b');
    expect(withOptions(loading, opts, 'gone').selected).toBe('a');
    const none = withOptions(loading, [], null);
    expect(none.selected).toBeNull();
    expect(none.message).toMatch(/no options/);
  });

  it('keeps what the list is: searched by the service, after a choice, narrowed (the 51 people)', () => {
    const people: DropdownState = { ...loading, search: true, after: ['project'], filters: [{ field: 'labels', block: 'l' }] };
    const ready = withOptions(people, opts, null);
    expect([ready.search, ready.after, ready.filters]).toEqual([true, ['project'], [{ field: 'labels', block: 'l' }]]);
  });

  it('starts on the choice set in the builder, after the last one used (#122)', () => {
    const start = { value: 'b', label: 'B' };
    const set = { prefer: [], optional: false, start };
    expect(withOptions(loading, opts, null, set).selected).toBe('b');
    expect(withOptions(loading, opts, null, { ...set, prefer: ['a'] }).selected).toBe('a');
    expect(withOptions(loading, opts, null, { ...set, optional: true }).selected).toBe('b');
    // a list read whole that no longer holds it: its first option
    expect(withOptions(loading, opts, null, { ...set, start: { value: 'gone', label: 'Gone' } }).selected).toBe('a');
    // a list the service searches holds only what was found: the choice is listed first
    const teams = withOptions({ ...loading, search: true }, opts, null, { ...set, start: { value: 't9', label: 'Team 9' } });
    expect([teams.selected, teams.options[0]]).toEqual(['t9', { value: 't9', label: 'Team 9', group: null }]);
  });

  it('says to reconnect when the sign-in expired', () => {
    const f = withFailure(loading, 'Sign-in expired.', true);
    expect(f.status).toBe('needs_connection');
    expect(f.message).toContain('Reconnect it in Settings');
    expect(withFailure(loading, 'No network.', false).message).toBe('No network.');
  });

  it('loads every loading dropdown, reports failures, and drops answers for an old capture', async () => {
    const view = await demoSession();
    view.dropdowns['proj'] = { ...loading };
    view.dropdowns['other'] = { ...loading };
    const seen: Record<string, DropdownState> = {};
    const api = {
      fetchOptions: async (_s: number, block: string) => {
        if (block === 'other') throw { message: 'Rejected.', reconnect: true };
        return opts;
      },
    };
    await loadDropdowns(api, view, () => true, (id, next) => {
      seen[id] = next(view.dropdowns[id]!);
    });
    expect(seen['proj']!.status).toBe('ready');
    expect(seen['proj']!.selected).toBe('a');
    expect(seen['other']!.status).toBe('needs_connection');
    expect(seen['other']!.message).toContain('Reconnect');
    // the ready demo dropdown (Claude chats) is not fetched
    expect(seen['chat']).toBeUndefined();

    const stale: string[] = [];
    await loadDropdowns(api, view, () => false, (id) => stale.push(id));
    expect(stale).toEqual([]);
  });
});

describe('a list that comes after another choice (#82)', () => {
  const view = {
    layout: { id: 'l', name: 'L', blocks: [
      { id: 'proj', type: 'dropdown', title: 'Project', rect: { x: 0, y: 0, w: 4, h: 1 }, source: { type: 'web_api', connection_id: 'jira', options_id: 'projects' } },
      { id: 'type', type: 'dropdown', title: 'Issue type', rect: { x: 4, y: 0, w: 4, h: 1 }, source: { type: 'web_api', connection_id: 'jira', options_id: 'issue_types' } },
    ] },
  } as unknown as SessionView;

  it('waits for the first block not filled, and is asked with every choice, in order', () => {
    expect(waitFor(view, { dropdowns: { proj: null }, texts: {} }, ['proj', 'type'])).toEqual({ missing: 'Project' });
    expect(waitFor(view, { dropdowns: { proj: 'OOP', type: null }, texts: {} }, ['proj', 'type'])).toEqual({ missing: 'Issue type' });
    expect(waitFor(view, { dropdowns: { proj: ' OOP ', type: '20' }, texts: {} }, ['proj', 'type'])).toEqual({ given: 'OOP/20' });
  });

  it('shows nothing to choose while it waits, and says what first', () => {
    const w = waiting({ status: 'ready', options: [{ value: '1', label: 'Bug', group: null }], selected: '1', message: null }, 'Project');
    expect(w).toMatchObject({ status: 'waiting', options: [], selected: null, message: 'Choose “Project” first' });
  });
});

describe('filterQuery', () => {
  it('asks along what the blocks that narrow a list hold, and nothing when they are empty', async () => {
    const { filterQuery } = await import('./options');
    const values = { texts: {}, dropdowns: { type: '10002', comp: null }, tags: { labels: ['crash', 'g;p=u'] } };
    const filters = [
      { field: 'issuetype', block: 'type' },
      { field: 'labels', block: 'labels' },
      { field: 'components', block: 'comp' },
    ];
    expect(filterQuery(values, filters)).toBe('@issuetype=10002;labels=crash,g p u');
    expect(filterQuery({ texts: {}, dropdowns: {}, tags: {} }, filters)).toBe('');
    expect(filterQuery(values, undefined)).toBe('');
  });
});

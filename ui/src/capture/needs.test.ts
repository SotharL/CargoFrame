import { describe, expect, it } from 'vitest';
import { demoSession } from './demo';
import { initialValues } from './values';
import { emptyNeeds, needsAsk, unsent } from './needs';
import { demoNeeds } from '../lib/demoReach';
import type { Block, SessionView } from '../lib/types';

type Button = Extract<Block, { type: 'sharing_button' }>;

/** The demo capture with a Jira button that maps a project, an issue type and a note. */
async function jira(): Promise<{ view: SessionView; button: Button }> {
  const view = await demoSession();
  view.layout!.blocks.push({
    id: 'type', type: 'dropdown', rect: { x: 0, y: 20, w: 4, h: 1 }, title: 'Issue type',
    source: { type: 'web_api', connection_id: 'jira', options_id: 'issue_types' },
  });
  view.dropdowns.type = { status: 'ready', options: [], selected: '10001', message: null };
  view.dropdowns.proj!.selected = 'SP';
  const button = view.layout!.blocks.find((b): b is Button => b.type === 'sharing_button')!;
  button.mappings = [
    { field: 'project', source: { kind: 'block', value: 'proj' } },
    { field: 'issuetype', source: { kind: 'block', value: 'type' } },
    { field: 'environment', source: { kind: 'block', value: 'note' } },
  ];
  view.sharing[button.id] = { enabled: true, reasons: [], mode: 'send', note: null, kind: 'jira', reach: null, needs: [] };
  return { view, button };
}

const required = [
  { value: 'summary', label: 'Summary', group: null },
  { value: 'components', label: 'Component/s', group: null },
  { value: 'environment', label: 'Environment', group: null },
];

describe('what Jira needs', () => {
  it('is asked for the project and issue type picked, for a new ticket only', async () => {
    const { view, button } = await jira();
    const values = initialValues(view);
    expect(needsAsk(view, button, values)).toBe('SP/10001');
    // an issue picked to update: Jira's create screen does not apply
    button.mappings.push({ field: 'issue', source: { kind: 'fixed', value: 'SP-12' } });
    expect(needsAsk(view, button, values)).toBeNull();
    button.mappings.pop();
    // nothing picked yet, or not Jira
    values.dropdowns.type = null;
    expect(needsAsk(view, button, values)).toBeNull();
    values.dropdowns.type = '10001';
    view.sharing[button.id]!.kind = 'github';
    expect(needsAsk(view, button, values)).toBeNull();
  });

  it('names a required field no block sends, and one whose block is empty', async () => {
    const { view, button } = await jira();
    const values = initialValues(view);
    values.texts.note = '';
    expect(unsent(view, button, values, required)).toEqual([
      'Jira needs “Component/s” for this issue type, and no block sends it',
      'Jira needs “Environment”: fill “Note”',
    ]);
    // the summary is always sent (the window's title when nothing else), a filled block is fine
    values.texts.note = 'Windows 11, RTX 4070';
    button.mappings.push({ field: 'components', source: { kind: 'fixed', value: 'Editor' } });
    expect(unsent(view, button, values, required)).toEqual([]);
  });
});

describe('what every share to a service needs', () => {
  it('names a block that sends it while empty, and lets the field that stands in for it do', async () => {
    const { view, button } = await jira();
    view.sharing[button.id]!.kind = 'slack';
    view.sharing[button.id]!.needs = demoNeeds('slack');
    view.layout!.blocks.push({
      id: 'where', type: 'dropdown', rect: { x: 0, y: 21, w: 4, h: 1 }, title: 'Where to post',
      source: { type: 'web_api', connection_id: 'slack', options_id: 'channels' },
    });
    view.dropdowns.where = { status: 'ready', options: [], selected: null, message: null };
    button.mappings = [{ field: 'channel', source: { kind: 'block', value: 'where' } }];
    const values = initialValues(view);
    values.dropdowns.where = '';
    expect(emptyNeeds(view, button, values)).toEqual(['“Channel” is needed: fill “Where to post”']);
    // a thread link says its channel
    button.mappings.push({ field: 'thread', source: { kind: 'fixed', value: 'https://x.slack.com/archives/C1/p1' } });
    expect(emptyNeeds(view, button, values)).toEqual([]);
    button.mappings.pop();
    // picked: fine
    values.dropdowns.where = 'C123';
    expect(emptyNeeds(view, button, values)).toEqual([]);
  });

  it('counts a thread picked inside a channel (a dropdown that goes deeper)', async () => {
    const { view, button } = await jira();
    view.sharing[button.id]!.needs = [{ field: 'channel', label: 'Channel', unless: 'thread' }];
    view.layout!.blocks.push({
      id: 'where', type: 'dropdown', rect: { x: 0, y: 21, w: 4, h: 1 }, title: 'Where',
      source: { type: 'web_api', connection_id: 'discord', options_id: 'channels' },
      deeper: [{ list: 'threads', field: 'thread' }],
    });
    // mapped to another field, so only its second step can stand in for the channel
    button.mappings = [
      { field: 'channel', source: { kind: 'fixed', value: '' } },
      { field: 'forum', source: { kind: 'block', value: 'where' } },
    ];
    const values = initialValues(view);
    values.dropdowns.where = 'C1';
    values.deeper.where = [{ value: '', label: '' }];
    expect(emptyNeeds(view, button, values)).toEqual([]); // a fixed empty value: the layout's problem
    values.deeper.where = [{ value: '987', label: 'Crash on start' }];
    expect(emptyNeeds(view, button, values)).toEqual([]);
  });

  it('asks Reddit what a subreddit requires, and names what is missing', async () => {
    const { view, button } = await jira();
    view.sharing[button.id]!.kind = 'reddit';
    button.mappings = [
      { field: 'subreddit', source: { kind: 'fixed', value: 'r/rust' } },
      { field: 'text', source: { kind: 'block', value: 'note' } },
    ];
    const values = initialValues(view);
    expect(needsAsk(view, button, values)).toBe('rust');
    values.texts.note = '';
    const asked = [
      { value: 'flair_id', label: 'Flair', group: null },
      { value: 'text', label: 'Text', group: null },
    ];
    expect(unsent(view, button, values, asked)).toEqual([
      'This subreddit requires “Flair”, and no block sends it',
      'This subreddit requires “Text”: fill “Note”',
    ]);
    // not a subreddit name: nothing is asked
    button.mappings[0] = { field: 'subreddit', source: { kind: 'fixed', value: 'not one/../x' } };
    expect(needsAsk(view, button, values)).toBeNull();
  });

  it('counts the issue type picked in a step of the project dropdown, and asks Jira about it (#136)', async () => {
    const { view, button } = await jira();
    view.sharing[button.id]!.needs = [{ field: 'issuetype', label: 'Issue type', unless: 'issue' }];
    view.layout!.blocks.push({
      id: 'where', type: 'dropdown', rect: { x: 0, y: 21, w: 4, h: 2 }, title: 'Project',
      source: { type: 'web_api', connection_id: 'jira', options_id: 'projects' },
      deeper: [{ list: 'issue_types', field: 'issuetype' }, { list: 'parents', field: 'parent' }],
    });
    button.mappings = [{ field: 'project', source: { kind: 'block', value: 'where' } }];
    const values = initialValues(view);
    values.dropdowns.where = 'OOP';
    values.deeper.where = [{ value: '', label: '' }, { value: '', label: '' }];
    expect(emptyNeeds(view, button, values)).toEqual(['“Issue type” is needed: fill “Project”']);
    expect(needsAsk(view, button, values)).toBeNull();
    values.deeper.where = [{ value: '10001', label: 'Oopsie' }, { value: '', label: 'No parent' }];
    expect(emptyNeeds(view, button, values)).toEqual([]);
    expect(needsAsk(view, button, values)).toBe('OOP/10001');
    // Jira's screen needs a parent for this type: the step that gives it is named
    const parent = [{ value: 'parent', label: 'Parent', group: null }];
    expect(unsent(view, button, values, parent)).toEqual(['Jira needs “Parent”: fill “Project”']);
    values.deeper.where = [{ value: '10001', label: 'Oopsie' }, { value: 'OOP-7', label: 'Export' }];
    expect(unsent(view, button, values, parent)).toEqual([]);
  });
});

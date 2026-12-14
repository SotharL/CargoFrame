import { describe, expect, it } from 'vitest';
import { excludes, hiddenBlocks, holds, withoutHidden } from './shown';
import type { Block, SessionView } from './types';

const rect = (y: number) => ({ x: 0, y, w: 6, h: 1 });
const project: Block = { id: 'p', rect: rect(0), type: 'dropdown', title: 'Project', source: { type: 'web_api', connection_id: 'j', options_id: 'projects' } } as Block;
const box = (id: string, y: number, any_of: string[], on = 'p'): Block =>
  ({ id, rect: rect(y), type: 'tags', title: 'Components', tags: [], shown_when: { block: on, any_of } }) as unknown as Block;
const send: Block = {
  id: 'send', rect: rect(4), type: 'sharing_button', label: 'Send', connection_id: 'j', prompt_block_id: null, on_success: 'close_window',
  mappings: [
    { field: 'components', source: { kind: 'block', value: 'ctg' } },
    { field: 'components', source: { kind: 'block', value: 'oop' } },
  ],
  required: ['ctg', 'oop'],
} as unknown as Block;
const blocks = [project, box('ctg', 1, ['CTG']), box('oop', 2, ['OOP', 'KAN']), box('area', 3, ['Engine'], 'oop'), send];

describe('blocks shown for some choices (0.9.3)', () => {
  it('holds for its choices, letter case and spaces aside, never for nothing', () => {
    const w = { block: 'p', any_of: ['OOP', 'KAN'] };
    expect([' kan ', 'OOP', 'CTG', '', null].map((v) => holds(w, v))).toEqual([true, true, false, false, false]);
    expect(excludes(w, { block: 'p', any_of: ['CTG'] })).toBe(true);
    expect(excludes(w, { block: 'p', any_of: ['ctg', 'kan'] })).toBe(false);
    expect(excludes(w, { block: 'other', any_of: ['CTG'] })).toBe(false);
  });

  it('hides a block for other choices, and one that follows a hidden block', () => {
    const of = (v: string | null) => (id: string) => (id === 'p' ? v : null);
    expect([...hiddenBlocks(blocks, of('CTG'))].sort()).toEqual(['area', 'oop']);
    expect([...hiddenBlocks(blocks, of('kan'))].sort()).toEqual(['area', 'ctg']);
    expect([...hiddenBlocks(blocks, of(null))].sort()).toEqual(['area', 'ctg', 'oop']);
  });

  it('takes the hidden ones out of what the buttons send and need', () => {
    const view = { layout: { id: 'l', name: 'L', blocks } } as unknown as SessionView;
    const shown = withoutHidden(view, new Set(['oop', 'area']));
    expect(shown.layout!.blocks.map((b) => b.id)).toEqual(['p', 'ctg', 'send']);
    const button = shown.layout!.blocks.find((b) => b.id === 'send') as Extract<Block, { type: 'sharing_button' }>;
    expect(button.mappings.map((m) => m.source)).toEqual([{ kind: 'block', value: 'ctg' }]);
    expect(button.required).toEqual(['ctg']);
    expect(withoutHidden(view, new Set())).toBe(view);
  });
});

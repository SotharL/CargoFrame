import { describe, expect, it } from 'vitest';
import type { Block } from '../lib/types';
import { ROW, goneRows, gridTracks, rowGrowth, rowMinimums, rowTracks, tabRows } from './rows';

const text = (y: number, h: number, placement: 'above' | 'inside' = 'above') =>
  ({ id: `t${y}`, type: 'text', rect: { x: 0, y, w: 4, h }, title: 'T', placement, role: 'plain', default_text: '' }) as Block;

describe('row heights', () => {
  it('gives a row the height its one-line blocks need, and no more elsewhere', () => {
    const shot = { id: 'shot', type: 'screenshot', rect: { x: 4, y: 0, w: 8, h: 3 } } as Block;
    const rows = rowMinimums([shot, text(0, 1), text(1, 1, 'inside'), text(2, 1)], 4, (b) => b.id === 't2');
    // a title and a line; a line alone fits a plain row; a title, a toolbar and a line
    expect(rows).toEqual([62, ROW, 94, ROW]);
  });

  it('shares what a taller block needs between its rows, gaps counted', () => {
    expect(rowMinimums([text(0, 2)], 2, () => true)).toEqual([ROW, ROW]);
  });

  it('gives a Tabs block room for its names and the rows of its page', () => {
    const tabs = { id: 'tabs', type: 'tabs', rect: { x: 0, y: 0, w: 6, h: 2 }, tabs: [{ name: 'A', blocks: ['t0'] }, { name: 'B' }] } as Block;
    const inner = text(0, 1);
    expect(tabRows(tabs as Extract<Block, { type: 'tabs' }>, [tabs, inner], () => false, 0)).toEqual([62, ROW]);
    // names 30 + page 18 + 62 + 44 + gap 10 = 164, over two rows and a gap
    expect(rowMinimums([tabs, inner], 2, () => false)).toEqual([77, 77]);
  });

  it('gives each tab its own rows, and the Tabs block room for the tallest (#144)', () => {
    const path = { id: 'p', type: 'dropdown', rect: { x: 0, y: 0, w: 4, h: 1 }, title: 'P', source: { type: 'static', options: [] }, deeper: [{ list: 'a', field: 'a' }, { list: 'b', field: 'b' }], stacked: true } as unknown as Block;
    const tabs = { id: 'tabs', type: 'tabs', rect: { x: 0, y: 0, w: 6, h: 2 }, tabs: [{ name: 'Base', blocks: ['t0'] }, { name: 'Tags', blocks: ['p'] }] } as unknown as Extract<Block, { type: 'tabs' }>;
    const base = text(0, 1);
    // the path's three boxes stay in their tab
    expect(tabRows(tabs, [tabs, base, path], () => false, 0)).toEqual([62, ROW]);
    expect(tabRows(tabs, [tabs, base, path], () => false, 1)).toEqual([186, ROW]);
    // names 30 + page 18 + the tallest tab 186 + 44 + gap 10 = 288
    expect(rowMinimums([tabs, base, path], 2, () => false)).toEqual([139, 139]);
  });
});

describe('rows that share the extra height (#80)', () => {
  const at = (id: string, type: string, x: number, y: number, w: number, h: number, more: object = {}) =>
    ({ id, type, rect: { x, y, w, h }, ...more }) as Block;
  // the CargoFrame bug report: a picture on the left, one-line blocks and boxes on the right
  const report = [
    at('shot', 'screenshot', 0, 0, 7, 9),
    at('issue', 'dropdown', 7, 0, 5, 1),
    at('title', 'text', 7, 1, 5, 1, { one_line: true }),
    at('labels', 'tags', 7, 2, 5, 1),
    at('description', 'text', 7, 3, 5, 3),
    at('comment', 'text', 7, 6, 5, 2),
    at('send', 'sharing_button', 7, 8, 5, 1),
  ];

  it('keeps the rows of one-line blocks at their height, the boxes and the picture growing', () => {
    expect(rowGrowth(report, 9)).toEqual([false, false, false, true, true, true, true, true, false]);
  });

  it('lets a box grow in a row it shares with a list when it has no other row', () => {
    const side = [at('list', 'dropdown', 0, 0, 6, 1), at('box', 'text', 6, 0, 6, 1)];
    expect(rowGrowth(side, 1)).toEqual([true]);
  });

  it('writes a growing row as a share of what is left, another as its content (#124)', () => {
    expect(rowTracks([false, true])).toBe('auto minmax(auto, 1fr)');
  });

  it('gives no room to a row only hidden blocks hold, unless a block beside it has no other (0.9.3)', () => {
    const tags = (id: string, y: number, x = 6): Block => ({ id, rect: { x, y, w: 6, h: 1 }, type: 'tags', title: 'T', tags: [] }) as unknown as Block;
    const shot: Block = { id: 'shot', rect: { x: 0, y: 0, w: 6, h: 4 }, type: 'screenshot' } as Block;
    const both = [shot, tags('ctg', 1), tags('oop', 2), tags('desc', 3)];
    // the screenshot spans other rows: it gives row 2 up
    expect(goneRows(both, 4, new Set(['oop']))).toEqual([false, false, true, false]);
    expect(gridTracks(both, 4, new Set(['oop'])).split(' ')).toContain('0px');
    expect(rowMinimums(both, 4, () => false, new Set(['oop']))[2]).toBe(0);
    // a block beside it in that row alone keeps it
    const beside = [tags('ctg', 1), tags('oop', 2), tags('other', 2, 0)];
    expect(goneRows(beside, 3, new Set(['oop']))).toEqual([false, false, false]);
    // nothing hidden: nothing goes
    expect(goneRows(both, 4, new Set())).toEqual([false, false, false, false]);
  });
});

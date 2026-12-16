import { cleanup, fireEvent, render, screen } from '@testing-library/svelte';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { ItemEntry, Layout, Rule, RuleValue } from '../../lib/types';
import { blankRule } from '../ruleValues';
import ValuesTab from './ValuesTab.svelte';
import { valueList } from './values';

const pick = (key: string, name: string, lines_with: string): RuleValue => ({
  key, name, find: { type: 'pick', lines_with, stop: '?' }, which: 'last', fallback: null,
});
const rule = (file: string, values: RuleValue[]): Rule => ({ ...blankRule(), name: file, file, values });
const RULES: ItemEntry<Rule>[] = [
  { id: 'game', item: rule('Game.log', [pick('video', 'video', 'video:'), pick('build_number', 'Version of the build', 'Build:')]) },
  { id: 'audio', item: rule('Choca.mp4.log', [pick('audio', 'audio', 'audio:')]) },
];
const layouts = [{ id: 'bug', item: { name: 'Bug report', blocks: [{ id: 't', type: 'text', default_text: '{audio}' }] } }] as unknown as ItemEntry<Layout>[];
const preview = { folder: '', values: { 'rule.video': 'h264' }, sources: {}, problems: {} };
const keys = () => [...document.querySelectorAll('tbody code')].map((c) => c.textContent);

afterEach(cleanup);

describe('the values table', () => {
  it('shows a value by its code, its name only when it says more, and opens it from anywhere on its row (#177)', async () => {
    const onopen = vi.fn();
    render(ValuesTab, { entries: valueList(RULES), preview, layouts, onopen });
    expect(screen.queryByText('video', { selector: '.name' })).toBeNull();
    expect(screen.getByText('Version of the build', { selector: '.name' })).toBeTruthy();
    await fireEvent.click(screen.getByText('Choca.mp4.log'));
    expect(onopen).toHaveBeenCalledWith(expect.objectContaining({ key: 'audio' }));
  });

  it('sorts by any column, both ways, and finds by any word a row shows (#176)', async () => {
    const { rerender } = render(ValuesTab, { entries: valueList(RULES), preview, layouts, onopen: () => {} });
    expect(keys()).toEqual(['{audio}', '{build_number}', '{video}']);
    await fireEvent.click(screen.getByRole('button', { name: 'Value' }));
    expect(keys()).toEqual(['{video}', '{build_number}', '{audio}']);
    expect(screen.getByRole('columnheader', { name: /Value/ }).getAttribute('aria-sort')).toBe('descending');
    // by what the last capture gave: a value found first, the empty ones after
    await fireEvent.click(screen.getByRole('button', { name: 'Last capture' }));
    expect(keys()[0]).toBe('{video}');
    // by where it is used, a file it is read in, what it gave
    await rerender({ q: 'bug report' });
    expect(keys()).toEqual(['{audio}']);
    await rerender({ q: 'mp4' });
    expect(keys()).toEqual(['{audio}']);
    await rerender({ q: 'h264' });
    expect(keys()).toEqual(['{video}']);
    await rerender({ q: 'not used' });
    expect(keys().sort()).toEqual(['{build_number}', '{video}']);
  });
});

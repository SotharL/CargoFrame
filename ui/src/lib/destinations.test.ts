import { describe, expect, it } from 'vitest';
import { isDestination, mainButton, place, places } from './destinations';
import type { Block } from './types';

type Button = Extract<Block, { type: 'sharing_button' }>;
const button = (): Button => ({
  id: 'send', type: 'sharing_button', rect: { x: 0, y: 0, w: 4, h: 1 }, label: 'Report', connection_id: 'jira',
  prompt_block_id: null, on_success: 'keep_open', mappings: [{ field: 'summary', source: { kind: 'block', value: 'note' } }],
  also: [{ connection_id: 'discord', mappings: [], react: true }],
}) as Button;

describe('the places of a sharing button (#134)', () => {
  it('tells a place from a button, and finds its button', () => {
    expect(isDestination('send#2')).toBe(true);
    expect(isDestination('send')).toBe(false);
    expect(mainButton('send#2')).toBe('send');
    expect(mainButton('send')).toBe('send');
  });

  it('reads a place as the button, with where it goes, its fields and its vote its own', () => {
    const b = button();
    const p = place(b, 1);
    expect(p.id).toBe('send#1');
    expect(p.connection_id).toBe('discord');
    expect(p.mappings).toEqual([]);
    expect(p.react).toBe(true);
    expect(p.label).toBe('Report');
    expect(p.also).toEqual([]);
    expect(place(b, 0)).toBe(b);
  });

  it('writes what is the place’s to the place and the rest to the button', () => {
    const b = button();
    const p = place(b, 1);
    p.connection_id = 'reddit';
    p.mappings = [{ field: 'title', source: { kind: 'block', value: 'note' } }];
    p.label = 'Tell everyone';
    expect(b.also![0]).toEqual({ connection_id: 'reddit', mappings: [{ field: 'title', source: { kind: 'block', value: 'note' } }], react: true });
    expect(b.connection_id).toBe('jira');
    expect(b.label).toBe('Tell everyone');
  });

  it('lists the button, then its other places', () => {
    expect(places(button()).map((p) => [p.id, p.connection_id])).toEqual([['send', 'jira'], ['send#1', 'discord']]);
    expect(places({ ...button(), also: undefined }).map((p) => p.id)).toEqual(['send']);
  });
});

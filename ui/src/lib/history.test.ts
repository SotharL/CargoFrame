import { describe, expect, it } from 'vitest';
import { createHistory } from './history.svelte';

describe('history', () => {
  it('goes back and forth, and a new change drops what was undone', () => {
    const h = createHistory('a');
    expect(h.canUndo).toBe(false);
    expect(h.record('a')).toBe(false);
    h.record('b');
    h.record('c');
    expect(h.undo()).toBe('b');
    expect(h.undo()).toBe('a');
    expect(h.undo()).toBeNull();
    expect(h.redo()).toBe('b');
    h.record('d');
    expect(h.canRedo).toBe(false);
    expect(h.undo()).toBe('b');
    expect(h.present).toBe('b');
  });

  it('keeps the last 50 changes', () => {
    const h = createHistory('0');
    for (let i = 1; i <= 60; i++) h.record(String(i));
    let back = 0;
    while (h.undo() !== null) back++;
    expect(back).toBe(50);
    expect(h.present).toBe('10');
  });
});

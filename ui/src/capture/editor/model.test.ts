import { describe, expect, it } from 'vitest';
import {
  add, clampRect, clearAll, emptyState, exportSize, isEdited, isMeaningful, rectOf, redo,
  resetCrop, setCrop, strokeWidth, takeOut, textAt, textBounds, textSize, toPicturePoint, undo, unit, visibleRect,
  replaceMark, removeMark, type Annotation,
} from './model';

const SIZE = { width: 1920, height: 1080 };
const rect: Annotation = { kind: 'rect', color: '#f00', width: 4, a: { x: 10, y: 10 }, b: { x: 100, y: 80 } };
const pen: Annotation = { kind: 'pen', color: '#f00', width: 4, points: [{ x: 1, y: 1 }, { x: 9, y: 9 }] };

describe('geometry', () => {
  it('rectOf works whichever way the corners are dragged', () => {
    expect(rectOf({ x: 50, y: 60 }, { x: 10, y: 20 })).toEqual({ x: 10, y: 20, w: 40, h: 40 });
  });

  it('clampRect keeps the part on the picture, in whole pixels', () => {
    expect(clampRect({ x: -10, y: 5.4, w: 100, h: 5000 }, SIZE)).toEqual({ x: 0, y: 5, w: 90, h: 1075 });
    expect(clampRect({ x: 5000, y: 0, w: 10, h: 10 }, SIZE).w).toBe(0);
  });

  it('maps a screen position to the picture, through the crop', () => {
    const shown = { left: 100, top: 50, width: 400, height: 200 };
    expect(toPicturePoint({ x: 300, y: 150 }, shown, { x: 0, y: 0, w: 1920, h: 1080 })).toEqual({ x: 960, y: 540 });
    // 400x200 shown for a crop starting at (500, 300) of size 800x400
    expect(toPicturePoint({ x: 300, y: 150 }, shown, { x: 500, y: 300, w: 800, h: 400 })).toEqual({ x: 900, y: 500 });
    expect(toPicturePoint({ x: 1, y: 1 }, { left: 0, top: 0, width: 0, height: 0 }, { x: 0, y: 0, w: 10, h: 10 })).toEqual({ x: 0, y: 0 });
  });

  it('sizes scale with the picture', () => {
    expect(unit({ width: 1920, height: 1080 })).toBe(4);
    expect(unit({ width: 3840, height: 2160 })).toBe(7);
    expect(unit({ width: 100, height: 80 })).toBe(2);
    expect(strokeWidth(SIZE, 'thick')).toBe(16);
    expect(textSize(SIZE, 'medium')).toBe(36);
  });
});

describe('crop', () => {
  it('shows the whole picture until a crop is set', () => {
    expect(visibleRect(emptyState(), SIZE)).toEqual({ x: 0, y: 0, w: 1920, h: 1080 });
  });

  it('ignores accidental tiny crops and a crop of everything', () => {
    const s = emptyState();
    expect(setCrop(s, { x: 5, y: 5, w: 3, h: 300 }, SIZE)).toBe(s);
    expect(setCrop(s, { x: 0, y: 0, w: 1920, h: 1080 }, SIZE).crop).toBeNull();
  });

  it('keeps a real crop, reports the export size, and resets', () => {
    const s = setCrop(emptyState(), { x: 100, y: 50, w: 640, h: 360 }, SIZE);
    expect(s.crop).toEqual({ x: 100, y: 50, w: 640, h: 360 });
    expect(exportSize(s, SIZE)).toEqual({ width: 640, height: 360 });
    expect(isEdited(s)).toBe(true);
    expect(resetCrop(s).crop).toBeNull();
  });
});

describe('annotations', () => {
  it('drops clicks that draw nothing', () => {
    expect(isMeaningful({ ...rect, b: { x: 11, y: 11 } })).toBe(false);
    expect(isMeaningful({ ...pen, points: [{ x: 1, y: 1 }] })).toBe(false);
    expect(isMeaningful({ kind: 'text', color: '#fff', size: 20, at: { x: 0, y: 0 }, text: '   ' })).toBe(false);
    const s = emptyState();
    expect(add(s, { ...rect, b: { x: 11, y: 11 } })).toBe(s);
  });

  it('undo and redo walk the history; drawing something new clears redo', () => {
    let s = add(add(emptyState(), rect), pen);
    expect(s.annotations).toHaveLength(2);
    s = undo(s);
    expect(s.annotations).toEqual([rect]);
    expect(s.redo).toEqual([[rect, pen]]);
    s = redo(s);
    expect(s.annotations).toEqual([rect, pen]);
    s = undo(undo(s));
    expect(s.annotations).toHaveLength(0);
    expect(undo(s)).toBe(s);
    s = add(s, rect);
    expect(s.redo).toEqual([]);
    expect(redo(s)).toBe(s);
  });

  it('clearAll removes annotations and crop, and undo brings the marks back', () => {
    const s = clearAll({ ...add(emptyState(), rect), crop: { x: 0, y: 0, w: 50, h: 50 } });
    expect(isEdited(s)).toBe(false);
    expect(undo(s).annotations).toEqual([rect]);
  });

  it('a move, a resize or a removal is one step; a text taken out and put back is one too', () => {
    let s = add(emptyState(), rect);
    const moved = { ...rect, a: { x: 20, y: 20 }, b: { x: 60, y: 60 } } as Annotation;
    s = replaceMark(s, 0, moved);
    expect(s.annotations).toEqual([moved]);
    expect(undo(s).annotations).toEqual([rect]);
    s = removeMark(s, 0);
    expect(undo(s).annotations).toEqual([moved]);
    const text: Annotation = { kind: 'text', color: '#fff', size: 20, at: { x: 5, y: 5 }, text: 'Hi' };
    let t = add(emptyState(), text);
    const out = takeOut(t, 0);
    t = add(out.state, { ...text, text: 'Hello' }, false);
    expect(t.annotations).toHaveLength(1);
    expect(undo(t).annotations).toEqual([text]);
  });
});

describe('text marks', () => {
  const t: Annotation = { kind: 'text', color: '#fff', size: 20, at: { x: 100, y: 100 }, text: 'Hello\nworld!', box: true };
  it('know their size, and a click on one finds it to change it', () => {
    const r = textBounds(t as Extract<Annotation, { kind: 'text' }>, (l) => l.length * 10);
    expect(r).toEqual({ x: 94, y: 94, w: 72, h: 62 });
    const s = add(emptyState(), t);
    expect(textAt(s, { x: 120, y: 110 })).toBe(0);
    expect(textAt(s, { x: 10, y: 10 })).toBe(-1);
    const out = takeOut(s, 0);
    expect(out.mark).toEqual(t);
    expect(out.state.annotations).toEqual([]);
  });
  it('an arrow needs some length', () => {
    expect(isMeaningful({ kind: 'arrow', color: '#f00', width: 2, a: { x: 0, y: 0 }, b: { x: 3, y: 3 } })).toBe(false);
    expect(isMeaningful({ kind: 'arrow', color: '#f00', width: 2, a: { x: 0, y: 0 }, b: { x: 30, y: 3 } })).toBe(true);
  });
});


describe('hiding a part (0.9.4)', () => {
  const size = { width: 1920, height: 1080 };
  it('uses blocks larger than a letter, and larger for a larger part', async () => {
    const { hideBlock, unit } = await import('./model');
    expect(hideBlock({ x: 0, y: 0, w: 200, h: 16 }, size)).toBe(unit(size) * 5);
    expect(hideBlock({ x: 0, y: 0, w: 600, h: 300 }, size)).toBe(100);
    expect(hideBlock({ x: 0, y: 0, w: 4, h: 4 }, { width: 100, height: 100 })).toBe(10);
  });

  it('hides each line found a little beyond it, never off the picture', async () => {
    const { hidingLines, isMeaningful, unit } = await import('./model');
    const pad = unit(size);
    const [a, b] = hidingLines([{ x: 0, y: 10, w: 60, h: 12 }, { x: 1900, y: 1070, w: 50, h: 20 }], size);
    expect(a).toEqual({ kind: 'hide', a: { x: 0, y: 10 - pad }, b: { x: 60 + pad, y: 22 + pad } });
    expect(b!.kind === 'hide' && b!.b).toEqual({ x: 1920, y: 1080 });
    expect(isMeaningful(a!)).toBe(true);
    expect(isMeaningful({ kind: 'hide', a: { x: 5, y: 5 }, b: { x: 6, y: 40 } })).toBe(false);
  });
});

describe('drawing a mark, the same on a screenshot and a recording', () => {
  it('starts where the pointer went down and follows it; Shift squares a shape', async () => {
    const { startMark, extendMark } = await import('./model');
    const rect = startMark('rect', { x: 10, y: 10 }, '#f00', 4);
    expect(extendMark(rect, { x: 40, y: 20 })).toMatchObject({ a: { x: 10, y: 10 }, b: { x: 40, y: 20 } });
    expect(extendMark(rect, { x: 40, y: 20 }, true)).toMatchObject({ b: { x: 40, y: 40 } });
    expect(extendMark(startMark('arrow', { x: 0, y: 0 }, '#f00', 4), { x: 40, y: 20 }, true)).toMatchObject({ b: { x: 40, y: 20 } });
    const pen = startMark('pen', { x: 0, y: 0 }, '#f00', 4);
    expect(extendMark(pen, { x: 0.5, y: 0 })).toBe(pen);
    expect(extendMark(pen, { x: 3, y: 0 })).toMatchObject({ points: [{ x: 0, y: 0 }, { x: 3, y: 0 }] });
    expect(startMark('hide', { x: 1, y: 2 }, '#f00', 4)).toEqual({ kind: 'hide', a: { x: 1, y: 2 }, b: { x: 1, y: 2 } });
  });
});

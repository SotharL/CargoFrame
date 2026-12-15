import { describe, expect, it } from 'vitest';
import { add, emptyState, type Annotation } from './model';
import { dragFrame, fitMark, frameOf, gripAt, markAt } from './select';

const rect: Annotation = { kind: 'rect', color: '#f00', width: 4, a: { x: 100, y: 100 }, b: { x: 200, y: 150 } };
const arrow: Annotation = { kind: 'arrow', color: '#f00', width: 4, a: { x: 0, y: 0 }, b: { x: 300, y: 300 } };

describe('picking a mark (0.9.4)', () => {
  it('finds the topmost mark: a shape anywhere inside, an arrow near its line only', () => {
    const s = add(add(emptyState(), rect), arrow);
    expect(markAt(s, { x: 140, y: 141 }, 5)).toBe(1); // in the square, on the arrow's line, drawn last
    expect(markAt(s, { x: 180, y: 110 }, 5)).toBe(0); // inside the square, far from the line
    expect(markAt(s, { x: 250, y: 50 }, 5)).toBe(-1); // in the arrow's box, not near it
  });

  it("a corner's dot is held first, then the frame", () => {
    const f = frameOf(rect, 4);
    expect(f).toEqual({ x: 94, y: 94, w: 112, h: 62 });
    expect(gripAt(f, { x: 95, y: 95 }, 6)).toBe('nw');
    expect(gripAt(f, { x: 205, y: 155 }, 6)).toBe('se');
    expect(gripAt(f, { x: 150, y: 120 }, 6)).toBe('move');
    expect(gripAt(f, { x: 300, y: 300 }, 6)).toBeNull();
  });

  it('stretches from a corner, the opposite one staying; with Ctrl it keeps its shape; never inside out', () => {
    const f = { x: 0, y: 0, w: 100, h: 50 };
    expect(dragFrame(f, 'se', { x: 50, y: 0 }, false)).toEqual({ x: 0, y: 0, w: 150, h: 50 });
    expect(dragFrame(f, 'se', { x: 50, y: 0 }, true)).toEqual({ x: 0, y: 0, w: 150, h: 75 });
    expect(dragFrame(f, 'nw', { x: 20, y: 10 }, false)).toEqual({ x: 20, y: 10, w: 80, h: 40 });
    const tiny = dragFrame(f, 'se', { x: -500, y: -500 }, false);
    expect(tiny.w).toBeGreaterThan(0);
    expect(tiny.x).toBe(0);
    expect(dragFrame(f, 'move', { x: 5, y: -5 }, false)).toEqual({ x: 5, y: -5, w: 100, h: 50 });
  });

  it('lays a mark out in its new frame: points follow, a text grows with the height, strokes keep their size', () => {
    const from = { x: 100, y: 100, w: 100, h: 50 };
    const to = { x: 100, y: 100, w: 200, h: 100 };
    expect(fitMark(rect, from, to)).toEqual({ ...rect, a: { x: 100, y: 100 }, b: { x: 300, y: 200 } });
    const text: Annotation = { kind: 'text', color: '#fff', size: 20, at: { x: 150, y: 125 }, text: 'Hi' };
    expect(fitMark(text, from, to)).toEqual({ ...text, at: { x: 200, y: 150 }, size: 40 });
    const pen: Annotation = { kind: 'pen', color: '#fff', width: 3, points: [{ x: 100, y: 100 }, { x: 200, y: 150 }] };
    const moved = fitMark(pen, from, { ...from, x: 110 });
    expect(moved.kind === 'pen' && moved.points).toEqual([{ x: 110, y: 100 }, { x: 210, y: 150 }]);
    expect(moved.kind === 'pen' && moved.width).toBe(3);
  });
});

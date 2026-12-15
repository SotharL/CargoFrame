// Picking a mark already drawn, to move it or to change its size, the same on a screenshot and
// on a recording: its frame has a dot at each corner; dragging a corner stretches it, with Ctrl
// held it keeps its shape; dragging inside the frame moves it. All in the picture's pixels.
import { rectOf, textBounds, type Annotation, type EditorState, type Pt, type PxRect } from './model';

export type Grip = 'nw' | 'ne' | 'sw' | 'se' | 'move';
export const CORNERS: Exclude<Grip, 'move'>[] = ['nw', 'ne', 'sw', 'se'];

/** How a line of a text mark is measured; without it, guessed. */
export type Measure = (a: Extract<Annotation, { kind: 'text' }>, line: string) => number;

/** The smallest a frame can be made, in the picture's pixels. */
const MIN = 6;

/** The part of the picture a mark covers. */
export function boundsOf(a: Annotation, measure?: Measure): PxRect {
  switch (a.kind) {
    case 'pen': {
      const xs = a.points.map((p) => p.x);
      const ys = a.points.map((p) => p.y);
      return rectOf({ x: Math.min(...xs), y: Math.min(...ys) }, { x: Math.max(...xs), y: Math.max(...ys) });
    }
    case 'text':
      return textBounds(a, measure ? (l) => measure(a, l) : undefined);
    default:
      return rectOf(a.a, a.b);
  }
}

/** The frame drawn around a mark: its bounds and a margin, so a flat line still has a frame. */
export function frameOf(a: Annotation, pad: number, measure?: Measure): PxRect {
  const r = boundsOf(a, measure);
  const m = pad + ('width' in a ? a.width / 2 : 0);
  return { x: r.x - m, y: r.y - m, w: r.w + 2 * m, h: r.h + 2 * m };
}

const inside = (r: PxRect, p: Pt, tol = 0) =>
  p.x >= r.x - tol && p.x <= r.x + r.w + tol && p.y >= r.y - tol && p.y <= r.y + r.h + tol;

function nearSegment(p: Pt, a: Pt, b: Pt, tol: number): boolean {
  const dx = b.x - a.x;
  const dy = b.y - a.y;
  const len = dx * dx + dy * dy;
  const t = len === 0 ? 0 : Math.max(0, Math.min(1, ((p.x - a.x) * dx + (p.y - a.y) * dy) / len));
  return Math.hypot(p.x - (a.x + t * dx), p.y - (a.y + t * dy)) <= tol;
}

/** The topmost mark under `p` (a line or an arrow near its stroke, a shape anywhere inside), or -1. */
export function markAt(state: EditorState, p: Pt, tol: number, measure?: Measure): number {
  for (let i = state.annotations.length - 1; i >= 0; i--) {
    const a = state.annotations[i]!;
    const reach = tol + ('width' in a ? a.width / 2 : 0);
    if (a.kind === 'pen') {
      if (a.points.some((q, n) => nearSegment(p, a.points[Math.max(0, n - 1)]!, q, reach))) return i;
    } else if (a.kind === 'arrow') {
      if (nearSegment(p, a.a, a.b, reach)) return i;
    } else if (inside(boundsOf(a, measure), p, reach)) return i;
  }
  return -1;
}

/** What a press at `p` takes hold of on a frame: a corner's dot first, then the frame itself. */
export function gripAt(frame: PxRect, p: Pt, tol: number): Grip | null {
  for (const c of CORNERS) {
    const q = cornerOf(frame, c);
    if (Math.abs(p.x - q.x) <= tol && Math.abs(p.y - q.y) <= tol) return c;
  }
  return inside(frame, p) ? 'move' : null;
}

export function cornerOf(r: PxRect, c: Exclude<Grip, 'move'>): Pt {
  return { x: c.endsWith('w') ? r.x : r.x + r.w, y: c.startsWith('n') ? r.y : r.y + r.h };
}

/**
 * The frame after the pointer moved by `d` holding `grip`. A corner moves and the opposite one
 * stays; with `keepShape` the frame grows or shrinks as a whole. Never turned inside out, never
 * smaller than a few pixels.
 */
export function dragFrame(r: PxRect, grip: Grip, d: Pt, keepShape: boolean): PxRect {
  if (grip === 'move') return { ...r, x: r.x + d.x, y: r.y + d.y };
  const west = grip.endsWith('w');
  const north = grip.startsWith('n');
  let w = Math.max(MIN, r.w + (west ? -d.x : d.x));
  let h = Math.max(MIN, r.h + (north ? -d.y : d.y));
  if (keepShape && r.w > 0 && r.h > 0) {
    const k = Math.max(w / r.w, h / r.h, MIN / Math.min(r.w, r.h));
    w = r.w * k;
    h = r.h * k;
  }
  return { x: west ? r.x + r.w - w : r.x, y: north ? r.y + r.h - h : r.y, w, h };
}

/** The mark laid out from the frame `from` into the frame `to`: its points follow, a text's size
 *  follows the height; a stroke keeps its thickness. */
export function fitMark(a: Annotation, from: PxRect, to: PxRect): Annotation {
  const sx = from.w > 0 ? to.w / from.w : 1;
  const sy = from.h > 0 ? to.h / from.h : 1;
  const map = (p: Pt): Pt => ({ x: to.x + (p.x - from.x) * sx, y: to.y + (p.y - from.y) * sy });
  switch (a.kind) {
    case 'pen':
      return { ...a, points: a.points.map(map) };
    case 'text':
      return { ...a, at: map(a.at), size: Math.max(4, a.size * sy) };
    default:
      return { ...a, a: map(a.a), b: map(a.b) };
  }
}

/** Moved by the arrow keys: one pixel, or ten with Shift. */
export const nudged = (a: Annotation, d: Pt, pad: number, measure?: Measure): Annotation => {
  const f = frameOf(a, pad, measure);
  return fitMark(a, f, { ...f, x: f.x + d.x, y: f.y + d.y });
};

/** The cursor that says what a press there would do. */
export function cursorOf(g: Grip | null): string {
  if (g === 'move') return 'move';
  if (g === 'nw' || g === 'se') return 'nwse-resize';
  if (g === 'ne' || g === 'sw') return 'nesw-resize';
  return 'default';
}

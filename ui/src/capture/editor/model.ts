/**
 * The screenshot editor's data and rules, with no drawing code so they can be tested without
 * a canvas. All coordinates are in pixels of the original screenshot, so the picture can be
 * zoomed or cropped for display without changing what was drawn.
 */

export interface Pt {
  x: number;
  y: number;
}

export interface PxRect {
  x: number;
  y: number;
  w: number;
  h: number;
}

/** How a text mark looks: bold or italic, and on a box of its own so it reads on any picture. */
export interface TextStyle {
  bold?: boolean;
  italic?: boolean;
  /** A filled box behind the text, in the text's contrast colour. */
  box?: boolean;
}

export type Annotation =
  | { kind: 'pen'; color: string; width: number; points: Pt[] }
  | { kind: 'rect'; color: string; width: number; a: Pt; b: Pt }
  | { kind: 'ellipse'; color: string; width: number; a: Pt; b: Pt }
  | { kind: 'arrow'; color: string; width: number; a: Pt; b: Pt }
  | ({ kind: 'text'; color: string; size: number; at: Pt; text: string } & TextStyle)
  /** A part made unreadable: pixelated with blocks larger than a letter, in the file sent too. */
  | { kind: 'hide'; a: Pt; b: Pt };

export interface EditorState {
  /** Visible part of the picture; `null` shows all of it. */
  crop: PxRect | null;
  annotations: Annotation[];
  /** The marks before each change (drawn, moved, resized, removed), for undo. */
  past: Annotation[][];
  /** The marks undone, available to redo until something else changes. */
  redo: Annotation[][];
}

export const emptyState = (): EditorState => ({ crop: null, annotations: [], past: [], redo: [] });

/** How many changes undo can go back. */
const MAX_STEPS = 100;

/** A mark that starts where the pointer went down, for a tool that draws by dragging. */
export function startMark(tool: 'pen' | 'rect' | 'ellipse' | 'arrow' | 'hide', p: Pt, color: string, width: number): Annotation {
  if (tool === 'pen') return { kind: 'pen', color, width, points: [p] };
  if (tool === 'hide') return { kind: 'hide', a: p, b: p };
  return { kind: tool, color, width, a: p, b: p };
}

/** The mark being drawn, the pointer now at `p`: a line gets the point (a pixel away at least),
 *  a shape its far corner (with `even`, Shift held: a square or a true circle). */
export function extendMark(live: Annotation, p: Pt, even = false): Annotation {
  if (live.kind === 'pen') {
    const last = live.points[live.points.length - 1]!;
    return Math.hypot(p.x - last.x, p.y - last.y) >= 1 ? { ...live, points: [...live.points, p] } : live;
  }
  if (live.kind === 'text') return live;
  if (even && (live.kind === 'rect' || live.kind === 'ellipse')) {
    const d = Math.max(Math.abs(p.x - live.a.x), Math.abs(p.y - live.a.y));
    return { ...live, b: { x: live.a.x + Math.sign(p.x - live.a.x || 1) * d, y: live.a.y + Math.sign(p.y - live.a.y || 1) * d } };
  }
  return { ...live, b: p };
}

/** The marks changed: one step for undo, and what was undone can no longer be redone. */
function changed(state: EditorState, annotations: Annotation[]): EditorState {
  return { ...state, annotations, past: [...state.past, state.annotations].slice(-MAX_STEPS), redo: [] };
}

export const canUndo = (s: EditorState): boolean => s.past.length > 0;
export const canRedo = (s: EditorState): boolean => s.redo.length > 0;

/** The smallest crop worth keeping; anything smaller is treated as an accidental click. */
const MIN_CROP = 8;

/** Colours offered in the toolbar. The first is the default. */
export const COLORS = ['#e04f4f', '#e0934f', '#f2d33b', '#62e04f', '#4f8ee0', '#b04fe0', '#ffffff', '#1f1e1d'];

/** Stroke and text sizes scale with the picture so they look the same on a 1080p and a 4K shot. */
export function unit(size: { width: number; height: number }): number {
  return Math.max(2, Math.round(Math.min(size.width, size.height) / 300));
}

export type Thickness = 'thin' | 'medium' | 'thick';
export const THICKNESS: Thickness[] = ['thin', 'medium', 'thick'];

export function strokeWidth(size: { width: number; height: number }, t: Thickness): number {
  const mult = { thin: 1, medium: 2, thick: 4 }[t];
  return unit(size) * mult;
}

export function textSize(size: { width: number; height: number }, t: Thickness): number {
  const mult = { thin: 6, medium: 9, thick: 14 }[t];
  return unit(size) * mult;
}

/** The rectangle spanned by two corners, whichever way they were dragged. */
export function rectOf(a: Pt, b: Pt): PxRect {
  const x = Math.min(a.x, b.x);
  const y = Math.min(a.y, b.y);
  return { x, y, w: Math.abs(a.x - b.x), h: Math.abs(a.y - b.y) };
}

export function clampPoint(p: Pt, size: { width: number; height: number }): Pt {
  return {
    x: Math.min(Math.max(p.x, 0), size.width),
    y: Math.min(Math.max(p.y, 0), size.height),
  };
}

/** Keep only the part of `r` that lies on the picture, in whole pixels. */
export function clampRect(r: PxRect, size: { width: number; height: number }): PxRect {
  const x0 = Math.max(0, Math.round(r.x));
  const y0 = Math.max(0, Math.round(r.y));
  const x1 = Math.min(size.width, Math.round(r.x + r.w));
  const y1 = Math.min(size.height, Math.round(r.y + r.h));
  return { x: x0, y: y0, w: Math.max(0, x1 - x0), h: Math.max(0, y1 - y0) };
}

/** What is shown and exported: the crop, or the whole picture. */
export function visibleRect(state: EditorState, size: { width: number; height: number }): PxRect {
  return state.crop ?? { x: 0, y: 0, w: size.width, h: size.height };
}

/** Screen position inside the displayed canvas to a point on the picture. */
export function toPicturePoint(
  client: Pt,
  shown: { left: number; top: number; width: number; height: number },
  visible: PxRect,
): Pt {
  const fx = shown.width === 0 ? 0 : (client.x - shown.left) / shown.width;
  const fy = shown.height === 0 ? 0 : (client.y - shown.top) / shown.height;
  return { x: visible.x + fx * visible.w, y: visible.y + fy * visible.h };
}

export function setCrop(
  state: EditorState,
  r: PxRect,
  size: { width: number; height: number },
): EditorState {
  const c = clampRect(r, size);
  if (c.w < MIN_CROP || c.h < MIN_CROP) return state;
  if (c.x === 0 && c.y === 0 && c.w === size.width && c.h === size.height) {
    return { ...state, crop: null };
  }
  return { ...state, crop: c };
}

export const resetCrop = (state: EditorState): EditorState => ({ ...state, crop: null });

/** A shape is worth keeping once it has some size; a click without a drag is dropped. */
export function isMeaningful(a: Annotation): boolean {
  switch (a.kind) {
    case 'pen':
      return a.points.length >= 2;
    case 'rect':
    case 'ellipse':
    case 'hide':
      return Math.abs(a.a.x - a.b.x) >= 3 && Math.abs(a.a.y - a.b.y) >= 3;
    case 'arrow':
      return Math.hypot(a.a.x - a.b.x, a.a.y - a.b.y) >= 6;
    case 'text':
      return a.text.trim().length > 0;
  }
}

/** Add a mark: a step of its own, or (`step` false) part of the step before, as a text put back
 *  after it was taken out to be changed. */
export function add(state: EditorState, a: Annotation, step = true): EditorState {
  if (!isMeaningful(a)) return state;
  const annotations = [...state.annotations, a];
  return step ? changed(state, annotations) : { ...state, annotations };
}

/** The mark at `index` changed (moved, resized): one step. */
export function replaceMark(state: EditorState, index: number, a: Annotation): EditorState {
  if (!state.annotations[index] || !isMeaningful(a)) return state;
  return changed(state, state.annotations.map((m, i) => (i === index ? a : m)));
}

/** The mark at `index` removed: one step. */
export function removeMark(state: EditorState, index: number): EditorState {
  if (!state.annotations[index]) return state;
  return changed(state, state.annotations.filter((_, i) => i !== index));
}

/** The size a text mark takes, from its longest line (measured, or guessed without a canvas). */
export function textBounds(
  a: Extract<Annotation, { kind: 'text' }>,
  measure: (line: string) => number = (line) => line.length * a.size * 0.58,
): PxRect {
  const lines = a.text.split('\n');
  const pad = a.box ? a.size * 0.3 : 0;
  const w = Math.max(...lines.map(measure), a.size * 0.5);
  return { x: a.at.x - pad, y: a.at.y - pad, w: w + 2 * pad, h: lines.length * a.size * 1.25 + 2 * pad };
}

/** The topmost text mark at `p`, by its index, to edit it again. */
export function textAt(state: EditorState, p: Pt, measure?: (a: Extract<Annotation, { kind: 'text' }>, line: string) => number): number {
  for (let i = state.annotations.length - 1; i >= 0; i--) {
    const a = state.annotations[i]!;
    if (a.kind !== 'text') continue;
    const r = textBounds(a, measure ? (l) => measure(a, l) : undefined);
    if (p.x >= r.x && p.x <= r.x + r.w && p.y >= r.y && p.y <= r.y + r.h) return i;
  }
  return -1;
}

/** Take a mark out to edit it: put back with `add(…, false)`, or gone if left empty. One step:
 *  undo brings it back as it was. */
export function takeOut(state: EditorState, index: number): { state: EditorState; mark: Annotation | null } {
  const mark = state.annotations[index];
  if (!mark) return { state, mark: null };
  return { state: removeMark(state, index), mark };
}

export function undo(state: EditorState): EditorState {
  const before = state.past[state.past.length - 1];
  if (!before) return state;
  return { ...state, annotations: before, past: state.past.slice(0, -1), redo: [...state.redo, state.annotations] };
}

export function redo(state: EditorState): EditorState {
  const next = state.redo[state.redo.length - 1];
  if (!next) return state;
  return { ...state, annotations: next, past: [...state.past, state.annotations], redo: state.redo.slice(0, -1) };
}

/** Remove every mark and the crop; undo brings the marks back. */
export const clearAll = (state: EditorState): EditorState =>
  state.annotations.length ? { ...changed(state, []), crop: null } : { ...state, crop: null };

export const isEdited = (s: EditorState): boolean => s.crop !== null || s.annotations.length > 0;

/** Pixel size of the exported picture. */
export function exportSize(state: EditorState, size: { width: number; height: number }) {
  const v = visibleRect(state, size);
  return { width: v.w, height: v.h };
}

/**
 * The size of the blocks a hidden part is pixelated with: never smaller than a letter of the
 * picture (five strokes of its unit), and a third of the part's smaller side, so a word, a line
 * or a face cannot be read back from what is left.
 */
export function hideBlock(r: PxRect, size: { width: number; height: number }): number {
  return Math.max(8, unit(size) * 5, Math.round(Math.min(r.w, r.h) / 3));
}

/** Marks that hide each line found by *Read text*, a little larger than the line. */
export function hidingLines(lines: readonly PxRect[], size: { width: number; height: number }): Annotation[] {
  const pad = unit(size);
  return lines.map((l) => ({
    kind: 'hide' as const,
    a: clampPoint({ x: l.x - pad, y: l.y - pad }, size),
    b: clampPoint({ x: l.x + l.w + pad, y: l.y + l.h + pad }, size),
  }));
}

// The Select tool's state, shared by the screenshot editor and the recording's marks: which mark
// is picked, how it is being dragged, and what the keys do to it. Each editor gives it points in
// the picture's pixels and `tol`, a few screen pixels in picture pixels.
import { removeMark, replaceMark, type Annotation, type EditorState, type Pt, type PxRect } from './model';
import { cursorOf, dragFrame, fitMark, frameOf, gripAt, markAt, nudged, type Grip, type Measure } from './select';

export function createSelecting(measure?: Measure) {
  let index = $state(-1);
  /** The picked mark while it is dragged, before it is put down. */
  let preview = $state<Annotation | null>(null);
  let cursor = $state('default');
  let drag: { grip: Grip; start: Pt; frame: PxRect; mark: Annotation } | null = null;

  const markOf = (doc: EditorState) => (index >= 0 ? (preview ?? doc.annotations[index] ?? null) : null);

  return {
    get index() { return index; },
    get cursor() { return cursor; },
    get dragging() { return drag !== null; },
    /** The marks to draw: the picked one where it is being dragged. */
    shown(doc: EditorState): Annotation[] {
      return preview && index >= 0 ? doc.annotations.map((a, i) => (i === index ? preview! : a)) : doc.annotations;
    },
    /** The frame of the picked mark, with its corner dots, or null. */
    frame(doc: EditorState, pad: number): PxRect | null {
      const m = markOf(doc);
      return m ? frameOf(m, pad, measure) : null;
    },
    /** A press: take hold of the picked mark's corner or frame, else pick the mark there (or none). */
    down(doc: EditorState, p: Pt, tol: number, pad: number): void {
      const current = markOf(doc);
      let grip = current ? gripAt(frameOf(current, pad, measure), p, tol) : null;
      if (!grip) {
        index = markAt(doc, p, tol, measure);
        grip = index >= 0 ? 'move' : null;
      }
      const mark = index >= 0 ? doc.annotations[index] : undefined;
      drag = grip && mark ? { grip, start: p, frame: frameOf(mark, pad, measure), mark } : null;
      preview = null;
      cursor = cursorOf(grip);
    },
    /** The pointer moved: drag what is held, or say with the cursor what a press would take. */
    move(doc: EditorState, p: Pt, tol: number, pad: number, keepShape: boolean): void {
      if (!drag) {
        const m = markOf(doc);
        const g = m ? gripAt(frameOf(m, pad, measure), p, tol) : null;
        cursor = cursorOf(g ?? (markAt(doc, p, tol, measure) >= 0 ? 'move' : null));
        return;
      }
      const d = { x: p.x - drag.start.x, y: p.y - drag.start.y };
      preview = d.x === 0 && d.y === 0 ? null : fitMark(drag.mark, drag.frame, dragFrame(drag.frame, drag.grip, d, keepShape));
    },
    /** The press ends: the mark is put where it was dragged, one step for undo. */
    up(doc: EditorState): EditorState {
      const out = preview && index >= 0 ? replaceMark(doc, index, preview) : doc;
      preview = null;
      drag = null;
      return out;
    },
    /** Delete or Backspace removes the picked mark, the arrows move it, Escape lets it go. Null when
     *  the key is not one of those, or nothing is picked. */
    key(doc: EditorState, e: KeyboardEvent, pad: number): EditorState | null {
      const m = markOf(doc);
      if (!m || drag) return null;
      if (e.key === 'Delete' || e.key === 'Backspace') {
        const out = removeMark(doc, index);
        index = -1;
        return out;
      }
      if (e.key === 'Escape') {
        index = -1;
        return doc;
      }
      const step = e.shiftKey ? 10 : 1;
      const d = ({ ArrowLeft: { x: -step, y: 0 }, ArrowRight: { x: step, y: 0 }, ArrowUp: { x: 0, y: -step }, ArrowDown: { x: 0, y: step } } as Record<string, Pt>)[e.key];
      return d ? replaceMark(doc, index, nudged(m, d, pad, measure)) : null;
    },
    clear(): void {
      index = -1;
      preview = null;
      drag = null;
      cursor = 'default';
    },
  };
}

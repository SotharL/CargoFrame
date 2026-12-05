// A list that opens under (or over) a box, fixed to the screen rather than to the block that
// holds the box: a block clips what overflows it (the CargoFrame window's cells scroll), and a
// list must reach past a small block without pushing the blocks under it. Used by the dropdown's
// combobox and the Tags block.

export type Place = { left: number; top: number; width: number; maxH: number; up: boolean };

/** Where a list goes for a box at `r`, in a window `w` × `h`. Pure, so it is tested. */
export function placeUnder(r: DOMRect | { left: number; top: number; bottom: number; width: number }, w: number, h: number, minWidth = 260, maxH = 240): Place {
  const below = h - r.bottom - 8;
  const above = r.top - 8;
  const up = below < 160 && above > below;
  // a narrow box (one of three in a row) still gets a list wide enough to read, kept on screen
  const width = Math.min(Math.max(r.width, minWidth), w - 16);
  return {
    left: Math.max(8, Math.min(r.left, w - width - 8)),
    width,
    top: up ? r.top - 2 : r.bottom + 2,
    maxH: Math.max(100, Math.min(maxH, up ? above : below)),
    up,
  };
}

/**
 * Where `position: fixed` starts for `node`: the screen, unless an ancestor makes itself the start
 * (a transform, a filter, layout or paint containment). A size container does not: browsers no
 * longer give it layout containment.
 */
export function fixedOrigin(node: HTMLElement): { left: number; top: number } {
  for (let el = node.parentElement; el && el !== document.documentElement; el = el.parentElement) {
    const s = getComputedStyle(el);
    const starts =
      (s.transform && s.transform !== 'none') ||
      (s.filter && s.filter !== 'none') ||
      (s.perspective && s.perspective !== 'none') ||
      /layout|paint|strict|content/.test(s.contain || '') ||
      /transform|filter|perspective/.test(s.willChange || '');
    if (starts) {
      const r = el.getBoundingClientRect();
      return { left: r.left + el.clientLeft, top: r.top + el.clientTop };
    }
  }
  return { left: 0, top: 0 };
}

/**
 * Svelte action: keeps `node` (a list) fixed under `anchor`, following it while anything scrolls
 * or the window is resized.
 */
export function floatUnder(node: HTMLElement, anchor: HTMLElement | undefined) {
  let at = anchor;
  // Out of the page's flow before the box is measured: a list still in it makes the box that
  // holds it as tall as the list, and the list then opened that far below it (#87).
  node.style.position = 'fixed';
  const put = () => {
    if (!at) return;
    const p = placeUnder(at.getBoundingClientRect(), window.innerWidth, window.innerHeight);
    const o = fixedOrigin(node);
    Object.assign(node.style, {
      position: 'fixed',
      zIndex: '50',
      left: `${p.left - o.left}px`,
      top: `${p.top - o.top}px`,
      width: `${p.width}px`,
      maxHeight: `${p.maxH}px`,
      transform: p.up ? 'translateY(-100%)' : '',
    });
  };
  put();
  window.addEventListener('resize', put);
  window.addEventListener('scroll', put, true);
  return {
    update(next: HTMLElement | undefined) {
      at = next;
      put();
    },
    destroy() {
      window.removeEventListener('resize', put);
      window.removeEventListener('scroll', put, true);
    },
  };
}

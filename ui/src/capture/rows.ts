import type { Block } from '../lib/types';
import { tabOf, type TabsBlock } from '../lib/tabs';

/** The least height of a row of the window's grid. */
export const ROW = 44;
/** A title above a box, and one line of a box (its padding and border too). */
const TITLE = 22;
const LINE = 40;
const TOOLBAR = 32;
/** The space between two rows (App.svelte's grid gap). */
const GAP = 8;
/** A Tabs block's names (on the top or bottom), and the padding and border of its page. */
const TAB_NAMES = 30;
const PAGE = 18;

/** The height a block needs to show at least one line of what it holds; 0 when any will do. */
function needs(b: Block, toolbar: boolean): number {
  switch (b.type) {
    case 'text':
      return (b.placement === 'inside' ? 0 : TITLE) + (toolbar ? TOOLBAR : 0) + LINE;
    case 'dropdown':
      // the steps of its path side by side on one line, or each under the one before (#145)
      return (TITLE + LINE) * (b.stacked ? 1 + (b.deeper?.length ?? 0) : 1);
    case 'tags':
      return TITLE + LINE;
    case 'sharing_button':
      return LINE;
    default:
      return 0;
  }
}

/**
 * The least height of each of `rows` rows: ROW, or more where a block a row high (or its share,
 * when it spans several) needs it. `toolbar` says whether a Text block shows formatting buttons.
 * The blocks in tabs count through their Tabs block, whose page holds their rows.
 */
export function rowMinimums(blocks: readonly Block[], rows: number, toolbar: (b: Block) => boolean): number[] {
  const out = Array.from({ length: rows }, () => ROW);
  for (const b of blocks) {
    if (tabOf(blocks, b.id)) continue;
    const need = b.type === 'tabs' ? tabsNeed(b, blocks, toolbar) : needs(b, toolbar(b));
    // a block over several rows has the gaps between them too
    const share = Math.ceil((need - GAP * (b.rect.h - 1)) / b.rect.h);
    for (let y = b.rect.y; y < b.rect.y + b.rect.h && y < rows; y++) out[y] = Math.max(out[y]!, share);
  }
  return out;
}

/** A block whose height is its content's: one line of text, a list, tags, a button. */
function keepsItsHeight(b: Block): boolean {
  return b.type === 'dropdown' || b.type === 'tags' || b.type === 'sharing_button' || (b.type === 'text' && !!b.one_line);
}

/**
 * Which of `rows` rows share the window's extra height. A row with a block that keeps its height
 * does not (in a tall window it opened a gap under that block, #80), unless a block that can grow
 * has no other row to grow in. With no row growing, the rows sit at the top.
 */
export function rowGrowth(blocks: readonly Block[], rows: number): boolean[] {
  const top = blocks.filter((b) => !tabOf(blocks, b.id));
  const span = (b: Block) => Array.from({ length: Math.max(0, Math.min(b.rect.h, rows - b.rect.y)) }, (_, i) => b.rect.y + i);
  const grows = Array.from({ length: rows }, () => true);
  for (const b of top) if (keepsItsHeight(b)) for (const y of span(b)) grows[y] = false;
  for (const b of top) {
    if (keepsItsHeight(b) || span(b).some((y) => grows[y])) continue;
    for (const y of span(b)) grows[y] = true;
  }
  return grows;
}

/** A block whose row is as tall as what it holds: tags on several lines, the last tags used (#120, #124). */
export const fitsItsContent = (b: Block) => keepsItsHeight(b) && b.type !== 'sharing_button';

/**
 * `grid-template-rows`, the ones that grow sharing what is left. Each row is as tall as the blocks
 * that fit their content need, and at least its least height, which a strut in the row holds
 * (`rowMinimums`): a fixed least height would let a taller block spill over the row below (#124).
 */
export const rowTracks = (grows: readonly boolean[]) => grows.map((g) => (g ? 'minmax(auto, 1fr)' : 'auto')).join(' ');

/** The rows of the window's grid. */
export const gridTracks = (blocks: readonly Block[], rows: number) => rowTracks(rowGrowth(blocks, rows));

/** The rows of a Tabs block's page while tab `tab` is open: each tab's grid is its own (#144). */
export const tabTracks = (t: TabsBlock, blocks: readonly Block[], tab: number) =>
  rowTracks(rowGrowth(insideTabs(t, blocks, tab), t.rect.h));

/** The blocks of tab `tab` of a Tabs block, placed from its own top-left corner. */
function insideTabs(t: TabsBlock, blocks: readonly Block[], tab: number): Block[] {
  const ids = new Set(t.tabs[tab]?.blocks ?? []);
  return blocks
    .filter((b) => ids.has(b.id))
    .map((b) => ({ ...b, rect: { ...b.rect, x: b.rect.x - t.rect.x, y: b.rect.y - t.rect.y } }));
}

/** The least height of each row of a Tabs block's page while tab `tab` is open. */
export const tabRows = (t: TabsBlock, blocks: readonly Block[], toolbar: (b: Block) => boolean, tab: number) =>
  rowMinimums(insideTabs(t, blocks, tab), t.rect.h, toolbar);

/** What a Tabs block needs: its names, and the tallest of its tabs, so opening another one does
 *  not move the window's other rows. */
function tabsNeed(t: TabsBlock, blocks: readonly Block[], toolbar: (b: Block) => boolean): number {
  const across = (t.side ?? 'top') === 'top' || t.side === 'bottom';
  const tallest = Math.max(0, ...t.tabs.map((_, i) => tabRows(t, blocks, toolbar, i).reduce((a, h) => a + h, 0)));
  return (across ? TAB_NAMES : 0) + PAGE + tallest + GAP * (t.rect.h - 1);
}

// Blocks shown only for some choices of a dropdown (0.9.3): a Components box for each Jira
// project. The same rule as `Layout::hidden` and `Layout::without` in core/layout/src/model.rs,
// which the share applies again: a hidden block is not drawn, required, checked or sent.
import type { Block, SessionView, ShownWhen } from './types';

/** What can be shown only for some choices; a screenshot, a recording, tabs and a sharing button
 *  are always shown (`BlockKind::can_be_hidden`). */
export const canBeHidden = (b: Block) => b.type === 'text' || b.type === 'dropdown' || b.type === 'tags' || b.type === 'files' || b.type === 'log_view';

/** Does `value`, the dropdown's choice, show the block? Letter case aside. */
export function holds(w: ShownWhen, value: string | null | undefined): boolean {
  const v = value?.trim().toLowerCase();
  return !!v && w.any_of.some((x) => x.trim().toLowerCase() === v);
}

/** Can the two never both hold: the same dropdown, no choice in common. */
export function excludes(a: ShownWhen, b: ShownWhen): boolean {
  return a.block === b.block && !a.any_of.some((x) => holds(b, x));
}

/** The ids of the blocks hidden while the dropdowns hold what `valueOf` gives. */
export function hiddenBlocks(blocks: readonly Block[], valueOf: (id: string) => string | null | undefined): Set<string> {
  const hidden = new Set<string>();
  // a condition may name a block that has one too
  for (let pass = 0; pass <= blocks.length; pass++) {
    const before = hidden.size;
    for (const b of blocks) {
      const w = canBeHidden(b) ? b.shown_when : null;
      if (w && (hidden.has(w.block) || !holds(w, valueOf(w.block)))) hidden.add(b.id);
    }
    if (hidden.size === before) break;
  }
  return hidden;
}

/** The view without the hidden blocks: out of its tabs and of what its buttons send and need. */
export function withoutHidden(view: SessionView, hidden: ReadonlySet<string>): SessionView {
  const layout = view.layout;
  if (!layout || hidden.size === 0) return view;
  const shown = (m: { source: { kind: string; value?: string } }) => !(m.source.kind === 'block' && hidden.has(m.source.value ?? ''));
  const blocks = layout.blocks
    .filter((b) => !hidden.has(b.id))
    .map((b): Block => {
      if (b.type === 'tabs') return { ...b, tabs: b.tabs.map((t) => ({ ...t, blocks: (t.blocks ?? []).filter((id) => !hidden.has(id)) })) };
      if (b.type === 'sharing_button')
        return {
          ...b,
          mappings: b.mappings.filter(shown),
          required: b.required?.filter((id) => !hidden.has(id)),
          also: b.also?.map((d) => ({ ...d, mappings: d.mappings.filter(shown) })),
        };
      return b;
    });
  return { ...view, layout: { ...layout, blocks } };
}

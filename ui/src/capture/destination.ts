// When a sharing button has nowhere to post. A dropdown that asks the service for its places (the
// servers a Discord bot is in) and gets none back leaves the button with no destination: it then
// keeps a zip on this computer instead, and says so, the same as a button with no connection.
import type { Block, SessionView } from '../lib/types';
import type { FormValues } from './values';
import { DESTINATION } from '../lib/destinations';

type SharingBlock = Extract<Block, { type: 'sharing_button' }>;

export { DESTINATION, isDestination } from '../lib/destinations';

/** A sharing button and its other destinations, in order: one press sends to each (#134). */
export const destinationsOf = (blocks: readonly Block[], id: string) =>
  blocks.filter((b): b is SharingBlock => b.type === 'sharing_button' && (b.id === id || b.id.startsWith(`${id}${DESTINATION}`)));

/**
 * True when a list this button fills a field the service requires from came back empty, so there
 * is nowhere to send. Not a field it can do without (Jira's Parent, #130), nor a list the service
 * searches, which is empty until something is typed.
 */
export function nowhereToPost(view: SessionView, button: SharingBlock, _values?: FormValues): boolean {
  const required = new Set((view.sharing[button.id]?.needs ?? []).map((n) => n.field));
  return button.mappings.some((m) => {
    if (m.source.kind !== 'block' || !m.field || !required.has(m.field)) return false;
    const block = view.layout?.blocks.find((b) => b.id === m.source.value);
    if (!block || block.type !== 'dropdown' || block.source.type !== 'web_api' || block.optional) return false;
    const state = view.dropdowns[block.id];
    // Only a list that loaded and was empty: a failed load is a problem to show, not to hide.
    return state?.status === 'ready' && !state.search && state.options.length === 0;
  });
}

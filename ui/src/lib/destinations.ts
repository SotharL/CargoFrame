// The other places a sharing button sends to (#134). A button keeps them in `also`; the backend
// unfolds each into a button of its own, `<id>#1`, `#2`…, in the button's box, so the window, the
// reach and the checks treat every place as a button. Here, the builder edits one place as if it
// were the button: what differs (where to, the fields, the vote) is the place's, the rest the button's.
import type { Block, Destination } from './types';

type SharingBlock = Extract<Block, { type: 'sharing_button' }>;

/** Joins a button's id to the number of one of its other places: `send#1`. */
export const DESTINATION = '#';

/** Whether a block id is another place of a button, drawn in that button's box. */
export const isDestination = (id: string) => id.includes(DESTINATION);

/** The id of the button a place belongs to (itself for a button). */
export const mainButton = (id: string) => id.split(DESTINATION)[0]!;

/** What each place has of its own; everything else is the button's. */
const OWN = new Set<PropertyKey>(['connection_id', 'mappings', 'react']);

/**
 * Place `n` of a button, as a button: 0 is the button itself, 1 its first other place. Reading or
 * setting where it goes, its fields or its vote reads or sets the place's; the rest is the button's.
 */
export function place(button: SharingBlock, n: number): SharingBlock {
  if (n === 0) return button;
  const id = `${button.id}${DESTINATION}${n}`;
  const own = (): Destination => button.also![n - 1]!;
  return new Proxy(button, {
    get: (b, k) => (k === 'id' ? id : k === 'also' ? [] : OWN.has(k) ? own()[k as keyof Destination] : Reflect.get(b, k)),
    set: (b, k, v) => (OWN.has(k) ? Reflect.set(own(), k, v) : Reflect.set(b, k, v)),
  });
}

/** The button and each of its other places, in order. */
export const places = (button: SharingBlock): SharingBlock[] =>
  [0, ...(button.also ?? []).map((_, i) => i + 1)].map((n) => place(button, n));

// Typing by voice (0.9.5, #182): what was said, put in the field that has the focus.
//
// A text field gets the words where its cursor is. A field with a fixed set of choices (a
// dropdown, the tags of a service) gets the choice closest to what was said, or nothing when none
// is close. A block that knows better (the tags) says so with `use:voiceTarget`.

/** How a block takes what was said, instead of the field's own way. */
export interface VoiceTarget {
  /** Words that may be said: the choices. They help the model spell them. */
  hints?: () => string[];
  /** Put what was said in. */
  apply: (said: string) => void;
}

const targets = new WeakMap<Element, VoiceTarget>();

/** `use:voiceTarget={{ hints, apply }}` on a field: what is said there goes to `apply`. */
export function voiceTarget(node: Element, target: VoiceTarget) {
  targets.set(node, target);
  return {
    update(t: VoiceTarget) {
      targets.set(node, t);
    },
    destroy() {
      targets.delete(node);
    },
  };
}

/** Lower case, without accents, punctuation or extra spaces. */
export function fold(text: string): string {
  return text
    .normalize('NFD')
    .replace(/\p{M}/gu, '')
    .toLowerCase()
    .replace(/[^\p{L}\p{N}]+/gu, ' ')
    .trim();
}

/** 0 (nothing alike) to 1 (the same), by the letters two texts share in order. */
function alike(a: string, b: string): number {
  if (a === b) return 1;
  if (!a || !b) return 0;
  const prev: number[] = Array.from({ length: b.length + 1 }, (_, j) => j);
  for (let i = 1; i <= a.length; i++) {
    let diag = prev[0]!;
    prev[0] = i;
    for (let j = 1; j <= b.length; j++) {
      const up = prev[j]!;
      prev[j] = Math.min(up + 1, prev[j - 1]! + 1, diag + (a[i - 1] === b[j - 1] ? 0 : 1));
      diag = up;
    }
  }
  return 1 - prev[b.length]! / Math.max(a.length, b.length);
}

/** How well `said` names `option`, 0 to 1. */
export function score(said: string, option: string): number {
  const s = fold(said);
  const o = fold(option);
  if (!s || !o) return 0;
  if (s === o) return 1;
  // "set it to high priority" names "High"; "in progress" names "In Progress (3)"
  const words = ` ${s} `;
  if (words.includes(` ${o} `)) return 0.9;
  if (` ${o} `.includes(words)) return 0.8;
  // a word each, spelled a little differently ("colour" and "color")
  const sw = s.split(' ');
  const ow = o.split(' ');
  const best = ow.map((w) => Math.max(...sw.map((x) => alike(x, w))));
  const words_ = best.reduce((a, b) => a + b, 0) / best.length;
  return Math.max(alike(s, o), words_ * 0.85);
}

/** The option closest to what was said, or -1 when none is close enough to be meant. */
export function closest(said: string, options: string[]): number {
  let at = -1;
  let best = 0.55;
  options.forEach((o, i) => {
    const v = score(said, o);
    if (v > best) {
      best = v;
      at = i;
    }
  });
  return at;
}

/** The pieces of a list said aloud: "bug, frontend and urgent". */
export function pieces(said: string): string[] {
  return said
    .split(/\s*(?:[,;]|\band\b|\bet\b|\by\b|\be\b|\bund\b)\s*/i)
    .map((p) => p.replace(/[.!?]+$/, '').trim())
    .filter(Boolean);
}

const typed = (el: Element): el is HTMLInputElement | HTMLTextAreaElement =>
  el instanceof HTMLTextAreaElement ||
  (el instanceof HTMLInputElement && ['text', 'search', 'url', 'email', ''].includes(el.type));

/** Whether what is said can go in this element. */
export function canTake(el: Element | null): el is Element {
  if (!el || (el as HTMLInputElement).disabled || (el as HTMLInputElement).readOnly) return false;
  return targets.has(el) || el instanceof HTMLSelectElement || typed(el) || !!(el as HTMLElement).isContentEditable;
}

/** The words that may be said in this element, for the model. */
export function hintsFor(el: Element | null): string[] {
  if (!el) return [];
  const own = targets.get(el);
  if (own) return (own.hints?.() ?? []).slice(0, 40);
  if (el instanceof HTMLSelectElement) {
    return Array.from(el.options)
      .filter((o) => o.value !== '' && !o.disabled)
      .map((o) => o.text.trim())
      .slice(0, 40);
  }
  return [];
}

/** Put what was said in `el`. Returns false when nothing fitted (no choice was close). */
export function applySaid(el: Element, said: string): boolean {
  const text = said.trim();
  if (!text) return false;
  const own = targets.get(el);
  if (own) {
    own.apply(text);
    return true;
  }
  if (el instanceof HTMLSelectElement) {
    const options = Array.from(el.options).filter((o) => !o.disabled);
    const at = closest(text, options.map((o) => o.text));
    if (at < 0) return false;
    el.value = options[at]!.value;
    el.dispatchEvent(new Event('input', { bubbles: true }));
    el.dispatchEvent(new Event('change', { bubbles: true }));
    return true;
  }
  if (typed(el)) {
    const start = el.selectionStart ?? el.value.length;
    const end = el.selectionEnd ?? start;
    const before = el.value.slice(0, start);
    const spaced = before && !/\s$/.test(before) ? ` ${text}` : text;
    el.setRangeText(spaced, start, end, 'end');
    el.dispatchEvent(new Event('input', { bubbles: true }));
    return true;
  }
  if ((el as HTMLElement).isContentEditable) {
    (el as HTMLElement).focus();
    // the rich box listens to input events: inserting as typing does keeps its undo and its format
    const piece = ((el as HTMLElement).textContent?.trim() ? ' ' : '') + text;
    if (!document.execCommand?.('insertText', false, piece)) {
      (el as HTMLElement).append(document.createTextNode(piece));
      el.dispatchEvent(new Event('input', { bubbles: true }));
    }
    return true;
  }
  return false;
}

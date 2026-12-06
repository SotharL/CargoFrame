/**
 * Turn a key press into the text the backend understands (`Ctrl+Shift+F9`). The backend checks and
 * canonicalises it again, so this only has to be understood, not authoritative.
 */

import KEYS from './generated/keys.json';

/** The one list of keys, from the backend (`cargoframe-keys`): browser code, shortcut name,
 *  keycap, may it be alone, can the system's shortcut service hold it. */
interface KeyInfo {
  code: string;
  name: string;
  label: string;
  alone: boolean;
  system: boolean;
}
const BY_CODE = new Map((KEYS as KeyInfo[]).map((k) => [k.code, k]));
const BY_NAME = new Map((KEYS as KeyInfo[]).map((k) => [k.name, k]));

/** The key itself, by physical position so it does not change with the keyboard layout. */
export function keyName(code: string): string | null {
  return BY_CODE.get(code)?.name ?? null;
}

const MODIFIER_CODES = /^(Control|Alt|Shift|Meta|OS)(Left|Right)?$/;
const MODIFIER_ORDER = ['Ctrl', 'Alt', 'Shift', 'Super'];
/** At most this many keys besides the modifiers (the backend says the same). */
const MAX_KEYS = 3;

export interface Pressed {
  /** Modifiers held, plus the key if one is down: `Ctrl+Shift+F9`, or `Ctrl+` while waiting. */
  text: string;
  /** A real key (not just modifiers) was pressed, so the combination can be used. */
  complete: boolean;
}

type Mods = Pick<KeyboardEvent, 'ctrlKey' | 'altKey' | 'shiftKey' | 'metaKey'>;

function modsOf(e: Mods): string[] {
  const parts: string[] = [];
  if (e.ctrlKey) parts.push('Ctrl');
  if (e.altKey) parts.push('Alt');
  if (e.shiftKey) parts.push('Shift');
  if (e.metaKey) parts.push('Super');
  return parts;
}

export function describePress(e: Pick<KeyboardEvent, 'code'> & Mods): Pressed {
  const parts = modsOf(e);
  if (MODIFIER_CODES.test(e.code)) {
    return { text: parts.length ? `${parts.join('+')}+` : '', complete: false };
  }
  const key = keyName(e.code);
  if (!key) return { text: parts.length ? `${parts.join('+')}+` : '', complete: false };
  return { text: [...parts, key].join('+'), complete: true };
}

/**
 * A combination being pressed: every key down at once, modifiers first, then the keys (sorted,
 * as the backend keeps them). It is done when every key has been let go.
 */
export class Combination {
  private mods = new Set<string>();
  private keys: string[] = [];
  private down = new Set<string>();
  /** A key that cannot be used was pressed: its code, to say so. */
  unknown = '';

  press(e: Pick<KeyboardEvent, 'code'> & Mods) {
    if (!e.code) return;
    this.down.add(e.code);
    for (const m of modsOf(e)) this.mods.add(m);
    if (MODIFIER_CODES.test(e.code)) return;
    const key = keyName(e.code);
    if (!key) {
      this.unknown = e.code;
      return;
    }
    if (!this.keys.includes(key) && this.keys.length < MAX_KEYS) this.keys.push(key);
  }

  /** A key came up; `true` when none is down any more. */
  release(code: string): boolean {
    this.down.delete(code);
    return this.down.size === 0;
  }

  get text(): string {
    const mods = MODIFIER_ORDER.filter((m) => this.mods.has(m));
    const keys = [...this.keys].sort();
    return [...mods, ...keys].join('+') + (keys.length ? '' : mods.length ? '+' : '');
  }

  get complete(): boolean {
    return this.keys.length > 0;
  }
}

/** A shortcut CargoFrame watches itself (several keys, or a key the system cannot hold): its
 *  keys still reach the program in use. */
export function watchedByCargoFrame(shortcut: string): boolean {
  const keys = keycaps(shortcut).filter((k) => !MODIFIER_ORDER.includes(k));
  return keys.length > 1 || (keys.length === 1 && BY_NAME.get(keys[0]!)?.system === false);
}

/** `Ctrl+Shift+F9` as separate keycaps. */
export function keycaps(shortcut: string): string[] {
  return shortcut.split('+').filter(Boolean);
}

/** How a key is shown on its keycap (`Num +` for NumpadAdd). */
export function keyLabel(key: string): string {
  return BY_NAME.get(key)?.label ?? key;
}

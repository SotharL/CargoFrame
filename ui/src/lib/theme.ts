import type { ThemeChoice } from './types';
import { msg } from './i18n/index.svelte';

// One look for both windows (0.9.5): the theme, the accent and how deep the backgrounds are,
// worked out here together, so every text stays readable on whatever the backgrounds became.
const look = { theme: 'system' as ThemeChoice, accent: '', depth: 0 };
let watching = false;

/** Whether the page is dark now: the theme chosen, or the system's for `system`. */
function isDark(): boolean {
  if (look.theme === 'light' || look.theme === 'dark') return look.theme === 'dark';
  return typeof window !== 'undefined' && !!window.matchMedia?.('(prefers-color-scheme: dark)').matches;
}

/** `system` follows the operating system, and follows it when it changes; the other two force a theme. */
export function applyTheme(choice: ThemeChoice, root: HTMLElement = document.documentElement): void {
  look.theme = choice;
  if (!watching && typeof window !== 'undefined' && window.matchMedia) {
    watching = true;
    window.matchMedia('(prefers-color-scheme: dark)').addEventListener?.('change', () => relook(document.documentElement));
  }
  relook(root);
}

/** The backgrounds further from the text and the accent (up to 2) or closer to them (down to -2). */
export function applyDepth(depth: number, root: HTMLElement = document.documentElement): void {
  look.depth = Math.max(-2, Math.min(2, Math.round(depth) || 0));
  relook(root);
}

/** Small animations on or off (#194); the system's *reduce motion* still wins, in the stylesheet. */
export function applyMotion(on: boolean, root: HTMLElement = document.documentElement): void {
  if (on) root.removeAttribute('data-motion');
  else root.setAttribute('data-motion', 'off');
}

/** Theme, accent, backgrounds and animations at once, as `general.json` says them. */
export function applyLook(
  g: { theme: ThemeChoice; accent: string; background_depth?: number; animations?: boolean },
  root: HTMLElement = document.documentElement,
): void {
  applyMotion(g.animations !== false, root);
  look.theme = g.theme;
  look.accent = g.accent;
  look.depth = Math.max(-2, Math.min(2, Math.round(g.background_depth ?? 0) || 0));
  applyTheme(g.theme, root);
}

/** The palette of each theme: the stylesheet's first paint uses the same values (tokens.css).
 *  `sunken` is a well inside a section (the layout builder's grid, #194): below the section. */
export const PALETTE = {
  light: { bg: '#faf9f5', surface: '#ffffff', 'surface-2': '#f3f1ea', sunken: '#eceae2', border: '#e8e6dc', 'border-strong': '#d6d3c6', text: '#1f1e1d', quiet: '#6b6a64' },
  dark: { bg: '#262624', surface: '#30302e', 'surface-2': '#3a3a37', sunken: '#222220', border: '#3d3d3a', 'border-strong': '#55554f', text: '#f5f4ee', quiet: '#a8a7a0' },
};

type Layer = 'bg' | 'surface' | 'surface-2' | 'sunken' | 'border' | 'border-strong';

/**
 * How far each background moves at each depth (-2 … 2), in 0–255 on every channel (#193). Softer
 * brings the layers together until the page is nearly as light as its sections (flat, quiet);
 * deeper pulls the page and the wells away from the sections and the text, so each step looks
 * clearly apart from the next. Sections stay where they are, so text on them reads the same.
 */
const STEPS: Record<'light' | 'dark', Record<Layer, [number, number, number, number, number]>> = {
  light: {
    bg: [3, 1, 0, -10, -20],
    surface: [-2, -1, 0, 0, 0],
    'surface-2': [8, 4, 0, -5, -10],
    sunken: [8, 4, 0, -7, -14],
    border: [10, 5, 0, -7, -14],
    'border-strong': [10, 5, 0, -9, -18],
  },
  dark: {
    bg: [16, 8, 0, -10, -19],
    surface: [6, 3, 0, -2, -4],
    'surface-2': [6, 3, 0, -1, -2],
    sunken: [14, 7, 0, -8, -14],
    border: [6, 3, 0, 2, 4],
    'border-strong': [4, 2, 0, 2, 4],
  },
};

/**
 * The backgrounds of a theme at a depth (STEPS); the quiet text is then made to read at 4.5:1 on
 * all of them.
 */
export function shade(dark: boolean, depth: number): Record<string, string> {
  const base = dark ? PALETTE.dark : PALETTE.light;
  const steps = STEPS[dark ? 'dark' : 'light'];
  const at = Math.max(-2, Math.min(2, Math.round(depth) || 0)) + 2;
  const move = (hex: string, by: number) => {
    const [r, g, b] = channels(hex).map((c) => Math.max(0, Math.min(255, Math.round(c + by))));
    return toHex(r!, g!, b!);
  };
  const out: Record<string, string> = {};
  for (const k of Object.keys(steps) as Layer[]) out[k] = move(base[k], steps[k][at]!);
  out.quiet = readableOn(base.quiet, base.text, [out.bg!, out.surface!, out['surface-2']!, out.sunken!]);
  return out;
}

const toHex = (r: number, g: number, b: number) => `#${[r, g, b].map((c) => c.toString(16).padStart(2, '0')).join('')}`;

/** `color`, moved toward `to` in small steps until it reads at 4.5:1 on every one of `pages`. */
function readableOn(color: string, to: string, pages: string[]): string {
  const [r, g, b] = channels(color);
  const [tr, tg, tb] = channels(to);
  for (let k = 0; k <= 20; k++) {
    const m = (c: number, t: number) => Math.round(c + ((t - c) * k) / 20);
    const hex = toHex(m(r, tr), m(g, tg), m(b, tb));
    if (pages.every((p) => contrast(hex, p) >= 4.5)) return hex;
  }
  return to;
}

/** Everything the look sets on the page, worked out again. */
function relook(root: HTMLElement): void {
  const dark = isDark();
  root.setAttribute('data-theme', dark ? 'dark' : 'light');
  const bgs = shade(dark, look.depth);
  for (const [k, v] of Object.entries(bgs)) root.style.setProperty(`--${k}`, v);
  const accent = normalizeAccent(look.accent) ?? DEFAULT_ACCENT;
  root.style.setProperty('--accent', accent);
  root.style.setProperty('--on-accent', onAccent(accent));
  // links and the current page's icon: the accent, readable on every background
  root.style.setProperty('--accent-text', readableOn(accent, dark ? '#ffffff' : '#000000', [bgs.bg!, bgs.surface!, bgs['surface-2']!, bgs.sunken!]));
}

/** The accent a new install starts with: the blue of the design system. */
export const DEFAULT_ACCENT = '#4f8ee0';

/** A few suggestions for the accent; each stays visible (3:1) on both the light and the dark page. */
export const ACCENT_PRESETS = [
  { name: msg('Blue'), hex: '#4f8ee0' },
  { name: msg('Orange'), hex: '#e8590c' },
  { name: msg('Teal'), hex: '#1f9d8f' },
  { name: msg('Green'), hex: '#3d9a4b' },
  { name: msg('Purple'), hex: '#8b6fe0' },
  { name: msg('Pink'), hex: '#d6458f' },
];

/** The page backgrounds of the two themes, for telling when an accent is hard to see. */
const LIGHT_BACKGROUND = '#faf9f5';
const DARK_BACKGROUND = '#262624';

/** The text colour put on an accent fill when it is dark (the design system's text colour). */
const DARK_TEXT = '#1f1e1d';

/** `#rrggbb` in lower case from `#rrggbb` or `#rgb`; `null` when it is not a colour. */
export function normalizeAccent(value: string): string | null {
  const v = value.trim().toLowerCase();
  if (/^#[0-9a-f]{6}$/.test(v)) return v;
  if (/^#[0-9a-f]{3}$/.test(v)) return `#${v[1]}${v[1]}${v[2]}${v[2]}${v[3]}${v[3]}`;
  return null;
}

function channels(hex: string): [number, number, number] {
  const n = parseInt(hex.slice(1), 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
}

function luminance(hex: string): number {
  const [r, g, b] = channels(hex).map((c) => {
    const s = c / 255;
    return s <= 0.03928 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
  }) as [number, number, number];
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

/** WCAG contrast ratio between two `#rrggbb` colours (1 to 21). */
export function contrast(a: string, b: string): number {
  const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x) as [number, number];
  return (hi + 0.05) / (lo + 0.05);
}

/** The text colour that reads best on an accent fill: the design system's dark text, or white. */
export function onAccent(accent: string): string {
  return contrast(accent, DARK_TEXT) >= contrast(accent, '#ffffff') ? DARK_TEXT : '#ffffff';
}

/** Whether an accent stays visible (3:1, the bar for controls and focus rings) on both themes. */
export function accentIsVisible(accent: string): { light: boolean; dark: boolean } {
  return {
    light: contrast(accent, LIGHT_BACKGROUND) >= 3,
    dark: contrast(accent, DARK_BACKGROUND) >= 3,
  };
}

/**
 * Colours the buttons, focus rings, links, the selected block and the arrow of the logo; anything
 * that is not a colour counts as the default.
 */
export function applyAccent(value: string, root: HTMLElement = document.documentElement): void {
  look.accent = value;
  relook(root);
}

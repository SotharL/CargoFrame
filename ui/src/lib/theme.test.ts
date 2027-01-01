import { describe, expect, it } from 'vitest';
import { applyDepth, applyLook, applyTheme, PALETTE, shade } from './theme';

describe('applyTheme', () => {
  it('forces light or dark, and says which one the system gives for system', () => {
    const root = document.createElement('html');
    applyTheme('dark', root);
    expect(root.getAttribute('data-theme')).toBe('dark');
    applyTheme('light', root);
    expect(root.getAttribute('data-theme')).toBe('light');
    // the test browser has no dark system: light
    applyTheme('system', root);
    expect(root.getAttribute('data-theme')).toBe('light');
  });
});

describe('background depth', () => {
  it('makes each depth clearly apart from the next, and keeps all text readable (#193)', () => {
    const lum = (hex: string) => parseInt(hex.slice(1, 3), 16) + parseInt(hex.slice(3, 5), 16) + parseInt(hex.slice(5, 7), 16);
    for (const dark of [false, true]) {
      const base = dark ? PALETTE.dark : PALETTE.light;
      expect(shade(dark, 0).bg).toBe(base.bg);
      for (const depth of [-2, -1, 0, 1, 2]) {
        const s = shade(dark, depth);
        for (const bg of [s.bg!, s.surface!, s['surface-2']!, s.sunken!]) {
          expect(contrast(base.text, bg), `text, depth ${depth}`).toBeGreaterThanOrEqual(7);
          expect(contrast(s.quiet!, bg), `quiet, depth ${depth}`).toBeGreaterThanOrEqual(4.5);
        }
        // the builder's grid is always below the section that holds it (#194)
        expect(lum(s.sunken!), `sunken, depth ${depth}`).toBeLessThan(lum(s.surface!));
        if (depth < 2) {
          // from one step to the next the layers move, together, a clearly visible amount
          const next = shade(dark, depth + 1);
          const moved = (['bg', 'surface', 'surface-2', 'border'] as const).reduce((a, k) => a + Math.abs(lum(s[k]!) - lum(next[k]!)), 0);
          expect(moved, `step after ${depth}`).toBeGreaterThanOrEqual(30);
        }
      }
      // deeper: the page stands further from the sections
      const gap = (d: number) => Math.abs(lum(shade(dark, d).surface!) - lum(shade(dark, d).bg!));
      expect(gap(2)).toBeGreaterThan(gap(0));
      expect(gap(0)).toBeGreaterThan(gap(-2));
    }
  });

  it('sets the backgrounds, and the accent as text readable on them', () => {
    const root = document.createElement('html');
    applyLook({ theme: 'dark', accent: '#e8590c', background_depth: 0 }, root);
    applyDepth(2, root);
    expect(root.style.getPropertyValue('--bg')).toBe(shade(true, 2).bg);
    const link = root.style.getPropertyValue('--accent-text');
    for (const k of ['--bg', '--surface', '--surface-2']) expect(contrast(link, root.style.getPropertyValue(k))).toBeGreaterThanOrEqual(4.5);
    applyDepth(9, root);
    expect(root.style.getPropertyValue('--bg')).toBe(shade(true, 2).bg);
  });
});

import {
  ACCENT_PRESETS, DEFAULT_ACCENT, accentIsVisible, applyAccent, contrast, normalizeAccent, onAccent,
} from './theme';

describe('accent colour', () => {
  it('accepts #rrggbb and #rgb in any case and refuses the rest', () => {
    expect(normalizeAccent('#4F8EE0')).toBe('#4f8ee0');
    expect(normalizeAccent(' #abc ')).toBe('#aabbcc');
    for (const bad of ['', '4f8ee0', '#4f8ee', '#4f8ee0ff', '#gggggg', 'blue']) {
      expect(normalizeAccent(bad), bad).toBeNull();
    }
  });

  it('measures contrast the way the guidelines do', () => {
    expect(contrast('#000000', '#ffffff')).toBeCloseTo(21, 0);
    expect(contrast('#ffffff', '#ffffff')).toBeCloseTo(1, 5);
  });

  it('puts the dark text on the default blue, as the design system says, and white on a dark accent', () => {
    expect(onAccent(DEFAULT_ACCENT)).toBe('#1f1e1d');
    expect(onAccent('#1d3557')).toBe('#ffffff');
    expect(onAccent('#ffd60a')).toBe('#1f1e1d');
  });

  it('warns about an accent that nearly vanishes on one of the themes', () => {
    expect(accentIsVisible(DEFAULT_ACCENT)).toEqual({ light: true, dark: true });
    expect(accentIsVisible('#fff3a0').light).toBe(false);
    expect(accentIsVisible('#1d3557').dark).toBe(false);
  });

  it('suggests only colours that show on both themes, starting with the default', () => {
    expect(ACCENT_PRESETS[0]!.hex).toBe(DEFAULT_ACCENT);
    for (const p of ACCENT_PRESETS) {
      expect(accentIsVisible(p.hex), p.name).toEqual({ light: true, dark: true });
    }
  });

  it('sets the accent and the colour on it, the default for a value that is not a colour', () => {
    const root = document.createElement('html');
    applyAccent('#e8590c', root);
    expect(root.style.getPropertyValue('--accent')).toBe('#e8590c');
    expect(root.style.getPropertyValue('--on-accent')).toBe(onAccent('#e8590c'));
    applyAccent('nonsense', root);
    expect(root.style.getPropertyValue('--accent')).toBe(DEFAULT_ACCENT);
  });

  it('gives every suggested accent a text shade that reads at 4.5:1 on both themes', () => {
    const root = document.createElement('html');
    for (const theme of ['light', 'dark'] as const) {
      for (const { hex } of ACCENT_PRESETS) {
        applyLook({ theme, accent: hex }, root);
        expect(contrast(root.style.getPropertyValue('--accent-text'), root.style.getPropertyValue('--bg'))).toBeGreaterThanOrEqual(4.5);
      }
    }
  });
});

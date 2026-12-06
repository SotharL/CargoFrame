import { describe, expect, it } from 'vitest';
import { PAGES } from './nav';
import { go, parseTarget, restore, route } from './route.svelte';

describe('settings route', () => {
  it('reads a page and an item from the backend target', () => {
    expect(parseTarget('layouts/bug')).toEqual({ page: 'layouts', arg: 'bug' });
    expect(parseTarget('rules')).toEqual({ page: 'rules', arg: null });
    expect(parseTarget('nope/x')).toBeNull();
    expect(parseTarget(null)).toBeNull();
  });

  it('starts on the page in the address, ahead of the remembered one', () => {
    go('rules');
    restore('?page=layouts/bug');
    expect(route).toEqual({ page: 'layouts', arg: 'bug' });
    // Opening from an address does not overwrite what the person last chose themselves.
    restore('');
    expect(route.page).toBe('rules');
  });

  it('starts on the page remembered, and on the first one when it is not a page any more', () => {
    localStorage.setItem('cargoframe.settings.page', 'files');
    restore('');
    expect(route.page).toBe('files');
    route.page = 'connections';
    localStorage.setItem('cargoframe.settings.page', 'safe');
    restore('');
    expect(route.page).toBe('connections');
  });

  it('follows the order a new person sets things up in, with the program itself last', () => {
    expect(PAGES.map((p) => p.id)).toEqual(['connections', 'layouts', 'triggers', 'rules', 'video', 'preferences', 'files', 'system']);
    expect(PAGES.map((p) => p.group)).toEqual(['start', 'capture', 'capture', 'capture', 'capture', 'app', 'app', 'app']);
    expect(PAGES.some((p) => (p.id as string) === 'safe')).toBe(false);
  });

  it('reads a page and what is on it from an address, and nothing from an unknown one', () => {
    expect(parseTarget('layouts/bug')).toEqual({ page: 'layouts', arg: 'bug' });
    expect(parseTarget('video')).toEqual({ page: 'video', arg: null });
    expect(parseTarget('setup')).toBeNull();
  });

  it('gives every page its own icon', () => {
    expect(new Set(PAGES.map((p) => p.icon)).size).toBe(PAGES.length);
  });
});

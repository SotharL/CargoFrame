import { afterEach, describe, expect, it, vi } from 'vitest';
import { cleanup, render, screen, fireEvent } from '@testing-library/svelte';
import SharingBlock from './SharingBlock.svelte';
import type { Block } from '../../lib/types';

type Button = Extract<Block, { type: 'sharing_button' }>;

const block: Button = {
  id: 'send',
  type: 'sharing_button',
  rect: { x: 0, y: 0, w: 4, h: 1 },
  label: 'Create ticket',
  connection_id: null,
  prompt_block_id: null,
  mappings: [],
  on_success: 'close_window',
};

describe('SharingBlock', () => {
  afterEach(cleanup);

  it('uses the layout label when it sends', async () => {
    const onshare = vi.fn();
    render(SharingBlock, { block, enabled: true, reasons: [], onshare });
    await fireEvent.click(screen.getByRole('button', { name: 'Create ticket' }));
    expect(onshare).toHaveBeenCalled();
  });

  it('reads Save locally, whatever the layout label, when there is no active connection', () => {
    render(SharingBlock, {
      block, enabled: true, reasons: [], mode: 'save_locally',
      note: 'No active connection: a zip is saved in /home/me/zips', onshare: () => {},
    });
    expect(screen.getByRole('button', { name: 'Save locally' })).toBeTruthy();
    expect(screen.queryByText('Create ticket')).toBeNull();
    expect(screen.getByText('No active connection: a zip is saved in /home/me/zips')).toBeTruthy();
  });

  it('is disabled and says why when the folder for saved zips is not set', () => {
    render(SharingBlock, {
      block, enabled: false, mode: 'save_locally', note: null,
      reasons: ['Set a “Folder for saved zips” in Settings, Files & backup, When a share fails to save locally'],
      onshare: () => {},
    });
    const button = screen.getByRole('button', { name: 'Save locally' }) as HTMLButtonElement;
    expect(button.disabled).toBe(true);
    // said on the header's line (#150) and in the tooltip, never under the button
    expect(button.title).toMatch(/Folder for saved zips/);
    expect(screen.queryByText(/Folder for saved zips/)).toBeNull();
  });

  it('shows progress while saving', () => {
    render(SharingBlock, {
      block, enabled: false, reasons: [], mode: 'save_locally', sending: true, onshare: () => {},
    });
    expect(screen.getByRole('button', { name: 'Saving…' })).toBeTruthy();
  });

  it('says what a click carries, and the Claude chat that opens', () => {
    render(SharingBlock, {
      block, enabled: true, reasons: [], kind: 'claude', opening: 'Release notes',
      parts: ['Screenshot (edited)', '3 files (12 KB)', 'Prompt'], onshare: () => {},
    });
    // one short line: what goes, then the chat that opens
    const line = screen.getByText('Sends: Screenshot (edited) · 3 files (12 KB) · Prompt → Release notes');
    expect(line.tagName).toBe('P');
    expect(line.getAttribute('title')).toBe('Sends: Screenshot (edited) · 3 files (12 KB) · Prompt → Release notes');
  });

  it('says "Saves" when it saves a zip here, and shows nothing when nothing would go', () => {
    const { unmount } = render(SharingBlock, {
      block, enabled: true, reasons: [], mode: 'save_locally', parts: ['Screenshot'], onshare: () => {},
    });
    expect(screen.getByText('Saves: Screenshot')).toBeTruthy();
    unmount();
    render(SharingBlock, { block, enabled: true, reasons: [], parts: [], onshare: () => {} });
    expect(screen.queryByText(/Sends:/)).toBeNull();
  });

  it('takes its destination colours and names the destination on hover', () => {
    render(SharingBlock, { block, enabled: true, reasons: [], kind: 'reddit', onshare: () => {} });
    const button = screen.getByRole('button', { name: 'Create ticket' });
    // the label first: when it is too long for the button, it is cut there
    expect(button.title).toBe('Create ticket\nSends to Reddit');
    expect(button.parentElement!.getAttribute('style')).toContain('--kind: var(--kind-reddit)');
  });

  it('tells the window when the pointer or focus is on the button', async () => {
    const onhover = vi.fn();
    render(SharingBlock, { block, enabled: true, reasons: [], onshare: () => {}, onhover });
    const button = screen.getByRole('button', { name: 'Create ticket' });
    await fireEvent.mouseEnter(button);
    await fireEvent.mouseLeave(button);
    await fireEvent.focus(button);
    await fireEvent.blur(button);
    expect(onhover.mock.calls.map((c) => c[0])).toEqual([true, false, true, false]);
  });

  it('hides the lines while it is disabled or sending', () => {
    render(SharingBlock, {
      block, enabled: false, reasons: ['Pick a chat'], parts: ['Prompt'], opening: 'Bug triage', onshare: () => {},
    });
    expect(screen.queryByText(/Sends:/)).toBeNull();
    expect(screen.queryByText('Pick a chat')).toBeNull();
  });

  it('keeps the line to one row and puts the full text, and the note, in the tooltip', () => {
    render(SharingBlock, {
      block, enabled: true, reasons: [], parts: ['Screenshot'], note: 'Needs a folder', onshare: () => {},
    });
    expect(screen.getByText('Sends: Screenshot').getAttribute('title')).toBe('Sends: Screenshot\nNeeds a folder');
  });

  it('shows the note when nothing is listed, and rings the button when one of its boxes is lit', () => {
    render(SharingBlock, { block, enabled: true, reasons: [], note: 'No active connection', lit: true, onshare: () => {} });
    expect(screen.getByText('No active connection')).toBeTruthy();
    expect(screen.getByRole('button', { name: 'Create ticket' }).classList.contains('lit')).toBe(true);
  });
});

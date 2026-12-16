import { afterEach, describe, expect, it } from 'vitest';
import { cleanup, fireEvent, render, screen } from '@testing-library/svelte';
import EditTools from './EditTools.svelte';
import type { EditTool } from '../../lib/types';

afterEach(cleanup);

describe('EditTools (0.9.4)', () => {
  it('offers every tool, each a click to turn off and on again; all on writes nothing', async () => {
    const block = $state<{ type: 'screenshot' | 'video'; tools_off?: EditTool[] }>({ type: 'screenshot' });
    render(EditTools, { block });
    const names = screen.getAllByRole('button').map((b) => b.textContent?.trim());
    expect(names).toEqual(['Select', 'Crop', 'Draw', 'Square', 'Circle', 'Arrow', 'Text', 'Hide', 'Read text']);
    expect(screen.getByText('All offered. Click a tool to turn it off.')).toBeTruthy();
    await fireEvent.click(screen.getByRole('button', { name: /Read text/ }));
    await fireEvent.click(screen.getByRole('button', { name: /Crop/ }));
    // in the window's order
    expect(block.tools_off).toEqual(['crop', 'read']);
    expect(screen.getByRole('button', { name: /Crop/ }).getAttribute('aria-pressed')).toBe('false');
    expect(screen.getByText(/2 turned off/)).toBeTruthy();
    await fireEvent.click(screen.getByRole('button', { name: /Crop/ }));
    await fireEvent.click(screen.getByRole('button', { name: /Read text/ }));
    expect(block.tools_off).toBeUndefined();
  });

  it('a recording has its own tools, Keys and Time only when it shows them (#166)', () => {
    render(EditTools, { block: { type: 'video' } });
    const names = () => screen.getAllByRole('button').map((b) => b.textContent?.trim());
    expect(names()).toEqual(['Crop', 'Select', 'Draw', 'Square', 'Circle', 'Arrow', 'Text', 'Follow window', 'Take screenshot']);
    cleanup();
    render(EditTools, { block: { type: 'video', keys: true, clock: true } });
    expect(names()).toEqual(['Crop', 'Select', 'Draw', 'Square', 'Circle', 'Arrow', 'Text', 'Keys', 'Time', 'Follow window', 'Take screenshot']);
  });
});

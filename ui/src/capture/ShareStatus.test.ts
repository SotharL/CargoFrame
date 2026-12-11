import { afterEach, describe, expect, it, vi } from 'vitest';
import { cleanup, render, screen, fireEvent } from '@testing-library/svelte';
import ShareStatus, { type Outcome } from './ShareStatus.svelte';
import type { ShareResult } from '../lib/types';

const sent = (summary: string, url: string | null = null, close = false): ShareResult => ({ status: 'sent', summary, url, notes: [], close });
const failed: ShareResult = {
  status: 'failed', label: 'Sign-in expired', message: 'Jira refused the token', reconnect: true, attempts: 1,
  saved: { place: 'safe_folder', path: '/home/me/zips/CargoFrame_x.zip', note: null },
};

function show(props: { working?: string | null; outcomes?: Outcome[]; notice?: string | null; opened?: string | null; waiting?: { label: string; reasons: string[] }[] }) {
  const handlers = { onopenlink: vi.fn(), onreconnect: vi.fn(), onclose: vi.fn() };
  render(ShareStatus, { ...props, ...handlers });
  return handlers;
}

describe('ShareStatus', () => {
  afterEach(cleanup);

  it('says nothing before a share', () => {
    show({});
    expect(screen.queryByRole('status')).toBeNull();
  });

  it('says what it is doing while it sends, without icons', () => {
    show({ working: 'Sending to Jira… (1/2)' });
    expect(screen.getByText('Sending to Jira… (1/2)')).toBeTruthy();
    expect(screen.queryByRole('button')).toBeNull();
  });

  it('shows one success, its link, and the details on a click', async () => {
    const h = show({ outcomes: [{ id: 's', kind: 'jira', result: sent('Created PROJ-1', 'https://x.test/PROJ-1') }] });
    expect(screen.getByText('Created PROJ-1')).toBeTruthy();
    expect(screen.queryByRole('button', { name: 'What did not go' })).toBeNull();
    await fireEvent.click(screen.getByRole('button', { name: 'Open' }));
    expect(h.onopenlink).toHaveBeenCalledWith('https://x.test/PROJ-1');
    const ok = screen.getByRole('button', { name: 'What was sent' });
    expect(ok.getAttribute('aria-expanded')).toBe('false');
    await fireEvent.click(ok);
    expect(ok.getAttribute('aria-expanded')).toBe('true');
    await fireEvent.click(screen.getByRole('button', { name: 'Close' }));
    expect(h.onclose).toHaveBeenCalled();
  });

  it('shows only the error when nothing went, its text on a click, hidden by a click outside', async () => {
    const h = show({ outcomes: [{ id: 's', kind: 'jira', result: failed }] });
    expect(screen.getByText('Sign-in expired: Jira refused the token')).toBeTruthy();
    expect(screen.queryByRole('button', { name: 'What was sent' })).toBeNull();
    await fireEvent.click(screen.getByRole('button', { name: 'What did not go' }));
    expect(screen.getByText(/saved in your safe folder: \/home\/me\/zips/)).toBeTruthy();
    await fireEvent.click(screen.getByRole('button', { name: 'Reconnect…' }));
    expect(h.onreconnect).toHaveBeenCalled();
    await fireEvent.pointerDown(document.body);
    expect(screen.queryByText(/saved in your safe folder/)).toBeNull();
  });

  it('when part went: the text, the error icon, then the success icon, each with its places', async () => {
    show({
      outcomes: [
        { id: 's', kind: 'jira', result: sent('Created PROJ-1', 'https://x.test/PROJ-1') },
        { id: 's#1', kind: 'discord', result: failed },
      ],
    });
    expect(screen.getByText('Sent to Jira; Discord did not go')).toBeTruthy();
    const icons = screen.getAllByRole('button').filter((b) => b.classList.contains('icon'));
    expect(icons.map((b) => b.getAttribute('aria-label'))).toEqual(['What did not go', 'What was sent']);
    await fireEvent.click(icons[0]!);
    expect(screen.getByText('Discord')).toBeTruthy();
    expect(screen.queryByText('Created PROJ-1')).toBeNull();
    await fireEvent.keyDown(window, { key: 'Escape' });
    await fireEvent.click(icons[1]!);
    expect(screen.getByText('Created PROJ-1')).toBeTruthy();
  });

  it('names every place when all went, with a link for each in the details', async () => {
    const h = show({
      outcomes: [
        { id: 's', kind: 'jira', result: sent('Created PROJ-1', 'https://x.test/PROJ-1') },
        { id: 's#1', kind: 'reddit', result: sent('Posted to r/test', 'https://reddit.test/1') },
      ],
    });
    expect(screen.getByText('Sent to Jira, Reddit')).toBeTruthy();
    // two links: none beside the line, one per place in the details
    expect(screen.queryByRole('button', { name: 'Open' })).toBeNull();
    await fireEvent.click(screen.getByRole('button', { name: 'What was sent' }));
    const open = screen.getAllByRole('button', { name: 'Open' });
    expect(open).toHaveLength(2);
    await fireEvent.click(open[1]!);
    expect(h.onopenlink).toHaveBeenCalledWith('https://reddit.test/1');
  });

  it('says where a local save went', async () => {
    show({ outcomes: [{ id: 's', kind: null, result: { status: 'saved_locally', path: '/home/me/zips/a_local.zip', notes: [], close: false } }] });
    expect(screen.getByText('Saved locally')).toBeTruthy();
    await fireEvent.click(screen.getByRole('button', { name: 'What was sent' }));
    expect(screen.getByText('/home/me/zips/a_local.zip')).toBeTruthy();
  });

  it('is loud when even the copy could not be saved', async () => {
    show({
      outcomes: [{
        id: 's', kind: 'jira',
        result: { status: 'failed', label: 'No network', message: 'offline', reconnect: false, attempts: 4, saved: { place: 'not_saved', path: '/data/tmp/keep.zip', note: 'disk full' } },
      }],
    });
    await fireEvent.click(screen.getByRole('button', { name: 'What did not go' }));
    expect(screen.getByText(/could not be saved. It is still here: \/data\/tmp\/keep.zip \(disk full\)/)).toBeTruthy();
  });

  it('shows what to do before a share as a warning', () => {
    show({ notice: 'Write the prompt first.' });
    expect(screen.getByText('Write the prompt first.')).toBeTruthy();
  });

  it('says in the header what holds the buttons back, not under them (#150)', async () => {
    show({ waiting: [{ label: 'Send', reasons: ['Write the summary first.', 'Choose a project.'] }] });
    expect(screen.getByText('Write the summary first.')).toBeTruthy();
    expect(screen.queryByText('Choose a project.')).toBeNull();
    await fireEvent.click(screen.getByRole('button', { name: 'What is missing' }));
    expect(screen.getByText('Choose a project.')).toBeTruthy();
  });

  it('names the button when more than one is held back, and leaves out one that is ready', () => {
    show({ waiting: [{ label: 'Send', reasons: ['Write the summary first.'] }, { label: 'Save', reasons: [] }, { label: 'Post', reasons: ['Sign in first.'] }] });
    expect(screen.getByText(/Send: Write the summary first\./)).toBeTruthy();
  });

  it('lets an outcome or a notice speak before what is missing', () => {
    show({ notice: 'Write the prompt first.', waiting: [{ label: 'Send', reasons: ['Choose a project.'] }] });
    expect(screen.queryByText(/Choose a project/)).toBeNull();
  });
});

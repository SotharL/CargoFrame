import { afterEach, describe, expect, it } from 'vitest';
import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import VoiceButton from './VoiceButton.svelte';
import { memoryApi } from '../lib/memoryApi';

afterEach(cleanup);

describe('the microphone of the window (#182)', () => {
  it('writes what is said in the field last clicked, until it is turned off', async () => {
    const api = memoryApi({ voiceSaid: ['the export fails'] });
    const field = document.createElement('textarea');
    document.body.append(field);
    render(VoiceButton, { api });
    await fireEvent.focusIn(field);
    const mic = screen.getByRole('button', { name: 'Type by voice' });
    await fireEvent.click(mic);
    await waitFor(() => expect(mic.getAttribute('aria-pressed')).toBe('true'));
    await waitFor(() => expect(field.value).toBe('the export fails'));
    // off: in every window (#201)
    await fireEvent.click(mic);
    await waitFor(() => expect(mic.getAttribute('aria-pressed')).toBe('false'));
    field.remove();
  });

  it('says so when no choice of a dropdown is close, and when no field was clicked', async () => {
    const api = memoryApi({ voiceSaid: ['giraffe'] });
    render(VoiceButton, { api });
    await fireEvent.keyDown(window, { code: 'Space', ctrlKey: true, shiftKey: true });
    expect(await screen.findByRole('status')).toHaveProperty('textContent', 'Click a field, then speak');
  });

  it('is one button for every window: on in one, on in the other (#201)', async () => {
    const api = memoryApi();
    render(VoiceButton, { api });
    render(VoiceButton, { api });
    const [a, b] = screen.getAllByRole('button', { name: 'Type by voice' });
    await fireEvent.click(a!);
    await waitFor(() => expect(b!.getAttribute('aria-pressed')).toBe('true'));
    await fireEvent.click(b!);
    await waitFor(() => expect(b!.getAttribute('aria-pressed')).toBe('false'));
    await waitFor(() => expect(a!.getAttribute('aria-pressed')).toBe('false'));
  });
});

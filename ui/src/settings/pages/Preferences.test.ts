import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import General from './Preferences.svelte';
import { setApiForTests, type Api } from '../../lib/ipc';
import { memoryApi } from '../../lib/memoryApi';

let api: Api;
beforeEach(() => {
  api = memoryApi();
  setApiForTests(api);
});
afterEach(() => {
  cleanup();
  setApiForTests(undefined);
});

describe('Preferences', () => {
  it('holds the language first, then how CargoFrame looks, typing by voice, what it tells you and how it starts', async () => {
    render(General);
    await screen.findByRole('heading', { name: 'Startup' });
    const titles = [...document.querySelectorAll('section h2')].map((h) => h.textContent);
    expect(titles).toEqual(['Language', 'Appearance', 'Typing by voice', 'Notifications', 'Startup']);
  });

  it('has the language dropdown on the line of its title', async () => {
    render(General);
    const box = await screen.findByRole('combobox', { name: 'Language' });
    expect(box.closest('.head')?.querySelector('h2')?.textContent).toBe('Language');
  });

  it('points to Recording for what shows on screen while recording', async () => {
    render(General);
    expect(await screen.findByRole('button', { name: 'Open Recording' })).toBeTruthy();
  });
});

describe('An older copy that starts at sign-in', () => {
  const old = 'C:\\Users\\Ana\\Documents\\GitHub\\CargoFrame\\target\\release\\cargoframe.exe';

  it('says nothing when there is none', async () => {
    render(General);
    await screen.findByRole('heading', { name: 'Startup' });
    expect(screen.queryByRole('alert')).toBeNull();
  });

  it('names it and stops it with one button', async () => {
    setApiForTests(memoryApi({ autostartOthers: [old] }));
    render(General);
    const alert = await screen.findByRole('alert');
    expect(alert.textContent).toContain(old);
    await fireEvent.click(screen.getByRole('button', { name: 'Stop the older copy' }));
    await waitFor(() => expect(screen.queryByRole('alert')).toBeNull());
  });
});

describe('Language', () => {
  afterEach(() => localStorage.removeItem('cargoframe.demo.language'));

  it('follows the computer by default and lists each language in its own name', async () => {
    render(General);
    const box = (await screen.findByRole('combobox', { name: 'Language' })) as HTMLSelectElement;
    expect(box.value).toBe('system');
    const names = [...box.options].map((o) => o.textContent);
    expect(names[0]).toMatch(/^Same as this computer \(.+\)$/);
    expect(names.slice(1)).toEqual(['English', 'Français', 'Español', 'Italiano', 'Deutsch']);
  });

  it('saves the language chosen', async () => {
    render(General);
    const box = await screen.findByRole('combobox', { name: 'Language' });
    await fireEvent.change(box, { target: { value: 'fr' } });
    await waitFor(async () => expect((await api.getGeneral()).language).toBe('fr'));
    expect((await api.getLanguage()).code).toBe('fr');
  });
});

describe('Accent colour', () => {
  afterEach(() => {
    document.documentElement.style.removeProperty('--accent');
    document.documentElement.style.removeProperty('--on-accent');
  });

  it('sits under Theme in Appearance and starts on the design system blue', async () => {
    render(General);
    const hex = (await screen.findByRole('textbox', { name: /Accent colour as a code/ })) as HTMLInputElement;
    expect(hex.value).toBe('#4f8ee0');
    expect((screen.getByRole('button', { name: 'Reset to blue' }) as HTMLButtonElement).disabled).toBe(true);
  });

  it('a suggested colour colours the window at once and is saved', async () => {
    render(General);
    await screen.findByRole('textbox', { name: /Accent colour as a code/ });
    await fireEvent.click(screen.getByRole('button', { name: 'Orange' }));
    expect(document.documentElement.style.getPropertyValue('--accent')).toBe('#e8590c');
    await waitFor(async () => expect((await api.getGeneral()).accent).toBe('#e8590c'));
    expect(screen.getByRole('button', { name: 'Orange' }).getAttribute('aria-pressed')).toBe('true');
  });

  it('a typed code is saved only when it is a colour, and Reset goes back to the blue', async () => {
    render(General);
    const hex = (await screen.findByRole('textbox', { name: /Accent colour as a code/ })) as HTMLInputElement;
    await fireEvent.input(hex, { target: { value: '#12' } });
    expect(screen.getByRole('alert').textContent).toContain('Type a colour like #4f8ee0');
    await fireEvent.change(hex);
    expect((await api.getGeneral()).accent).toBe('#4f8ee0');

    await fireEvent.input(hex, { target: { value: '#ABC' } });
    await fireEvent.change(hex);
    await waitFor(async () => expect((await api.getGeneral()).accent).toBe('#aabbcc'));

    await fireEvent.click(screen.getByRole('button', { name: 'Reset to blue' }));
    await waitFor(async () => expect((await api.getGeneral()).accent).toBe('#4f8ee0'));
    expect(document.documentElement.style.getPropertyValue('--accent')).toBe('#4f8ee0');
  });

  it('says so when a colour is hard to see on one of the themes', async () => {
    render(General);
    const hex = (await screen.findByRole('textbox', { name: /Accent colour as a code/ })) as HTMLInputElement;
    await fireEvent.input(hex, { target: { value: '#fff3a0' } });
    expect(screen.getByText('Hard to see on the light theme')).toBeTruthy();
    await fireEvent.input(hex, { target: { value: '#1d3557' } });
    expect(screen.getByText('Hard to see on the dark theme')).toBeTruthy();
  });

  it('keeps the other settings when the accent is saved', async () => {
    api = memoryApi({ general: { memory_mode: 'always_warm', theme: 'dark' } });
    setApiForTests(api);
    render(General);
    await screen.findByRole('textbox', { name: /Accent colour as a code/ });
    await fireEvent.click(screen.getByRole('button', { name: 'Teal' }));
    await waitFor(async () => {
      const g = await api.getGeneral();
      expect(g).toMatchObject({ accent: '#1f9d8f', memory_mode: 'always_warm', theme: 'dark' });
    });
  });
});

describe('Small animations (#194)', () => {
  it('turns them off for every window and keeps it', async () => {
    api = memoryApi();
    setApiForTests(api);
    render(General);
    const sw = await screen.findByRole('switch', { name: 'Small animations' });
    expect((sw as HTMLInputElement).checked).toBe(true);
    await fireEvent.click(sw);
    await waitFor(async () => expect((await api.getGeneral()).animations).toBe(false));
    expect(document.documentElement.getAttribute('data-motion')).toBe('off');
    await fireEvent.click(sw);
    await waitFor(async () => expect((await api.getGeneral()).animations).toBe(true));
    expect(document.documentElement.hasAttribute('data-motion')).toBe(false);
  });
});

describe('Backgrounds (0.9.5)', () => {
  it('saves how deep the backgrounds are and shows it at once', async () => {
    api = memoryApi({ general: { theme: 'dark' } });
    setApiForTests(api);
    render(General);
    const deeper = await screen.findByRole('radio', { name: 'Deepest' });
    const before = document.documentElement.style.getPropertyValue('--bg');
    await fireEvent.click(deeper);
    await waitFor(async () => expect((await api.getGeneral()).background_depth).toBe(2));
    expect(document.documentElement.style.getPropertyValue('--bg')).not.toBe(before);
  });
});


describe('Typing by voice (#182, #188, #189, #191)', () => {
  it('shows nothing but its switch while off, then the microphone, the models and the language', async () => {
    api = memoryApi();
    setApiForTests(api);
    render(General);
    const on = await screen.findByRole('switch', { name: 'Typing by voice' });
    expect(screen.queryByRole('combobox', { name: 'Microphone' })).toBeNull();
    expect(screen.queryByRole('radiogroup', { name: 'Voice model' })).toBeNull();
    await fireEvent.click(on);
    await waitFor(async () => expect((await api.getGeneral()).voice?.enabled).toBe(true));
    expect(await screen.findByText(/Download the Balanced model/)).toBeTruthy();
    const mic = (await screen.findByRole('combobox', { name: 'Microphone' })) as HTMLSelectElement;
    await waitFor(() => expect(mic.options[0]!.textContent).toBe("The computer's default (Microphone (Realtek Audio))"));
    await fireEvent.change(mic, { target: { value: 'Headset (USB Audio)' } });
    const noise = screen.getByRole('switch', { name: 'Reduce background noise' }) as HTMLInputElement;
    expect(noise.checked).toBe(true);
    await fireEvent.click(noise);
    const downloads = screen.getAllByRole('button', { name: 'Download' });
    expect(downloads).toHaveLength(3);
    await fireEvent.click(downloads[1]!);
    await waitFor(() => expect(screen.getAllByText('Downloaded')).toHaveLength(1));
    await fireEvent.click(screen.getByRole('radio', { name: /Fast/ }));
    await fireEvent.change(screen.getByRole('combobox', { name: 'Language spoken' }), { target: { value: 'auto' } });
    await fireEvent.click(screen.getByRole('switch', { name: /Write it in English/ }));
    await waitFor(async () =>
      expect((await api.getGeneral()).voice).toEqual({
        enabled: true, model: 'tiny', language: 'auto', translate: true, microphone: 'Headset (USB Audio)', denoise: false,
      }),
    );
    // off again: everything under the title goes, the choices are kept
    await fireEvent.click(screen.getByRole('switch', { name: 'Typing by voice' }));
    await waitFor(async () => expect((await api.getGeneral()).voice?.enabled).toBe(false));
    expect(screen.queryByRole('radiogroup', { name: 'Voice model' })).toBeNull();
    expect((await api.getGeneral()).voice?.model).toBe('tiny');
  });
});

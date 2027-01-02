<script lang="ts">
  // Typing by voice (0.9.5, #182): the microphone button. One button for every CargoFrame window
  // (#201): on in one, it is on in all; CargoFrame hears the microphone once and sends each thing
  // said to the window in use, which puts it in the field last clicked there: the words in a
  // text, the closest choice in a dropdown or the tags. With no CargoFrame window open the
  // microphone is closed until one opens. Ctrl+Shift+Space turns it on and off from the keyboard.
  import { onDestroy, onMount } from 'svelte';
  import { t } from '../lib/i18n/index.svelte';
  import Icon from '../lib/components/Icon.svelte';
  import type { Api } from '../lib/ipc';
  import { applySaid, canTake, hintsFor } from '../lib/voice';

  let { api }: { api: Api } = $props();

  let on = $state(false);
  let note = $state('');
  let target: Element | null = null;
  /** The state was heard or set here already: the first answer of voice_state comes too late. */
  let known = false;
  const stops: (() => void)[] = [];

  /** This window is in use, on this field: what is said comes here. */
  function inUse() {
    void api.voiceFocus(hintsFor(target)).catch(() => {});
  }

  function onFocus(e: FocusEvent) {
    const el = e.target as Element | null;
    if (el && canTake(el)) {
      target = el;
      inUse();
    }
  }

  function put(said: string) {
    if (!said) return;
    if (!target || !target.isConnected) {
      note = t('Click a field, then speak');
      return;
    }
    note = applySaid(target, said) ? '' : t('No choice is close to “{said}”', { said });
  }

  onMount(async () => {
    stops.push(
      await api.onVoiceState((s) => {
        known = true;
        on = s.on;
        if (s.problem) note = s.problem;
      }),
    );
    stops.push(await api.onVoiceSaid(put));
    const now = await api.voiceState().catch(() => ({ on: false, problem: null }));
    if (!known) on = now.on;
  });
  onDestroy(() => stops.forEach((f) => f()));

  export async function toggle() {
    note = '';
    inUse();
    // the state every window hears (voice-state) says what it became; a window acting at the same
    // moment is not overwritten by this answer arriving late
    const want = !on;
    known = true;
    on = want;
    await api.voiceToggle(want).catch(() => {
      on = false;
    });
  }

  function onKey(e: KeyboardEvent) {
    if ((e.ctrlKey || e.metaKey) && e.shiftKey && e.code === 'Space') {
      e.preventDefault();
      void toggle();
    }
  }
</script>

<svelte:window onfocusin={onFocus} onfocus={inUse} onkeydown={onKey} />

<span class="voice">
  <button
    type="button"
    class="mic"
    class:on
    aria-pressed={on}
    aria-label={t('Type by voice')}
    title={on ? t('Listening: speak, then pause. Click to stop (Ctrl+Shift+Space)') : t('Type by voice in the field you clicked (Ctrl+Shift+Space)')}
    onmousedown={(e) => e.preventDefault()}
    onclick={toggle}
  >
    <Icon name="mic" />
    {#if on}<span class="dot hearing" aria-hidden="true"></span>{/if}
  </button>
  {#if note}<span class="note" role="status">{note}</span>{/if}
</span>

<style>
  .voice { display: inline-flex; align-items: center; gap: 6px; min-width: 0; }
  .mic { position: relative; display: inline-grid; place-items: center; width: 30px; height: 30px; padding: 0; }
  .mic.on { background: var(--accent); border-color: var(--accent); color: var(--on-accent); }
  .dot { position: absolute; top: 3px; right: 3px; width: 7px; height: 7px; border-radius: 50%; background: var(--err); }
  .dot.hearing { animation: pulse 1.2s ease-in-out infinite; }
  @keyframes pulse { 50% { opacity: 0.35; } }
  @media (prefers-reduced-motion: reduce) { .dot.hearing { animation: none; } }
  .note { font-size: 12px; color: var(--quiet); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; max-width: 260px; }
</style>

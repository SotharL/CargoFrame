<script lang="ts">
  // Typing by voice (0.9.5, #182): the microphone button of the window. On, CargoFrame hears the
  // microphone and, each time something has been said, puts it in the field last clicked: the
  // words in a text, the closest choice in a dropdown or the tags. Off (or the window hidden),
  // the microphone is closed. Ctrl+Shift+Space turns it on and off from the keyboard.
  import { onDestroy } from 'svelte';
  import { t } from '../lib/i18n/index.svelte';
  import Icon from '../lib/components/Icon.svelte';
  import type { Api } from '../lib/ipc';
  import { applySaid, canTake, hintsFor } from '../lib/voice';

  let { api }: { api: Api } = $props();

  let on = $state(false);
  let hearing = $state(false);
  let note = $state('');
  let target: Element | null = null;

  function onFocus(e: FocusEvent) {
    const el = e.target as Element | null;
    if (el && canTake(el)) target = el;
  }

  function put(said: string) {
    if (!said) return;
    if (!target || !target.isConnected) {
      note = t('Click a field, then speak');
      return;
    }
    note = applySaid(target, said) ? '' : t('No choice is close to “{said}”', { said });
  }

  async function run() {
    while (on) {
      hearing = true;
      let said = '';
      try {
        said = await api.voiceListen(hintsFor(target));
      } catch (e) {
        note = String(e);
        on = false;
      } finally {
        hearing = false;
      }
      put(said);
    }
  }

  export function toggle() {
    note = '';
    on = !on;
    if (on) void run();
    else void api.voiceStop().catch(() => {});
  }

  function stop() {
    if (!on) return;
    on = false;
    void api.voiceStop().catch(() => {});
  }

  function onKey(e: KeyboardEvent) {
    if ((e.ctrlKey || e.metaKey) && e.shiftKey && e.code === 'Space') {
      e.preventDefault();
      toggle();
    }
  }

  onDestroy(stop);
</script>

<svelte:window onfocusin={onFocus} onkeydown={onKey} />
<svelte:document onvisibilitychange={() => document.hidden && stop()} />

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
    {#if on}<span class="dot" class:hearing aria-hidden="true"></span>{/if}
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

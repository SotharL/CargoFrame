<script lang="ts">
  import { t } from '../../lib/i18n/index.svelte';
  // Performance: how long CargoFrame keeps its windows ready (the one setting, first), which
  // windows hold memory right now, and how fast it has been on this computer against its targets.
  import { onMount, type Snippet } from 'svelte';
  import { timingKind } from './performance';
  /** A window measured "warm" was already open or kept ready; "cold" had to be built. */
  const noteOf = (n: string) => (n === 'warm' ? t('warm') : n === 'cold' ? t('cold') : n);
  import Section from '../../lib/components/Section.svelte';
  import Chip from '../../lib/components/Chip.svelte';
  import { getApi } from '../../lib/ipc';
  import type { MemoryStatus, TimingView } from '../../lib/types';

  /** The *Windows kept ready* choice and its hint, from System (a General setting). */
  let { keptReady }: { keptReady?: Snippet } = $props();

  let timings = $state<TimingView[]>([]);
  let memory = $state<MemoryStatus | null>(null);
  let refreshing = $state(false);
  let refreshedAt = $state('');

  const windowText = {
    open: t('Open now'),
    kept: t('Hidden, kept ready (holds memory)'),
    closed: t('Closed (no memory held)'),
  } as const;

  async function read() {
    const api = await getApi();
    [timings, memory] = await Promise.all([
      api.getTimings().catch(() => []),
      api.getMemoryStatus().catch(() => null),
    ]);
  }

  onMount(read);

  /** The Refresh button stays on "Refreshing" for a moment even when the answer is instant, so the
   * click is visibly answered, then says when the numbers were read. */
  async function refresh() {
    if (refreshing) return;
    refreshing = true;
    try {
      await Promise.all([read(), new Promise((done) => setTimeout(done, 450))]);
      refreshedAt = new Date().toLocaleTimeString();
    } finally {
      refreshing = false;
    }
  }
</script>

<Section
  title={t('Performance')}
  tour="system.performance"
  hint={t('How long windows are kept ready, which ones hold memory now, and how long the last captures and shares took against the targets CargoFrame aims for.')}
>
  {#if keptReady}<div class="kept" data-tour="system.memory">{@render keptReady()}</div>{/if}
  <div class="sub" aria-busy={refreshing}>
    <h3>{t('Windows right now')}</h3>
    {#if memory}
      <ul class="timings">
        {#each memory.windows as w (w.label)}
          <li>
            <span>{w.name}</span>
            <Chip kind={w.state === 'kept' ? 'warn' : w.state === 'open' ? 'ok' : 'dbg'} label={windowText[w.state]} />
          </li>
        {/each}
      </ul>
    {:else}
      <p class="quiet">{t('Could not read the window state.')}</p>
    {/if}

    <h3>{t('Last measured')}</h3>
    {#if timings.length === 0}
      <p class="quiet">{t('Nothing measured yet. Use a shortcut or share something, then press Refresh.')}</p>
    {:else}
      <ul class="timings">
        {#each timings as item (item.id)}
          <li>
            <span>{item.label}{item.note ? ` (${noteOf(item.note)})` : ''}</span>
            <Chip
              kind={timingKind(item.ms, item.budget_ms)}
              label={item.budget_ms !== null ? t('{ms} ms of {budget}', { ms: item.ms, budget: item.budget_ms }) : t('{ms} ms', { ms: item.ms })}
            />
          </li>
        {/each}
      </ul>
    {/if}
    <div class="refresh">
      <button type="button" onclick={refresh} disabled={refreshing}>
        {refreshing ? t('Refreshing…') : t('Refresh')}
      </button>
      {#if refreshing}<span class="spinner" aria-hidden="true"></span>{/if}
      <span class="quiet" role="status" aria-live="polite">
        {#if refreshing}{t('Reading the current state…')}{:else if refreshedAt}{t('Refreshed at {time}', { time: refreshedAt })}{/if}
      </span>
    </div>
  </div>
</Section>

<style>
  .sub { display: grid; gap: 8px; }
  .kept { display: grid; gap: 6px; padding-bottom: 10px; border-bottom: 1px solid var(--border); }
  .sub h3 { font-size: 13.5px; }
  .timings { list-style: none; margin: 0; padding: 0; display: grid; gap: 6px; }
  .timings li { display: flex; align-items: center; justify-content: space-between; gap: 12px; }
  .refresh { display: flex; align-items: center; gap: 10px; }
  .spinner {
    width: 14px; height: 14px; border-radius: 50%;
    border: 2px solid var(--border-strong); border-top-color: var(--accent);
    animation: spin 0.7s linear infinite;
  }
  @keyframes spin { to { transform: rotate(360deg); } }
  @media (prefers-reduced-motion: reduce) { .spinner { animation-duration: 2.4s; } }
</style>

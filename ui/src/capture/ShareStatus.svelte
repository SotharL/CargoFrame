<script lang="ts" module>
  import type { ServiceKind, ShareResult } from '../lib/types';

  /** What one destination of a press answered (#134). */
  export interface Outcome {
    /** The button or destination id. */
    id: string;
    kind: ServiceKind | null;
    result: ShareResult;
  }
</script>

<script lang="ts">
  // What the window is doing and what came of it, on the header's line (#137): a short text with
  // a spinner while it sends, then the result and an icon for what went and one for what did not.
  // A click on an icon opens the details under it, across the header; a click anywhere else, or
  // Escape, closes them.
  import { t } from '../lib/i18n/index.svelte';
  import { KIND_NAME, kindKey } from '../lib/connector';
  import Spinner from '../lib/components/Spinner.svelte';
  import StatusMark from '../lib/components/StatusMark.svelte';

  let {
    working = null,
    outcomes = [],
    notice = null,
    waiting = [],
    opened = null,
    onopenlink,
    onreconnect,
    onclose,
  }: {
    /** What is being done now ("Sending to Jira…"); `null` when nothing is. */
    working?: string | null;
    outcomes?: Outcome[];
    /** Something to do before a share can go ("Write the prompt first."). */
    notice?: string | null;
    /** The buttons that cannot be pressed yet, and why (#150): said here, not under them. */
    waiting?: { label: string; reasons: string[] }[];
    /** The Claude chat that was opened, when the share went to one. */
    opened?: string | null;
    onopenlink: (url: string) => void;
    onreconnect: () => void;
    onclose: () => void;
  } = $props();

  const placeText: Record<string, string> = {
    safe_folder: t('A copy was saved in your safe folder'),
    picked_folder: t('A copy was saved in the folder you chose'),
    kept_locally: t('A copy was kept in CargoFrame’s own folder'),
    not_saved: t('The copy could not be saved. It is still here'),
  };
  const went = (o: Outcome) => o.result.status === 'sent' || o.result.status === 'saved_locally';
  const good = $derived(outcomes.filter(went));
  const bad = $derived(outcomes.filter((o) => !went(o)));
  const service = (o: Outcome) => (o.result.status === 'saved_locally' ? t('Saved locally') : KIND_NAME[kindKey(o.kind)]);
  /** One line: the one result, or how many went where. */
  /** Before any share: what holds the buttons back, the first thing to do first. */
  const holding = $derived(outcomes.length === 0 && !notice ? waiting.filter((w) => w.reasons.length > 0) : []);
  const line = $derived.by(() => {
    if (notice) return notice;
    if (holding.length > 0) {
      const first = holding[0]!.reasons[0]!;
      return holding.length > 1 || waiting.length > 1 ? `${holding[0]!.label}: ${first}` : first;
    }
    if (outcomes.length === 1) {
      const r = outcomes[0]!.result;
      if (r.status === 'sent') return opened ? `${r.summary} · ${t('Opened: {opened}', { opened })}` : r.summary;
      if (r.status === 'saved_locally') return t('Saved locally');
      if (r.status === 'blocked') return r.reasons[0] ?? '';
      return `${r.label}: ${r.message}`;
    }
    if (bad.length === 0) return t('Sent to {where}', { where: good.map(service).join(', ') });
    if (good.length === 0) return t('Nothing was sent');
    return t('Sent to {where}; {failed} did not go', { where: good.map(service).join(', '), failed: bad.map(service).join(', ') });
  });
  /** The one link to open, beside the line, when a single place was made. */
  const link = $derived.by(() => {
    const urls = good.flatMap((o) => (o.result.status === 'sent' && o.result.url ? [o.result.url] : []));
    return urls.length === 1 ? urls[0]! : null;
  });
  const keepOpen = $derived(outcomes.some((o) => (o.result.status === 'sent' || o.result.status === 'saved_locally') && !o.result.close));

  let open = $state<'good' | 'bad' | 'wait' | null>(null);
  let box = $state<HTMLElement | null>(null);
  // a new press closes what was open
  $effect(() => {
    void outcomes;
    open = null;
  });
  function away(e: PointerEvent) {
    if (open && box && !box.contains(e.target as Node)) open = null;
  }
  function key(e: KeyboardEvent) {
    if (open && e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      open = null;
    }
  }
</script>

<svelte:window onpointerdown={away} onkeydown={key} />

{#if working || notice || outcomes.length > 0 || holding.length > 0}
  <div class="status" bind:this={box} role="status" aria-live="polite">
    {#if working}
      <Spinner label={working} />
      <span class="text one-line">{working}</span>
    {:else}
      <span class="text one-line" class:warn={!!notice || holding.length > 0} title={line}>{line}</span>
      {#if link}<button class="small" onclick={() => onopenlink(link)}>{t('Open')}</button>{/if}
      {#if holding.length > 0}
        <button
          class="icon"
          aria-expanded={open === 'wait'}
          title={t('What is missing')}
          aria-label={t('What is missing')}
          onclick={() => (open = open === 'wait' ? null : 'wait')}
        ><StatusMark kind="warn" size={20} /></button>
      {/if}
      {#if bad.length > 0}
        <button
          class="icon"
          aria-expanded={open === 'bad'}
          title={t('What did not go')}
          aria-label={t('What did not go')}
          onclick={() => (open = open === 'bad' ? null : 'bad')}
        ><StatusMark kind="err" size={20} /></button>
      {/if}
      {#if good.length > 0}
        <button
          class="icon"
          aria-expanded={open === 'good'}
          title={t('What was sent')}
          aria-label={t('What was sent')}
          onclick={() => (open = open === 'good' ? null : 'good')}
        ><StatusMark kind="ok" size={20} /></button>
      {/if}
    {/if}
    {#if open === 'wait'}
      <div class="details">
        {#each holding as w (w.label)}
          <div class="row">
            <strong>{w.label}</strong>
            {#each w.reasons as r (r)}<span class="reason">{r}</span>{/each}
          </div>
        {/each}
      </div>
    {:else if open}
      <div class="details">
        {#each open === 'good' ? good : bad as o (o.id)}
          {@const r = o.result}
          <div class="row">
            <strong>{service(o)}</strong>
            {#if r.status === 'sent'}
              <span class="selectable">{r.summary}</span>
              {#if r.url}<button class="small" onclick={() => onopenlink(r.url!)}>{t('Open')}</button>{/if}
            {:else if r.status === 'saved_locally'}
              <span class="selectable path">{r.path}</span>
            {:else if r.status === 'blocked'}
              <span>{r.reasons.join(' · ')}</span>
            {:else}
              <span class="selectable">{r.label}: {r.message}</span>
              {#if r.reconnect}<button class="small" onclick={onreconnect}>{t('Reconnect…')}</button>{/if}
              <span class="quiet selectable path">
                {r.saved ? `${placeText[r.saved.place]}: ${r.saved.path}` : t('No copy could be made')}{r.saved?.note ? ` (${r.saved.note})` : ''}
              </span>
            {/if}
            {#if r.status === 'sent' || r.status === 'saved_locally'}
              {#each r.notes as n (n)}<span class="quiet note">{n}</span>{/each}
            {/if}
          </div>
        {/each}
        {#if open === 'good' && keepOpen}<button class="small close" onclick={onclose}>{t('Close')}</button>{/if}
      </div>
    {/if}
  </div>
{/if}

<style>
  /* the rest of the header's line, right-aligned; the text gives way first */
  .status { position: relative; display: flex; align-items: center; justify-content: flex-end; gap: 8px; min-width: 0; flex: 1 1 260px; }
  .text { font-size: 13px; color: var(--quiet); }
  .text.warn { color: var(--warn-text); }
  /* a solid mark on a plain round button; it opens: a hover and an open state say so */
  .icon {
    flex: none; width: 28px; height: 28px; padding: 0; border-radius: 50%;
    display: grid; place-items: center; background: transparent; border-color: transparent;
    cursor: pointer; transition: background-color 0.12s, border-color 0.12s;
  }
  .icon:hover { background: var(--surface-2); border-color: var(--border); }
  .icon[aria-expanded='true'] { border-color: var(--text); }
  .small { flex: none; padding: 3px 10px; font-size: 12.5px; }
  /* the details, under the line, from its left edge to the window's other side */
  .details {
    position: absolute; top: calc(100% + 8px); right: 0; z-index: 20;
    width: max(100%, min(560px, calc(100vw - 28px))); max-height: 50vh; overflow: auto;
    display: grid; gap: 8px; padding: 10px 12px;
    background: var(--surface); border: 1px solid var(--border); border-radius: var(--radius);
    box-shadow: 0 6px 18px color-mix(in srgb, #000 22%, transparent);
  }
  .row { display: flex; flex-wrap: wrap; align-items: baseline; gap: 4px 8px; font-size: 13px; min-width: 0; }
  .path, .note { font-size: 12.5px; overflow-wrap: anywhere; }
  .note, .reason { flex-basis: 100%; }
  .close { justify-self: end; }
</style>

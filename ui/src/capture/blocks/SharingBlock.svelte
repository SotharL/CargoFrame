<script lang="ts">
  import { t } from '../../lib/i18n/index.svelte';
  import Chip from '../../lib/components/Chip.svelte';
  import { kindStyle, KIND_NAME, kindKey } from '../../lib/connector';
  import type { Block, ServiceKind } from '../../lib/types';

  type SharingBlock = Extract<Block, { type: 'sharing_button' }>;
  let {
    block,
    enabled,
    reasons,
    mode = 'send',
    note = null,
    kind = null,
    others = [],
    parts = [],
    opening = null,
    sending = false,
    lit = false,
    onshare,
    onhover,
  }: {
    block: SharingBlock;
    enabled: boolean;
    reasons: string[];
    /** `save_locally`: no active connection, so the button saves a zip and says so. */
    mode?: 'send' | 'save_locally';
    note?: string | null;
    /** The destination, which gives the button its colour. `null` saves a zip here. */
    kind?: ServiceKind | null;
    /** The other places the same press sends to (#134), each a dot of its colour on the button. */
    others?: (ServiceKind | null)[];
    /** What a click carries right now ("Screenshot (edited)", "3 files (12 KB)", "Prompt"…). */
    parts?: string[];
    /** The Claude chat that opens, said before the click. */
    opening?: string | null;
    sending?: boolean;
    /** One of this button's boxes is under the pointer. */
    lit?: boolean;
    onshare: () => void;
    /** Hovering or focusing the button lights up the blocks it sends. */
    onhover?: (on: boolean) => void;
  } = $props();

  /** One short line: what goes, then the chat that opens. The whole of it is in the tooltip. */
  const summary = $derived.by(() => {
    if (parts.length === 0) return '';
    const what = parts.join(' · ');
    const line = mode === 'save_locally' ? t('Saves: {what}', { what }) : t('Sends: {what}', { what });
    return opening ? `${line} → ${opening}` : line;
  });
  const full = $derived([summary, note].filter(Boolean).join('\n'));
  const services = $derived([kind, ...others].map((k) => KIND_NAME[kindKey(k)]).join(', '));
</script>

<div class="share" style={kindStyle(kind)}>
  <button
    class="send"
    class:lit
    disabled={!enabled}
    aria-busy={sending}
    title={[mode === 'save_locally' ? '' : block.label, t('Sends to {service}', { service: services }), full].filter(Boolean).join('\n')}
    onclick={onshare}
    onmouseenter={() => onhover?.(true)}
    onmouseleave={() => onhover?.(false)}
    onfocus={() => onhover?.(true)}
    onblur={() => onhover?.(false)}
  >
    <span class="label">
      {#if mode === 'save_locally'}
        {sending ? t('Saving…') : t('Save locally')}
      {:else}
        {sending ? t('Sending…') : block.label || t('Share')}
      {/if}
    </span>
    {#if others.length > 0}
      <span class="also" aria-hidden="true">{#each others as k, i (i)}<i style={kindStyle(k)}></i>{/each}</span>
      <span class="sr-only">{t('Also sends to {services}', { services: others.map((k) => KIND_NAME[kindKey(k)]).join(', ') })}</span>
    {/if}
  </button>
  {#if enabled && !sending && (summary || note)}
    <p class="quiet line selectable" title={full}>{summary || note}</p>
  {/if}
  {#if !enabled && !sending && reasons.length > 0}
    <div class="why">
      {#each reasons as r (r)}<Chip kind="warn" label={r} />{/each}
    </div>
  {/if}
</div>

<style>
  /* Whatever its size, the block never grows past its cell: the label and the reasons are cut
     (the button's tooltip says them in full). */
  .share { display: grid; gap: 4px; align-content: start; min-width: 0; min-height: 0; overflow: hidden; }
  .send {
    width: 100%; min-width: 0; padding: 8px 12px; font-weight: 600;
    background: var(--kind); color: var(--on-kind);
    border: 2px solid var(--kind-line);
  }
  .send:hover:not(:disabled) { background: var(--kind); filter: brightness(1.1); }
  .send:disabled { opacity: 0.55; }
  .send:focus-visible { outline: 2px solid var(--kind-line); outline-offset: 2px; }
  .send.lit { box-shadow: 0 0 0 3px var(--bg), 0 0 0 5px var(--kind-line); }
  .send { display: flex; align-items: center; justify-content: center; gap: 8px; }
  .label { display: block; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  /* the other places, after the label: one dot each in its service's colour */
  .also { display: flex; flex: none; }
  .also i {
    width: 12px; height: 12px; border-radius: 50%; margin-left: -3px;
    background: var(--kind); border: 2px solid var(--on-kind);
  }
  .why { display: flex; flex-wrap: wrap; gap: 4px; min-width: 0; overflow: hidden; }
  /* A single line; the full text is the tooltip. */
  .line { margin: 0; font-size: 12.5px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  /* A block only one row high has no room for it: the button's tooltip says it instead. */
  @container (max-height: 72px) {
    .line { display: none; }
  }
</style>

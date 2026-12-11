<script lang="ts">
  import { t } from '../i18n/index.svelte';
  // A drop down you can search: type to narrow the list, arrows and Enter to pick, Esc to close.
  // `free` lets the person keep what they typed when it is not in the list (a field key, say);
  // without it the value is always one of the options. `also` holds choices that are not listed
  // until something is typed, then are searched together with the others. An option with a `group`
  // is listed under that heading, where the heading changes.
  import type { ComboOption } from '../types';
  import { floatUnder } from '../floating';

  let {
    options,
    also = [],
    value = $bindable(''),
    free = false,
    placeholder = t('Type to search…'),
    label,
    id,
    disabled = false,
    emptyText = t('Nothing matches'),
    onchange,
    onquery,
    remote = false,
    labelledby,
  }: {
    options: readonly ComboOption[];
    also?: readonly ComboOption[];
    value: string;
    free?: boolean;
    placeholder?: string;
    /** The accessible name when there is no visible <label for={id}>. */
    label?: string;
    /** The id of the element that names it (a block's title), in place of `label`. */
    labelledby?: string;
    id?: string;
    disabled?: boolean;
    emptyText?: string;
    onchange?: (value: string) => void;
    /** What is typed, as it is typed (a list the service searches asks again with it). */
    onquery?: (query: string) => void;
    /** The options are already what the service found for the text typed: shown as they are. */
    remote?: boolean;
  } = $props();

  /** The narrowest the list is drawn, in pixels, however small its box. */
  const uid = `cb-${Math.random().toString(36).slice(2, 8)}`;
  const listId = `${uid}-list`;

  let open = $state(false);
  let typing = $state(false);
  let query = $state('');
  let active = $state(0);
  let list = $state<HTMLUListElement>();
  let wrap = $state<HTMLDivElement>();

  const shown = $derived(
    options.find((o) => o.value === value)?.label ?? also.find((o) => o.value === value)?.label ?? (free ? value : ''),
  );
  const matches = $derived.by(() => {
    const q = (typing ? query : '').trim().toLowerCase();
    if (!q || remote) return options;
    const seen = new Set(options.map((o) => o.value));
    const everything = [...options, ...also.filter((o) => !seen.has(o.value))];
    return everything.filter((o) => `${o.label} ${o.value} ${o.note ?? ''}`.toLowerCase().includes(q));
  });

  $effect(() => {
    // Keep the highlighted entry in view while arrowing through a long list.
    if (open) (list?.querySelectorAll('[role="option"]')[active] as HTMLElement | undefined)?.scrollIntoView?.({ block: 'nearest' });
  });

  function pick(o: ComboOption) {
    value = o.value;
    typing = false;
    open = false;
    onchange?.(o.value);
  }

  function onInput(e: Event & { currentTarget: HTMLInputElement }) {
    typing = true;
    query = e.currentTarget.value;
    open = true;
    active = 0;
    onquery?.(query);
    if (free) {
      value = query;
      onchange?.(query);
    }
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      e.preventDefault();
      if (!open) {
        open = true;
        return;
      }
      const n = matches.length;
      if (n) active = (active + (e.key === 'ArrowDown' ? 1 : n - 1)) % n;
    } else if (e.key === 'Enter' && open) {
      const o = matches[active];
      if (o) {
        e.preventDefault();
        pick(o);
      } else if (free) {
        open = false;
      }
    } else if (e.key === 'Escape' && open) {
      e.preventDefault();
      e.stopPropagation();
      open = false;
      typing = false;
    }
  }

  function onBlur() {
    open = false;
    typing = false;
  }
</script>

<div class="combo" bind:this={wrap}>
  <input
    {id}
    type="text"
    role="combobox"
    aria-label={label}
    aria-labelledby={labelledby}
    aria-expanded={open}
    aria-controls={listId}
    aria-autocomplete="list"
    aria-activedescendant={open && matches[active] ? `${uid}-o${active}` : undefined}
    autocomplete="off"
    spellcheck="false"
    {placeholder}
    {disabled}
    value={typing ? query : shown}
    oninput={onInput}
    onkeydown={onKey}
    onfocus={(e) => { open = true; active = Math.max(0, options.findIndex((o) => o.value === value)); e.currentTarget.select(); }}
    onblur={onBlur}
    onclick={() => (open = true)}
  />
  <span class="caret" aria-hidden="true">▾</span>
  {#if open}
    <ul
      id={listId}
      role="listbox"
      bind:this={list}
      aria-label={label}
      use:floatUnder={wrap}
    >
      {#each matches as o, i (i)}
        {#if o.group && o.group !== matches[i - 1]?.group}
          <li class="heading" role="presentation">{o.group}</li>
        {/if}
        <li
          id="{uid}-o{i}"
          role="option"
          aria-selected={o.value === value}
          class:active={i === active}
          onpointerdown={(e) => { e.preventDefault(); pick(o); }}
          onpointerenter={() => (active = i)}
        >
          <span class="text">{o.label}</span>
          {#if o.note}<span class="note">{o.note}</span>{/if}
        </li>
      {:else}
        <li class="none" role="presentation">{free && typing && query.trim() ? t('Use “{text}”', { text: query.trim() }) : emptyText}</li>
      {/each}
    </ul>
  {/if}
</div>

<style>
  .combo { position: relative; width: 100%; }
  input { width: 100%; padding-right: 26px; }
  .caret { position: absolute; right: 9px; top: 50%; transform: translateY(-50%); color: var(--quiet); pointer-events: none; font-size: 12px; }
  ul {
    box-sizing: border-box;
    margin: 0; padding: 4px; list-style: none; overflow-y: auto;
    background: var(--surface); border: 1px solid var(--border-strong); border-radius: var(--radius-sm);
    box-shadow: 0 6px 18px color-mix(in srgb, #000 22%, transparent);
  }
  li { display: flex; gap: 8px; justify-content: space-between; align-items: baseline; padding: 5px 8px; border-radius: 5px; cursor: pointer; }
  li.active { background: color-mix(in srgb, var(--accent) 18%, transparent); }
  li[aria-selected='true'] .text { font-weight: 600; }
  .text { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .note { flex: 0 1 auto; min-width: 0; max-width: 50%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 11.5px; color: var(--quiet); }
  .none { color: var(--quiet); cursor: default; }
  .heading { display: block; padding: 6px 8px 2px; font-size: 11.5px; font-weight: 600; color: var(--quiet); cursor: default; }
</style>

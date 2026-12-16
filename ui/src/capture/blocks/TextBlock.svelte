<script lang="ts">
  import { t } from '../../lib/i18n/index.svelte';
  import { roleTag } from '../../lib/roles';
  import { KIND_NAME } from '../../lib/connector';
  import type { Block, ServiceKind } from '../../lib/types';
  import RichBox from './RichBox.svelte';
  import { MARKS, type Mark } from './formatting';
  import { getApi } from '../../lib/ipc';

  type TextBlock = Extract<Block, { type: 'text' }>;
  let {
    block,
    value = $bindable(''),
    marks = [],
    services = [],
    offered = [],
  }: {
    block: TextBlock;
    value: string;
    /** The formatting buttons to offer, and the services they are for. None: a plain box. */
    marks?: Mark[];
    services?: ServiceKind[];
    /** This capture's values (name, value): picked in the box, the value goes in as it is. */
    offered?: [string, string][];
  } = $props();
  const id = $derived(`text-${block.id}`);
  const inside = $derived(block.placement === 'inside');
  const tag = $derived(roleTag(block.role));
  const buttons = $derived(MARKS.filter((m) => marks.includes(m.mark)));
  const forWhom = $derived(services.map((k) => KIND_NAME[k]).join(', '));
  let rich = $state<RichBox>();

  // ---- a value of this capture, put in the text (#168) ----
  /** What each value is, as Settings describes it: read once for every block. */
  let about = $state<Record<string, string>>({});
  let picking = $state(false);
  let query = $state('');
  let at = $state(0);
  let search = $state<HTMLInputElement>();
  /** The picture and the clip go in by their place, the share puts them there; the rest as they are. */
  const PLACED = ['capture.screenshot', 'capture.recording'];
  const found = $derived.by(() => {
    const q = query.trim().toLowerCase();
    return offered
      .map(([name, value]) => ({ name, value, about: about[name] ?? name }))
      .filter((v) => !q || `${v.name} ${v.about} ${v.value}`.toLowerCase().includes(q));
  });
  async function openPicker() {
    picking = !picking;
    if (!picking) return;
    query = '';
    at = 0;
    if (Object.keys(about).length === 0) {
      const list = await (await getApi()).listVariables().catch(() => []);
      about = Object.fromEntries(list.map((v) => [v.name, v.description]));
    }
    search?.focus();
  }
  function put(v: { name: string; value: string }) {
    picking = false;
    rich?.insert(PLACED.includes(v.name) ? `{{${v.name}}}` : v.value);
  }
  function onSearchKey(e: KeyboardEvent) {
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      e.preventDefault();
      if (found.length) at = (at + (e.key === 'ArrowDown' ? 1 : found.length - 1)) % found.length;
    } else if (e.key === 'Enter') {
      e.preventDefault();
      const v = found[at];
      if (v) put(v);
    } else if (e.key === 'Escape') {
      e.preventDefault();
      picking = false;
    }
  }
  const short = (s: string) => (s.length > 60 ? `${s.slice(0, 57)}…` : s);
</script>

<div class="text">
  {#if !inside}
    <div class="title" id={`${id}-label`}><span class="one-line" title={block.title}>{block.title}</span>{#if tag}<span class="role">{tag}</span>{/if}</div>
  {/if}
  {#if buttons.length > 0}
    <div class="tools" role="toolbar" aria-label={t('Formatting for {forWhom}', { forWhom })} title={t('Written the way {forWhom} shows it when sent', { forWhom })}>
      {#each buttons as b (b.mark)}
        <button
          type="button"
          class={b.mark}
          aria-label={b.label}
          title={b.hint}
          onmousedown={(e) => e.preventDefault()}
          onclick={() => rich?.format(b.mark)}
        ><span class="glyph" data-glyph={b.text} aria-hidden="true"></span></button>
      {/each}
      {#if offered.length > 0}
        <button
          type="button"
          class="value"
          aria-expanded={picking}
          aria-label={t('Put a value of this capture in the text')}
          title={t('Put a value of this capture in the text')}
          onmousedown={(e) => e.preventDefault()}
          onclick={openPicker}
        >{'{ }'} {t('Value')}</button>
      {/if}
    </div>
  {/if}
  <!-- Title "inside the box" saves a row: it sits in the empty box like a hint and goes away as soon as
       there is text. The title is still the box's tooltip, so hovering the box tells what it is. -->
  <div class="field" class:inside class:one={block.one_line} title={inside ? block.title : undefined} data-content>
    {#if picking}
      <!-- over the box, so the block keeps its size (#168) -->
      <div class="picker">
        <input
          bind:this={search}
          bind:value={query}
          type="search"
          role="combobox"
          aria-expanded="true"
          aria-controls="{block.id}-values"
          aria-activedescendant={found[at] ? `${block.id}-value-${at}` : undefined}
          placeholder={t('Search the values of this capture')}
          aria-label={t('Search the values of this capture')}
          oninput={() => (at = 0)}
          onkeydown={onSearchKey}
          onblur={() => (picking = false)}
        />
        <ul role="listbox" id="{block.id}-values" aria-label={t('Values of this capture')}>
          {#each found as v, i (v.name)}
            <!-- an option of the list: the keys are the search box's (arrows, Enter), a click picks it too -->
            <!-- svelte-ignore a11y_click_events_have_key_events -->
            <li id="{block.id}-value-{i}" role="option" aria-selected={i === at} onmousedown={(e) => e.preventDefault()} onclick={() => put(v)}>
              <span class="about">{v.about}</span>
              <span class="now">{PLACED.includes(v.name) ? t('Shown in the text when sent') : short(v.value)}</span>
            </li>
          {:else}
            <li class="none">{t('No value has these words')}</li>
          {/each}
        </ul>
      </div>
    {/if}
    {#if inside && value === ''}
      <div class="inner" aria-hidden="true">{block.title}{#if tag}<span class="role">{tag}</span>{/if}</div>
    {/if}
    {#if buttons.length > 0}
      <RichBox
        bind:this={rich}
        bind:value
        {id}
        {marks}
        label={inside ? block.title : undefined}
        labelledby={inside ? undefined : `${id}-label`}
      />
    {:else}
      <textarea {id} bind:value spellcheck="true" aria-label={inside ? block.title : undefined} aria-labelledby={inside ? undefined : `${id}-label`}></textarea>
    {/if}
  </div>
</div>

<style>
  .glyph::before { content: attr(data-glyph); }
  /* the rows above the box take what they need, the box the rest */
  .text { display: flex; flex-direction: column; gap: 4px; height: 100%; min-height: 0; }
  .text > :not(.field) { flex: none; }
  /* One row, scrolled sideways in a narrow block: wrapped onto a second row, it took the text's
     room in a small window (the overflow check, 0.7.3). */
  .tools { display: flex; flex-wrap: nowrap; gap: 4px; overflow-x: auto; scrollbar-width: thin; }
  .tools button { flex: none; }
  .tools button {
    min-width: 28px; height: 26px; padding: 0 6px; font-size: 12.5px; line-height: 1;
    border: 1px solid var(--border-strong); border-radius: var(--radius-sm); background: var(--surface); color: inherit; cursor: pointer;
  }
  .tools button:hover { background: var(--surface-2); }
  .tools .bold { font-weight: 700; }
  .tools .italic { font-style: italic; }
  .tools .underline { text-decoration: underline; }
  .tools .code { font-family: var(--mono); font-size: 11.5px; }
  .tools .value { margin-left: auto; font-family: inherit; }
  .picker {
    position: absolute; inset: 0 0 auto 0; z-index: 3; display: grid; gap: 4px; max-height: 100%; min-height: 0;
    grid-template-rows: auto minmax(0, 1fr); padding: 6px; border: 1px solid var(--border-strong); border-radius: var(--radius-sm);
    background: var(--surface); box-shadow: var(--shadow, 0 4px 12px rgb(0 0 0 / 0.25));
  }
  .picker input { width: 100%; min-width: 0; }
  .picker ul { list-style: none; margin: 0; padding: 0; max-height: 160px; overflow: auto; min-height: 0; }
  .picker li[role='option'] {
    display: flex; gap: 8px; justify-content: space-between; padding: 3px 6px; border-radius: var(--radius-sm); cursor: pointer;
  }
  .picker li[aria-selected='true'], .picker li[role='option']:hover { background: var(--surface-2); }
  .picker .about { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .picker .now { color: var(--quiet); flex: none; max-width: 50%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .picker .none { color: var(--quiet); padding: 3px 6px; }
  .title { font-weight: 600; font-size: 13px; display: flex; gap: 6px; align-items: center; }
  .role { flex: none;
    font-weight: 600; font-size: 11px; padding: 0 6px; border-radius: 999px;
    border: 1px solid var(--accent); color: var(--text);
    background: color-mix(in srgb, var(--accent) 16%, transparent);
  }
  /* never less than one line of text, however small the block's share of the window gets; the
     cell scrolls instead. "One line high" keeps it at that. */
  .field { --one-line: calc(1.4em + 18px); position: relative; flex: 1 1 0; min-height: var(--one-line); display: grid; }
  .field.one { flex: none; height: var(--one-line); }
  textarea {
    width: 100%; height: 100%; min-height: 0; resize: none; line-height: 1.4;
    background: var(--surface); border: 1px solid var(--border-strong);
    border-radius: var(--radius-sm); padding: 8px; font: inherit; color: inherit;
  }
  .inner {
    position: absolute; top: 9px; left: 9px; right: 9px; color: var(--quiet); font-size: 13px;
    display: flex; gap: 6px; align-items: center; pointer-events: none;
  }
  /* The first row keeps room at its end for the dots of the sharing buttons (App sets --corner). */
  .text > :first-child:not(.field) { padding-right: var(--corner, 0px); }
  /* a row that scrolls keeps that room outside itself, so no button goes under the dots */
  .text > .tools:first-child { padding-right: 0; margin-right: var(--corner, 0px); }
</style>

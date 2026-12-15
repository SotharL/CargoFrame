<script lang="ts">
  import { t } from '../../lib/i18n/index.svelte';
  import Tr from '../../lib/i18n/Tr.svelte';
  // The editor for a text block's starting text. Instead of typing {names} from memory, type { or
  // click what you want in the list on the right: a value to fill in, a value read from a file, a picture
  // shown in the text, a link, or a custom link where a word becomes the link and part of the
  // address is live data. The list has a search box, and the values most texts use come first.
  //
  // When the box is the message of a sharing button, it is the formatted box of the capture window
  // here too, with the same buttons: "- Seen in `{app.exe}` **({project.name})**" is written
  // and shown formatted, and each capture fills in the values inside the marks. "Values" shows the
  // text as the last capture would fill it.
  import { onMount, tick } from 'svelte';
  import type { ItemEntry, Rule, ServiceKind, VariableInfo } from '../../lib/types';
  import { getApi } from '../../lib/ipc';
  import { fillIn, token } from '../../lib/valueNames';
  import { filesOf, valueList } from '../data/values';
  import RichBox from '../../capture/blocks/RichBox.svelte';
  import { MARKS, insertBlock, type Mark } from '../../capture/blocks/formatting';
  import { KIND_NAME } from '../../lib/connector';
  import {
    GROUPS,
    LINK_STYLES,
    MEDIA_SERVICES,
    MEDIA_TABLE,
    QUICK_VARIABLES,
    groupOf,
    MOST_USED,
    insertAt,
    looksLikeAddress,
    makeLink,
    matches,
    quickLabel,
    type LinkStyle,
  } from './automation';

  let {
    value = $bindable(''),
    variables,
    rules,
    marks = [],
    services = [],
  }: {
    value: string;
    variables: VariableInfo[];
    rules: ItemEntry<Rule>[];
    /** The formatting on offer (the box is the message of a button); none: a plain text area. */
    marks?: Mark[];
    services?: ServiceKind[];
  } = $props();

  let area = $state<HTMLTextAreaElement>();
  let rich = $state<RichBox>();
  const buttons = $derived(MARKS.filter((m) => marks.includes(m.mark)));
  const forWhom = $derived(services.map((k) => KIND_NAME[k]).join(', '));

  type Value = { name: string; label: string; about: string; group: string };
  /** Every value on offer, each once: the built-in ones, then each one read from a file. The list of
   *  variables already holds the values read from files (`rule.…`); the rules give them their names. */
  const all = $derived.by<Value[]>(() => {
    const fromFiles: Value[] = valueList(rules).map((v) => ({
      name: `rule.${v.key}`,
      label: v.name || v.key,
      about: v.combined ? t('Made from other values') : t('Read from {files}', { files: filesOf(v).join(', ') || t('a file') }),
      group: 'From files',
    }));
    const out: Value[] = [];
    const seen = new Set<string>();
    const add = (v: Value) => {
      if (seen.has(v.name)) return;
      seen.add(v.name);
      out.push(v);
    };
    for (const v of variables) {
      // a picture in the text only where a service the text goes to shows it there
      if (MEDIA_SERVICES[v.name] && !services.some((k) => MEDIA_SERVICES[v.name]!.includes(k))) continue;
      const named = fromFiles.find((f) => f.name === v.name);
      add(named ?? { name: v.name, label: quickLabel(v.name), about: v.description, group: groupOf(v.name) });
    }
    fromFiles.forEach(add);
    return out;
  });
  const fileValues = $derived(all.filter((v) => v.group === 'From files'));
  const quick = $derived(QUICK_VARIABLES.filter((n) => variables.some((v) => v.name === n)));
  const pictures = $derived(all.filter((v) => v.group === 'In the text'));
  const mediaFor = $derived(
    services.filter((k) => MEDIA_SERVICES['capture.screenshot']!.includes(k)).map((k) => KIND_NAME[k]).join(', '),
  );

  let search = $state('');
  const found = $derived(all.filter((v) => matches(search, v.name, v.label, v.about, v.group, t(v.group))));
  /** The values most texts use first (unless searching), then each group. */
  const groups = $derived.by(() => {
    const out: { name: string; values: Value[] }[] = [];
    if (!search.trim()) {
      const most = quick.map((n) => all.find((v) => v.name === n)).filter((v): v is Value => !!v);
      if (most.length) out.push({ name: MOST_USED, values: most });
    }
    for (const g of GROUPS) {
      const values = found.filter((v) => v.group === g);
      if (values.length) out.push({ name: g, values });
    }
    return out;
  });
  const showLinks = $derived(matches(search, 'link web address url custom'));
  const showTable = $derived(pictures.length === 2 && matches(search, 'table repro highlight screenshot recording picture'));

  let linkOpen = $state(false);
  let word = $state('');
  let url = $state('https://');
  let style = $state<LinkStyle>('markdown');
  let urlInput = $state<HTMLInputElement>();
  const preview = $derived(makeLink(style, word || 'the word', url));
  const addressOk = $derived(looksLikeAddress(url));

  function put(snippet: string) {
    if (rich) {
      rich.insert(snippet);
      return;
    }
    const r = insertAt(value, area?.selectionStart ?? value.length, area?.selectionEnd ?? value.length, snippet);
    value = r.text;
    queueMicrotask(() => {
      area?.focus();
      area?.setSelectionRange(r.caret, r.caret);
    });
  }
  const variable = (name: string) => put(token(name));

  // Typing { offers the values: the one picked is written as {name}. Esc writes the { itself.
  let picking = $state(false);
  let pq = $state('');
  let pi = $state(0);
  let pickInput = $state<HTMLInputElement>();
  const picks = $derived(all.filter((v) => matches(pq, v.name, v.label, v.about, v.group)).slice(0, 8));
  async function openPicker() {
    picking = true;
    pq = '';
    pi = 0;
    await tick();
    pickInput?.focus();
  }
  function closePicker(write: string | null) {
    picking = false;
    if (write !== null) put(write);
    else if (rich) rich.insert('');
    else area?.focus();
  }
  function onEditorKey(e: KeyboardEvent) {
    if (e.key === '{' && !e.ctrlKey && !e.metaKey && !e.altKey) {
      e.preventDefault();
      void openPicker();
    }
  }
  function onPickKey(e: KeyboardEvent) {
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      e.preventDefault();
      if (picks.length) pi = (pi + (e.key === 'ArrowDown' ? 1 : picks.length - 1)) % picks.length;
    } else if (e.key === 'Enter') {
      e.preventDefault();
      const v = picks[pi];
      closePicker(v ? token(v.name) : '{' + pq);
    } else if (e.key === 'Escape') {
      e.preventDefault();
      closePicker('{' + pq);
    }
  }

  // Names, or the text as the last capture would fill it in
  let show = $state<'names' | 'values'>('names');
  let lastValues = $state<Record<string, string> | null>(null);
  onMount(async () => {
    lastValues = (await (await getApi()).previewValues().catch(() => null))?.values ?? null;
  });
  const filled = $derived(show === 'values' ? fillIn(value, lastValues ?? {}) : []);

  /** Lines of their own after the line the cursor is in. */
  function putLines(block: string) {
    if (rich) {
      rich.insertLines(block);
      return;
    }
    const e = insertBlock(value, area?.selectionEnd ?? value.length, block);
    value = e.text;
    queueMicrotask(() => {
      area?.focus();
      area?.setSelectionRange(e.end, e.end);
    });
  }

  function openLink() {
    // A selected word becomes the link's word.
    const sel = rich ? rich.selected() : area ? value.slice(area.selectionStart, area.selectionEnd) : '';
    if (sel && !sel.includes('\n')) word = sel;
    linkOpen = true;
  }

  function addToAddress(token: string) {
    const el = urlInput;
    const r = insertAt(url, el?.selectionStart ?? url.length, el?.selectionEnd ?? url.length, token);
    url = r.text;
    queueMicrotask(() => {
      el?.focus();
      el?.setSelectionRange(r.caret, r.caret);
    });
  }

  function insertLink() {
    put(makeLink(style, word, url));
    linkOpen = false;
    word = '';
    url = 'https://';
  }
</script>

<div class="wrap">
<div class="auto">
  <div class="editor">
    <div class="bar">
      {#if buttons.length > 0}
        <div class="tools" role="toolbar" aria-label={t('Formatting for {forWhom}', { forWhom })} title={t('Written the way {forWhom} shows it when sent', { forWhom })}>
          {#each buttons as b (b.mark)}
            <button type="button" class={b.mark} aria-label={b.label} title={b.hint} disabled={show === 'values'} onmousedown={(e) => e.preventDefault()} onclick={() => rich?.format(b.mark)}>{b.text}</button>
          {/each}
        </div>
      {/if}
      <button type="button" class="pick" title={t('Put a value in the text (or type {brace})', { brace: '{' })} disabled={show === 'values'} onmousedown={(e) => e.preventDefault()} onclick={openPicker}>{'{ }'} {t('Value')}</button>
      <span class="show" role="radiogroup" aria-label={t('Show')}>
        <button type="button" role="radio" aria-checked={show === 'names'} class:on={show === 'names'} onclick={() => (show = 'names')}>{t('Names')}</button>
        <button type="button" role="radio" aria-checked={show === 'values'} class:on={show === 'values'} onclick={() => (show = 'values')} title={t('As the last capture fills it in')}>{t('Values')}</button>
      </span>
    </div>
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class="box" onkeydowncapture={onEditorKey}>
      {#if show === 'values'}
        <div class="filled" aria-label={t('The text with the last capture\'s values')} role="region">{#each filled as p, i (i)}{#if p.value}<mark class:empty={p.empty}>{p.t}</mark>{:else}{p.t}{/if}{/each}{#if !value}<span class="quiet">{t('Empty')}</span>{/if}</div>
        {#if !lastValues}<p class="quiet help">{t('No capture yet: values show after the first capture.')}</p>{/if}
      {:else if buttons.length > 0}
        <div class="richwrap"><RichBox bind:this={rich} bind:value id="text-automation" {marks} label={t('Text automation')} /></div>
      {:else}
        <textarea rows="8" bind:value bind:this={area} aria-label={t('Text automation')} spellcheck="true"></textarea>
      {/if}
      {#if picking}
        <div class="picker" role="dialog" aria-label={t('Put a value in the text')}>
          <input
            bind:this={pickInput}
            type="search"
            bind:value={pq}
            oninput={() => (pi = 0)}
            onkeydown={onPickKey}
            onblur={() => setTimeout(() => { if (picking) picking = false; }, 150)}
            placeholder={t('A value…')}
            aria-label={t('Find a value')}
          />
          <div class="picks" role="listbox" aria-label={t('Values')}>
            {#each picks as v, i (v.name)}
              <button type="button" role="option" aria-selected={i === pi} class:on={i === pi} onmousedown={(e) => e.preventDefault()} onclick={() => closePicker(token(v.name))}>
                <span>{v.label}</span><code>{token(v.name)}</code>
              </button>
            {:else}
              <p class="quiet note">{t('No value matches.')}</p>
            {/each}
          </div>
          <p class="quiet note">{t('Enter puts it in · Esc writes a {brace}', { brace: '{' })}</p>
        </div>
      {/if}
    </div>

    {#if linkOpen}
      <div class="link" role="group" aria-label={t('Custom link')}>
        <label>
          <span>{t('Word that becomes the link')}</span>
          <input type="text" bind:value={word} placeholder={t('the build')} />
        </label>
        <label>
          <span>{t('Web address')}</span>
          <input type="text" bind:value={url} bind:this={urlInput} placeholder="https://ci.example.com/builds/" />
        </label>
        <div class="live">
          <span class="quiet">{t('Put live data in the address:')}</span>
          {#each quick as n (n)}<button type="button" class="chip" onclick={() => addToAddress(token(n))}>{quickLabel(n)}</button>{/each}
          {#if fileValues.length}
            <select aria-label={t('A value from a file, in the address')} onchange={(e) => { addToAddress(token(e.currentTarget.value)); e.currentTarget.value = ''; }}>
              <option value="">{t('A value from a file…')}</option>
              {#each fileValues as v (v.name)}<option value={v.name}>{v.label}</option>{/each}
            </select>
          {/if}
        </div>
        <label>
          <span>{t('Link style')}</span>
          <select bind:value={style}>
            {#each LINK_STYLES as s (s.value)}<option value={s.value}>{t(s.label)} – {t(s.example)}</option>{/each}
          </select>
        </label>
        <p class="preview"><Tr text={t('Result: {address}')}>{#snippet address()}<code class="selectable">{preview}</code>{/snippet}</Tr></p>
        {#if !addressOk}<p class="warn" role="note">{t('The address should start with https:// or with a value in curly braces.')}</p>{/if}
        <div class="buttons">
          <button type="button" class="primary" onclick={insertLink} disabled={!url.trim() || url.trim() === 'https://'}>{t('Insert link')}</button>
          <button type="button" onclick={() => (linkOpen = false)}>{t('Cancel')}</button>
        </div>
      </div>
    {/if}
    <p class="quiet help">
      <Tr text={t('Filled in for you on every capture; you can still edit it before sharing. Values in {braces} are replaced, and left visibly empty when CargoFrame cannot find them. Type {brace} to pick one.')}>
        {#snippet braces()}<code>{t('{curly braces}')}</code>{/snippet}
        {#snippet brace()}<code>{'{'}</code>{/snippet}
      </Tr>
    </p>
  </div>

  <div class="values" role="region" aria-label={t('Values to put in the text')}>
    <input type="search" class="search" bind:value={search} placeholder={t('Search values…')} aria-label={t('Search values')} />
    <div class="list">
      {#each groups as g (g.name)}
        <div class="group" role="group" aria-label={t(g.name)}>
          <div class="head">{t(g.name)}</div>
          {#each g.values as v (v.name)}
            <button type="button" class="value" title={`${v.about}\n${token(v.name)}`} onmousedown={(e) => e.preventDefault()} onclick={() => variable(v.name)}>
              <span class="label">{v.label}</span>
            </button>
          {/each}
          {#if g.name === 'In the text'}
            {#if showTable}
              <button type="button" class="value" title={t('A table with the recording and the screenshot side by side')} onmousedown={(e) => e.preventDefault()} onclick={() => putLines(t(MEDIA_TABLE))}>
                <span class="label">{t('Repro | Highlight table')}</span>
              </button>
            {/if}
            <p class="quiet note">{t('Shown in the text by {services}, instead of as an attachment at the end.', { services: mediaFor })}</p>
          {/if}
        </div>
      {/each}
      {#if showLinks}
        <div class="group" role="group" aria-label={t('Links')}>
          <div class="head">{t('Links')}</div>
          <button type="button" class="value" onmousedown={(e) => e.preventDefault()} onclick={() => put('https://')}><span class="label">{t('🔗 Link')}</span></button>
          <button type="button" class="value" aria-expanded={linkOpen} onclick={() => (linkOpen ? (linkOpen = false) : openLink())}><span class="label">{t('🔗 Custom link…')}</span></button>
        </div>
      {/if}
      {#if groups.length === 0 && !showLinks}
        <p class="quiet note">{t('No value matches “{search}”.', { search })}</p>
      {/if}
    </div>
  </div>
</div>
</div>

<style>
  /* the text on the left, the values on the right; one above the other when there is no room */
  .wrap { container-type: inline-size; min-width: 0; }
  .auto { display: grid; grid-template-columns: minmax(0, 1fr); gap: 10px; min-width: 0; }
  @container (min-width: 440px) {
    .auto { grid-template-columns: minmax(0, 1fr) minmax(150px, 34%); align-items: start; }
    .list { max-height: 22em; }
  }
  .editor { display: grid; grid-template-columns: minmax(0, 1fr); gap: 8px; min-width: 0; align-content: start; }
  .values {
    display: grid; grid-template-rows: auto minmax(0, 1fr); gap: 6px; min-width: 0;
    border: 1px solid var(--border-strong); border-radius: var(--radius-sm); background: var(--surface-2); padding: 6px;
  }
  .search { width: 100%; font-size: 13px; }
  .list { overflow-y: auto; max-height: 16em; display: grid; gap: 8px; align-content: start; }
  .group { display: grid; gap: 2px; }
  .head { font-size: 11px; font-weight: 600; text-transform: uppercase; letter-spacing: 0.04em; color: var(--quiet); padding: 0 4px; }
  .value {
    display: block; width: 100%; text-align: left; font-size: 13px; padding: 3px 6px; border: none;
    background: none; border-radius: 4px; cursor: pointer; overflow: hidden; text-overflow: ellipsis; white-space: nowrap;
  }
  .value:hover, .value:focus-visible { background: color-mix(in srgb, var(--accent) 12%, transparent); }
  .value[aria-expanded='true'] { background: color-mix(in srgb, var(--accent) 18%, transparent); }
  .note { font-size: 12px; padding: 0 4px; }
  textarea {
    width: 100%; background: var(--surface); border: 1px solid var(--border-strong);
    border-radius: var(--radius-sm); padding: 6px 8px; font: inherit; resize: vertical;
  }
  .chip { padding: 2px 10px; border-radius: 999px; font-size: 13px; }
  .live select { max-width: 100%; min-width: 0; font-size: 13px; text-overflow: ellipsis; }
  .link {
    display: grid; grid-template-columns: minmax(0, 1fr); gap: 8px; padding: 10px; border: 1px solid var(--border-strong);
    border-radius: var(--radius-sm); background: var(--surface-2);
  }
  .link label { display: grid; gap: 3px; }
  .link label span { font-size: 12.5px; font-weight: 600; }
  .link input[type='text'], .link select { width: 100%; }
  .live { display: flex; flex-wrap: wrap; gap: 6px; align-items: center; }
  .preview { font-size: 13px; overflow-wrap: anywhere; }
  .warn { font-size: 12.5px; color: var(--warn-text); }
  .buttons { display: flex; gap: 8px; }
  .help { font-size: 12.5px; }
  .tools { display: flex; flex-wrap: wrap; gap: 4px; }
  .tools button { min-width: 30px; padding: 2px 8px; font-size: 13px; }
  .tools .bold { font-weight: 700; }
  .tools .italic { font-style: italic; }
  .tools .underline { text-decoration: underline; }
  .tools .code { font-family: var(--mono); font-size: 12px; }
  .richwrap { height: 12em; resize: vertical; overflow: hidden; }
  .bar { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
  .pick { font: 12.5px var(--mono); padding: 2px 8px; }
  .show { display: inline-flex; margin-left: auto; border: 1px solid var(--border-strong); border-radius: var(--radius-sm); overflow: hidden; }
  .show button { border: 0; border-radius: 0; padding: 2px 10px; font-size: 12.5px; background: var(--surface); }
  .show button + button { border-left: 1px solid var(--border-strong); }
  .show button.on { background: var(--accent); color: var(--on-accent); font-weight: 600; }
  .box { position: relative; min-width: 0; }
  .filled { min-height: 8em; max-height: 16em; overflow: auto; white-space: pre-wrap; overflow-wrap: anywhere; padding: 6px 8px; border: 1px solid var(--border-strong); border-radius: var(--radius-sm); background: var(--surface-2); font-size: 13px; }
  .filled mark { background: color-mix(in srgb, var(--accent) 18%, transparent); color: inherit; border-radius: 3px; padding: 0 2px; }
  .filled mark.empty { background: none; color: var(--quiet); border: 1px dashed var(--border-strong); }
  .picker { position: absolute; z-index: 5; top: 4px; left: 4px; width: min(320px, calc(100% - 8px)); display: grid; gap: 4px; padding: 6px; background: var(--surface); border: 1px solid var(--border-strong); border-radius: var(--radius-sm); box-shadow: 0 6px 18px rgb(0 0 0 / 0.16); }
  .picker input { width: 100%; font-size: 13px; }
  .picks { display: grid; gap: 1px; max-height: 14em; overflow-y: auto; }
  .picks button { display: flex; justify-content: space-between; gap: 8px; text-align: left; border: 0; background: none; padding: 3px 6px; font-size: 13px; border-radius: 4px; }
  .picks button span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .picks button code { flex: none; background: none; padding: 0; color: var(--quiet); }
  .picks button.on { background: color-mix(in srgb, var(--accent) 16%, transparent); }
  code { font: 12.5px var(--mono); background: var(--surface); padding: 1px 6px; border-radius: 5px; }
</style>

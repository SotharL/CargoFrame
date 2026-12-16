<script lang="ts">
  import { t, tn } from '../../lib/i18n/index.svelte';
  import Chip from '../../lib/components/Chip.svelte';
  import Combobox from '../../lib/components/Combobox.svelte';
  import type { Block, DropdownOption, DropdownState } from '../../lib/types';
  import { getApi } from '../../lib/ipc';
  import { FRESH, isFresh, remember, type Recent } from '../../lib/recent';
  import FreshName from './FreshName.svelte';
  import type { DeeperPick } from '../values';
  import DeeperStep from './DeeperStep.svelte';
  import {
    ALL, NO_CATEGORY, categoriesIn, comboOptions, hasLevels, narrow, needsCategoryStep, recentIn, scope, serversOf,
  } from './cascade';

  /** From this many choices on, the list can be searched instead of scrolled. */
  const SEARCH_FROM = 8;

  type DropdownBlock = Extract<Block, { type: 'dropdown' }>;
  let {
    block,
    info,
    value = $bindable(null),
    recent = [],
    narrowText = '',
    sessionId = 0,
    layoutId = null,
    deeper = $bindable([]),
    given,
    similar = '',
  }: {
    block: DropdownBlock;
    info: DropdownState;
    value: string | null;
    /** The choices used before in this block, newest first. */
    recent?: Recent[];
    /** The words of the text block that narrows this list (a thread named like the title). */
    narrowText?: string;
    /** For a block that goes deeper: the capture and layout its steps are asked for and kept under. */
    sessionId?: number;
    layoutId?: string | null;
    /** The steps after the first choice (a thread inside the channel; an issue type, then a
     *  parent); only used when the block goes deeper. */
    deeper?: DeeperPick[];
    /** For a list that comes after another choice (#82): that choice, which a search keeps. */
    given?: string;
    /** What narrows the list now (`@labels=crash`): what it finds is listed first. */
    similar?: string;
  } = $props();
  /** A step not chosen yet. */
  const NO_STEP: DeeperPick = { value: '', label: '' };
  /** A new choice in step `i` starts the steps after it over: they list what is inside it (#145). */
  function pickStep(i: number, p: DeeperPick) {
    const changed = (deeper[i]?.value ?? '') !== p.value;
    deeper = Array.from(block.deeper!, (_, j) => (j === i ? p : j > i && changed ? NO_STEP : (deeper[j] ?? NO_STEP)));
  }
  const id = $derived(`dd-${block.id}`);
  // It may be left empty, its entry for that first, as the backend says: the list may (Jira's
  // parents: "No parent", #140) or the layout makes the block optional ("None").
  const optional = $derived(info.none != null);
  // Chats have their own order (pinned, recent): the memory is for lists a service sends.
  const remembers = $derived(block.remember !== false && block.source.type === 'web_api');

  // A list the service searches (people, teams) is asked for again as the person types: what it
  // found replaces the list, and the choice made stays listed while other names are searched.
  const SEARCH_WAIT = 250;
  let found = $state<DropdownOption[] | null>(null);
  let searching = $state(false);
  let typed = $state('');
  let seen = new Map<string, DropdownOption>();
  let timer: ReturnType<typeof setTimeout> | undefined;
  let asked = 0;
  function search(q: string) {
    typed = q.trim();
    clearTimeout(timer);
    if (!typed) {
      // a question already asked is answered for nothing: the whole list is back
      asked++;
      found = null;
      searching = false;
      return;
    }
    searching = true;
    timer = setTimeout(() => {
      const n = ++asked;
      void getApi()
        .then((api) => api.fetchOptions(sessionId, block.id, undefined, typed, given))
        .then((r) => { if (n === asked) found = r; })
        .catch(() => { if (n === asked) found = []; })
        .finally(() => { if (n === asked) searching = false; });
    }, SEARCH_WAIT);
  }
  $effect(() => () => clearTimeout(timer));

  // Similar open tickets: asked again a moment after the labels or components change.
  let alike = $state<DropdownOption[]>([]);
  let alikeAsked = 0;
  $effect(() => {
    const q = similar;
    const g = given;
    if (!q || info.status !== 'ready') {
      alike = [];
      return;
    }
    const n = ++alikeAsked;
    const wait = setTimeout(() => {
      void getApi()
        .then((api) => api.fetchOptions(sessionId, block.id, undefined, q, g))
        .then((r) => { if (n === alikeAsked) alike = r; })
        .catch(() => { if (n === alikeAsked) alike = []; });
    }, 400);
    return () => clearTimeout(wait);
  });
  const listed = $derived.by<DropdownOption[]>(() => {
    const recentTitle = t('Recent');
    const base =
      found ??
      (alike.length
        ? [...alike, ...info.options.filter((o) => !alike.some((a) => a.value === o.value)).map((o) => ({ ...o, group: o.group ?? recentTitle }))]
        : info.options);
    for (const o of base) seen.set(o.value, o);
    const picked = value ? seen.get(value) : undefined;
    return picked && !base.some((o) => o.value === picked.value) ? [picked, ...base] : base;
  });

  let showAll = $state(false);
  // A block that goes deeper narrows its last step by the title (a post named like it), not the first.
  const narrowed = $derived(
    showAll || block.deeper?.length || info.search ? { options: listed, applied: false, matched: true } : narrow(listed, narrowText),
  );
  const options = $derived(narrowed.options);

  // Server and category: followed from the choice made, until the person changes them.
  let pickedServer = $state<string | null>(null);
  let pickedCategory = $state<string | null>(null);
  const levels = $derived(hasLevels(options));
  const servers = $derived(serversOf(options));
  const current = $derived(options.find((o) => o.value === value));
  const server = $derived(
    !levels ? null : servers.includes(pickedServer ?? '') ? pickedServer : (current?.server ?? servers[0] ?? null),
  );
  const category = $derived(pickedCategory ?? ALL);
  const showServer = $derived(servers.length > 1);
  const categories = $derived(categoriesIn(options, server));
  const showCategory = $derived(levels && needsCategoryStep(options, server));
  const inScope = $derived(scope(options, server, showCategory ? category : ALL));

  const recentHere = $derived(remembers ? recentIn(options, recent) : []);
  const choices = $derived([
    ...(optional ? [{ value: '', label: info.none!, group: null }] : []),
    ...comboOptions(inScope, recentHere, levels),
  ]);
  const elsewhere = $derived(
    levels
      ? comboOptions(options.filter((o) => !inScope.includes(o)), [], true)
      : [],
  );

  const searchable = $derived(info.status === 'ready' && options.length > SEARCH_FROM);
  const asCombo = $derived(
    info.status === 'ready' && (info.search || levels || searchable || optional || recentHere.length > 0),
  );
  const empty = $derived(info.status === 'ready' && info.options.length === 0);
  const groups = $derived.by(() => {
    const out: { name: string | null; options: DropdownState['options'] }[] = [];
    for (const o of options) {
      const last = out[out.length - 1];
      if (last && last.name === o.group) last.options.push(o);
      else out.push({ name: o.group, options: [o] });
    }
    return out;
  });

  // What is shown above the choice (server, category) stays where the person put it. It only
  // moves when the choice is made from somewhere else: a search or a recent choice that lies
  // outside the server or the category being shown.
  /** A choice the person makes is kept at once, so the next capture starts on it even when this
   *  one is never sent (#82: the project). Lists that start on their first option keep nothing. */
  function keep(next: string | null) {
    if (!remembers || !next) return;
    const label = (found ?? info.options).find((o) => o.value === next)?.label ?? seen.get(next)?.label;
    if (label) remember(layoutId, block.id, { value: next, label });
  }
  function choose(next: string) {
    value = next === '' && !optional ? value : next;
    keep(value);
    const to = options.find((o) => o.value === next);
    if (!levels || !to?.server) return;
    if (to.server !== server) {
      pickedServer = to.server;
      pickedCategory = ALL;
    } else if (category !== ALL && !scope(options, server, category).some((o) => o.value === next)) {
      pickedCategory = to.category ?? NO_CATEGORY;
    }
  }
  function pickServer(s: string) {
    pickedServer = s;
    pickedCategory = ALL;
    value = optional ? value : (scope(options, s, ALL)[0]?.value ?? null);
  }
  function pickCategory(c: string) {
    pickedCategory = c;
    const within = scope(options, server, c);
    if (!within.some((o) => o.value === value)) value = optional ? value : (within[0]?.value ?? null);
  }
  const categoryLabel = (c: string) => (c === NO_CATEGORY ? t('No category') : c);
</script>

<!-- A path's steps sit side by side on one line, as far as the block is wide enough, or each under
     the one before when the layout stacks them (#145) -->
<div class="dd" class:across={!!block.deeper?.length && !block.stacked}>
  <div class="first">
  <!-- the title names the box without opening it: only the box itself does (#151) -->
  <span id="{id}-label" class="title one-line" title={block.title}>{block.title}</span>
  {#if asCombo}
    <div class="row" data-content>
      {#if showServer}
        <select class="step" aria-label={t('Server')} value={server ?? ''} onchange={(e) => pickServer(e.currentTarget.value)}>
          {#each servers as s (s)}<option value={s}>{s}</option>{/each}
        </select>
      {/if}
      {#if showCategory}
        <select class="step" aria-label={t('Category')} value={category} onchange={(e) => pickCategory(e.currentTarget.value)}>
          <option value={ALL}>{t('All categories')}</option>
          {#each categories as c (c)}<option value={c}>{c}</option>{/each}
          {#if scope(options, server, ALL).some((o) => !o.category)}<option value={NO_CATEGORY}>{categoryLabel(NO_CATEGORY)}</option>{/if}
        </select>
      {/if}
      <Combobox
        {id}
        labelledby="{id}-label"
        options={choices}
        also={elsewhere}
        value={isFresh(value) ? FRESH : (value ?? '')}
        free={info.free === true}
        onchange={choose}
        remote={info.search && typed !== ''}
        onquery={info.search ? search : undefined}
        placeholder={info.search ? t('Type a name to search') : tn('Search {n} choice…', 'Search {n} choices…', options.length)}
        emptyText={searching ? t('Searching…') : empty && !info.search ? t('Nothing to choose from') : t('Nothing matches')}
      />
    </div>
  {:else}
    <select {id} aria-labelledby="{id}-label" bind:value disabled={info.status !== 'ready'} data-content onchange={() => keep(value)}>
      {#if info.status === 'loading'}
        <option value={null}>{t('Loading…')}</option>
      {:else if info.status === 'waiting'}
        <option value={null}>{info.message}</option>
      {:else if info.status === 'needs_connection'}
        <option value={null}>{t('Not connected')}</option>
      {:else}
        {#each groups as g, i (i)}
          {#if g.name}
            <optgroup label={g.name}>
              {#each g.options as o (o.value)}<option value={o.value}>{o.label}</option>{/each}
            </optgroup>
          {:else}
            {#each g.options as o (o.value)}<option value={o.value}>{o.label}</option>{/each}
          {/if}
        {/each}
      {/if}
    </select>
  {/if}
  {#if isFresh(value)}<FreshName bind:value={() => value ?? '', (v) => { value = v; }} />{/if}
  </div>
  {#if block.deeper?.length && info.status === 'ready' && value}
    <!-- each step once the one before has a choice; a step left empty ends the path -->
    {#each block.deeper as _, i (i)}
      {#if i === 0 || deeper[i - 1]?.value.trim()}
        <DeeperStep
          {sessionId}
          blockId={block.id}
          {layoutId}
          index={i}
          path={[value, ...deeper.slice(0, i).map((p) => p.value.trim())].join('/')}
          step={info.steps?.[i]}
          {remembers}
          bind:pick={() => deeper[i] ?? NO_STEP, (p) => pickStep(i, p)}
          narrowText={i === block.deeper.length - 1 ? narrowText : ''}
        />
      {/if}
    {/each}
  {:else if narrowText.trim() && !showAll && info.status === 'ready' && info.options.length > 0}
    <p class="quiet note">
      {#if narrowed.applied}
        {t('Showing the {n} with “{text}” in the name.', { n: options.length, text: narrowText.trim() })}
        <button type="button" class="link" onclick={() => (showAll = true)}>{t('Show all')}</button>
      {:else if !narrowed.matched}
        {t('None has “{text}” in the name, so all are shown.', { text: narrowText.trim() })}
      {/if}
    </p>
  {/if}
  {#if info.status === 'needs_connection'}
    <div class="whole"><Chip kind="err" label={info.message ?? t('Not connected')} /></div>
  {:else if empty && !optional && !info.search}
    <div class="whole"><Chip kind="warn" label={t('Nothing to post in yet. Save locally keeps it on this computer.')} /></div>
  {/if}
</div>

<style>
  .dd { display: grid; gap: 4px; align-content: start; }
  .first { display: grid; gap: 4px; min-width: 0; align-content: start; }
  /* side by side: as many as fit, each at least a readable width; a narrow block wraps them */
  .dd.across { grid-template-columns: repeat(auto-fit, minmax(150px, 1fr)); gap: 4px 8px; }
  .whole { grid-column: 1 / -1; min-width: 0; }
  /* a sentence (nothing to post in yet) wraps inside a narrow block instead of running into the next one */
  .whole :global(.chip) { white-space: normal; max-width: 100%; border-radius: 10px; }
  .title { font-weight: 600; font-size: 13px; }
  select { width: 100%; }
  .row { display: flex; gap: 6px; align-items: center; min-width: 0; }
  .row > :global(.combo) { flex: 1 1 0; min-width: 90px; }
  .step { flex: 0 1 34%; min-width: 0; width: auto; text-overflow: ellipsis; }
  .note { margin: 0; font-size: 12px; }
  .link { border: 0; background: none; padding: 0; color: var(--accent-text); text-decoration: underline; cursor: pointer; font: inherit; }
  /* Room at its end for the dots of the sharing buttons (App sets --corner). */
  /* room at the end of the first line for the dots of the sharing buttons (App sets --corner) */
  .dd:not(.across) > .first > .title { padding-right: var(--corner, 0px); }
  .dd.across { padding-right: var(--corner, 0px); }
</style>

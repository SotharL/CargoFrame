<script lang="ts">
  import { t } from '../../lib/i18n/index.svelte';
  // A step of a path after the first choice: what is inside the choices before it (the threads
  // of a channel; a project's issue types, then the parents of the issue type, #136). A step that
  // may be left empty has its "nothing" entry first ("New message or post", "No parent"); the
  // list can be long, so it is searched, narrowed by the title being typed, and where the service
  // allows it a link or a key can be pasted for one that is not listed.
  import Combobox from '../../lib/components/Combobox.svelte';
  import { getApi } from '../../lib/ipc';
  import { FRESH, isFresh, recentChoices, deeperKey, type Recent } from '../../lib/recent';
  import FreshName from './FreshName.svelte';
  import type { ComboOption, DropdownOption, StepView } from '../../lib/types';
  import type { DeeperPick } from '../values';
  import { comboOptions, narrow, recentIn } from './cascade';

  /** A Discord channel's threads: what a block saved before 0.9.3 goes on to. */
  const THREADS: StepView = { label: t('Thread or post'), none: t('New message or post'), free: true };

  let {
    sessionId,
    blockId,
    layoutId = null,
    path,
    index = 0,
    step = THREADS,
    remembers = true,
    pick = $bindable({ value: '', label: '' }),
    narrowText = '',
  }: {
    sessionId: number;
    blockId: string;
    layoutId?: string | null;
    /** The choices before, between `/` (a channel; a project and an issue type): the list is the
     *  one inside them. */
    path: string;
    /** Which step it is, from 0: tells the steps of one block apart. */
    index?: number;
    step?: StepView;
    /** Start on the choice used last after the same choices. */
    remembers?: boolean;
    pick?: DeeperPick;
    /** The words of the text block that narrows the list (a post named like the title). */
    narrowText?: string;
  } = $props();

  const NONE = '';
  const noneLabel = $derived(step.none ?? '');

  let status = $state<'loading' | 'ready' | 'failed'>('loading');
  let failure = $state('');
  let listed = $state<DropdownOption[]>([]);
  let showAll = $state(false);
  let asked = '';

  const recent = $derived<Recent[]>(recentChoices(layoutId, deeperKey(blockId, path)));
  const narrowed = $derived(showAll ? { options: listed, applied: false, matched: true } : narrow(listed, narrowText));
  // as a dropdown of its own lists them: its entry for nothing, the recent ones (a link pasted
  // before too, which no list holds), then the rest under their groups
  const choices = $derived.by<ComboOption[]>(() => {
    const pasted = recent.filter((r) => !listed.some((o) => o.value === r.value)).map((r) => ({ ...r, group: null }));
    return [
      ...(step.none !== null ? [{ value: NONE, label: noneLabel, group: null }] : []),
      ...comboOptions(narrowed.options, [...pasted, ...recentIn(narrowed.options, recent)], false),
    ];
  });
  const labelOf = (value: string) => choices.find((c) => c.value === value)?.label ?? value;
  const nothing = () => ({ value: NONE, label: step.none ?? '' });

  // New choices before (a channel, a project just chosen) start over: their own list, and the
  // choice used last after them. A step that must be chosen starts on the first one listed.
  $effect(() => {
    const now = path;
    if (asked === now) return;
    asked = now;
    status = 'loading';
    failure = '';
    listed = [];
    showAll = false;
    const last = remembers ? recentChoices(layoutId, deeperKey(blockId, now))[0] : undefined;
    pick = last ? { value: last.value, label: last.label } : nothing();
    void getApi()
      .then((api) => api.fetchOptions(sessionId, blockId, now))
      .then((options) => {
        if (asked !== now) return;
        listed = options;
        status = 'ready';
        const first = options[0];
        if (step.none === null && !pick.value && first) pick = { value: first.value, label: first.label };
      })
      .catch((e: unknown) => {
        if (asked !== now) return;
        // not being able to list is not a dead end: it can still be left empty, or pasted
        failure = e && typeof e === 'object' && 'message' in e ? String((e as { message: unknown }).message) : String(e);
        status = 'failed';
      });
  });

  // A link, a long id or an issue key pasted for one that is not listed is a choice too; half a
  // word is not.
  const isPasted = (v: string) => /^https?:\/\//i.test(v.trim()) || /^\d{15,25}$/.test(v.trim()) || /^[A-Za-z][A-Za-z0-9_]*-\d+$/.test(v.trim());
  const stray = $derived(
    pick.value !== NONE && !isFresh(pick.value) && !choices.some((c) => c.value === pick.value) && !(step.free && isPasted(pick.value)),
  );
  const empty = $derived(status === 'ready' && listed.length === 0 && recent.length === 0);
  const placeholder = $derived(
    status === 'loading'
      ? t('Loading…')
      : step.free
        ? listed.length > 8
          ? t('Search {n}, or paste a link or key…', { n: listed.length })
          : t('Pick one, or paste a link or key')
        : listed.length > 8
          ? t('Search {n}…', { n: listed.length })
          : t('Pick one'),
  );

  function change(value: string) {
    pick = { value, label: value === NONE ? noneLabel : labelOf(value) };
  }
</script>

<div class="deeper">
  <span id="deeper-{blockId}-{index}-label" class="title">{step.label}</span>
  <Combobox
    id="deeper-{blockId}-{index}"
    labelledby="deeper-{blockId}-{index}-label"
    options={choices}
    value={isFresh(pick.value) ? FRESH : pick.value}
    free={step.free}
    disabled={status === 'loading'}
    {placeholder}
    onchange={change}
    emptyText={step.free ? t('Nothing matches: paste a link or key to use one that is not listed') : t('Nothing matches')}
  />
  {#if isFresh(pick.value)}
    <FreshName bind:value={() => pick.value, (v) => (pick = { value: v, label: pick.label })} />
  {/if}
  {#if narrowText.trim() && !showAll && listed.length > 0}
    <p class="quiet note">
      {#if narrowed.applied}
        {t('Showing the {n} with “{text}” in the name.', { n: narrowed.options.length, text: narrowText.trim() })}
        <button type="button" class="link" onclick={() => (showAll = true)}>{t('Show all')}</button>
      {:else if !narrowed.matched}
        {t('None has “{text}” in the name, so all are shown.', { text: narrowText.trim() })}
      {/if}
    </p>
  {/if}
  {#if stray}
    <p class="quiet note" role="note">
      {step.free
        ? t('“{text}” is not in the list, nor a link or a key: pick one, or paste a link or key.', { text: pick.value.trim() })
        : t('“{text}” is not in the list: pick one.', { text: pick.value.trim() })}
    </p>
  {/if}
  {#if status === 'failed'}
    <p class="quiet note" role="note">{failure}</p>
  {:else if empty}
    <p class="quiet note">
      {step.free && step.none !== null
        ? t('Nothing is listed for “{step}”. Paste a link or key to use one, or keep “{none}”.', { step: step.label, none: noneLabel })
        : step.free
          ? t('Nothing is listed for “{step}”. Paste a link or key to use one.', { step: step.label })
          : t('Nothing is listed for “{step}”.', { step: step.label })}
    </p>
  {/if}
</div>

<style>
  .deeper { display: grid; gap: 4px; align-content: start; min-width: 0; }
  .title { font-weight: 600; font-size: 13px; }
  .note { margin: 0; font-size: 12px; }
  .link { border: 0; background: none; padding: 0; color: var(--accent-text); text-decoration: underline; cursor: pointer; font: inherit; }
</style>

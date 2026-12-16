<script lang="ts">
  import { isTyping } from '../../lib/keys';
  import Managed from '../../lib/components/Managed.svelte';
  import { t } from '../../lib/i18n/index.svelte';
  import { onDestroy, onMount, untrack } from 'svelte';
  import { createHistory, type History } from '../../lib/history.svelte';
  import Chip from '../../lib/components/Chip.svelte';
  import Icon from '../../lib/components/Icon.svelte';
  import Toggle from '../../lib/components/Toggle.svelte';
  import { createItems } from '../../lib/items.svelte';
  import { getApi } from '../../lib/ipc';
  import type { Block, ConnectionView, InfoType, IssueView, Layout, LayoutTemplate, Reach, Rule, Trigger, VariableInfo } from '../../lib/types';
  import { isDestination, mainButton } from '../../lib/destinations';
  import Canvas from '../layout/Canvas.svelte';
  import Properties from '../layout/Properties.svelte';
  import { canPlace, columnsOf, isLocked, moveTo, removeBlock, resizeTo, tidy } from '../layout/model';
  import { offersFor, type TemplateOffer } from '../layout/templates';
  import { otherProgramCall } from '../layout/otherPrograms';
  import { go, route } from '../route.svelte';

  const layouts = createItems<Layout>('layout');
  const triggers = createItems<Trigger>('trigger');
  const rules = createItems<Rule>('rule');
  const infos = createItems<InfoType>('infotype');

  let variables = $state<VariableInfo[]>([]);
  let currentId = $state<string | null>(null);
  let draft = $state<Layout | null>(null);
  let connections = $state<ConnectionView[]>([]);
  let saved = $state('');
  let selected = $state<string | null>(null);
  let issues = $state<IssueView[]>([]);
  /** What each sharing button of the layout sends, worked out by the code that does the sharing. */
  let reach = $state<Record<string, Reach>>({});
  let message = $state<{ kind: 'ok' | 'err'; text: string } | null>(null);
  /** How other programs fill this layout, opened by the gear; closed by it, or on another layout (#172). */
  let showOthers = $state(false);
  let confirmingDelete = $state(false);
  let busy = $state(false);
  let templates = $state<LayoutTemplate[]>([]);
  let picking = $state(false);
  /** Set while the builder shows a template that has not been saved: saving makes a copy. */
  let fromTemplate = $state<{ name: string } | null>(null);

  const dirty = $derived(draft !== null && JSON.stringify(tidy($state.snapshot(draft))) !== saved);
  /** Each layout's changes this session, for Ctrl+Z; a template's until it is saved. */
  const histories = new Map<string, History>();
  let history = $state<History | null>(null);
  /** The autosave's last failure (a layout with no name), shown until a save goes through. */
  let saveError = $state('');
  /** The layout open is the organisation's (its managed folder): saved only as a copy. */
  const managedLayout = $derived(!!currentId && layouts.items.some((l) => l.id === currentId && l.managed));
  const usedBy = $derived(currentId ? triggers.items.filter((t) => t.item.layout_id === currentId) : []);
  const block = $derived(draft?.blocks.find((b) => b.id === selected) ?? null);
  const groups = $derived(offersFor(templates, connections));

  onMount(async () => {
    await Promise.all([layouts.reload(), triggers.reload(), rules.reload(), infos.reload()]);
    variables = await (await getApi()).listVariables();
    connections = (await (await getApi()).listConnections().catch(() => null))?.items ?? [];
    templates = await (await getApi()).listLayoutTemplates().catch(() => []);
    if (route.arg && layouts.find(route.arg)) open(route.arg);
    else if (layouts.items.length === 1) open(layouts.items[0]!.id);
  });

  // Follow "Edit layout" requests that arrive while this page is already open.
  $effect(() => {
    const target = route.arg;
    untrack(() => {
      if (target && target !== currentId && layouts.find(target)) open(target);
    });
  });

  function open(id: string) {
    const l = layouts.find(id);
    if (!l) return;
    flush();
    showOthers = false;
    currentId = id;
    fromTemplate = null;
    // every key the editor changes is there from the start, so a change to it is seen
    draft = { accepts_input: false, ...structuredClone($state.snapshot(l)) };
    draft.id = id;
    saved = JSON.stringify(tidy(draft));
    history = histories.get(id) ?? histories.set(id, createHistory(saved)).get(id)!;
    history.record(saved);
    selected = null;
    message = null;
    saveError = '';
    confirmingDelete = false;
  }

  async function create() {
    const name = t('New layout');
    const api = await getApi();
    const id = await api.newItemId('layout', name);
    const fresh: Layout = { id, name, blocks: [] };
    try {
      await api.saveItem('layout', id, fresh);
      await layouts.reload();
      open(id);
    } catch (e) {
      message = { kind: 'err', text: String(e) };
    }
  }

  /** Show a template in the builder. Nothing is written until the person saves a copy. */
  async function useTemplate(offer: TemplateOffer) {
    flush();
    message = null;
    showOthers = false;
    try {
      const layout = await (await getApi()).layoutFromTemplate(offer.key, offer.connectionId);
      currentId = null;
      draft = { accepts_input: false, ...structuredClone(layout) };
      fromTemplate = { name: layout.name };
      saved = JSON.stringify(tidy($state.snapshot(draft)));
      history = createHistory(saved);
      selected = null;
      confirmingDelete = false;
      picking = false;
    } catch (e) {
      message = { kind: 'err', text: String(e) };
    }
  }

  /** Write the layout in the builder as a new file, leaving any existing one as it was saved. */
  async function saveAsNew(name: string, auto = false) {
    if (!draft) return;
    busy = true;
    const was = draft;
    message = null;
    try {
      const api = await getApi();
      const out = tidy($state.snapshot(draft));
      out.name = name;
      const id = await api.newItemId('layout', name);
      out.id = id;
      await api.saveItem('layout', id, out);
      await layouts.reload();
      // saved on the way out (another layout, another page): stay where the person went
      if (destroyed || draft !== was) {
        busy = false;
        return;
      }
      go('layouts', id);
      if (auto) {
        // a template changed becomes the person's own where they are: the same draft, with what
        // was typed while it saved, the same block picked, the same Ctrl+Z
        currentId = id;
        fromTemplate = null;
        draft.id = id;
        if (!draft.name.trim()) draft.name = name;
        saved = JSON.stringify(out);
        if (history) {
          // the same state under its new id: not a step of its own
          history.rebase(saved);
          histories.set(id, history);
        }
        settle();
      } else open(id);
      // the layout opened under its new name says it; nothing more to read (#171)
      message = null;
    } catch (e) {
      message = { kind: 'err', text: String(e) };
    }
    busy = false;
  }

  async function save() {
    if (!draft) return;
    // A template is never changed: saving it makes a layout of the person's own.
    if (fromTemplate) return saveAsNew(draft.name.trim() || fromTemplate.name);
    await write();
  }

  /** Write the layout open as it is, if it changed: every change is saved, with no button. The
   *  organisation's layout is only ever saved as a copy. Saves run one after the other. */
  let writing: Promise<void> = Promise.resolve();
  function write(): Promise<void> {
    if (!draft || !currentId || fromTemplate || managedLayout) return writing;
    const id = currentId;
    const out = tidy($state.snapshot(draft));
    const json = JSON.stringify(out);
    if (json === saved) return writing;
    writing = writing.then(async () => {
      // the save before may have written this very state already
      if (currentId === id && json === saved) return;
      if (!out.name.trim()) {
        saveError = t('Give the layout a name: it is saved once it has one');
        return;
      }
      try {
        await (await getApi()).saveItem('layout', id, out);
        if (currentId === id) saved = json;
        saveError = '';
        await layouts.reload();
      } catch (e) {
        saveError = String(e);
      }
    });
    return writing;
  }

  /** After a pause in the changes: one step for Ctrl+Z, and saved. A template that is changed is
   *  saved as the person's own layout. */
  function settle() {
    clearTimeout(settling);
    if (!draft || !history) return;
    const json = JSON.stringify(tidy($state.snapshot(draft)));
    history.record(json);
    if (fromTemplate) {
      if (json !== saved && !busy) void saveAsNew(draft.name.trim() || fromTemplate.name, true);
    } else void write();
  }
  /** Leaving the layout in any way (another layout, another page, the window): save it now. */
  function flush() {
    if (draft && history) settle();
  }
  let settling: ReturnType<typeof setTimeout> | undefined;
  $effect(() => {
    if (!draft) return;
    void JSON.stringify($state.snapshot(draft));
    clearTimeout(settling);
    settling = setTimeout(settle, 600);
  });
  let destroyed = false;
  onDestroy(() => {
    flush();
    destroyed = true;
  });

  /** Go back to the state before (or forward again), keeping the block picked if it is there. */
  function step(back: boolean) {
    if (!draft || !history) return;
    settle();
    const json = back ? history.undo() : history.redo();
    if (json === null) return;
    const next = JSON.parse(json) as Layout;
    draft = { accepts_input: false, ...next, id: draft.id };
    if (selected && !draft.blocks.some((b) => b.id === selected)) selected = null;
    confirmingDelete = false;
    if (!fromTemplate) void write();
  }

  const saveAsCopy = () => saveAsNew(t('{name} (copy)', { name: draft?.name.trim() || t('Layout') }));

  function discardTemplate() {
    fromTemplate = null;
    draft = null;
    saved = '';
    issues = [];
    reach = {};
  }

  async function remove() {
    if (!currentId) return;
    await layouts.remove(currentId);
    currentId = null;
    draft = null;
    confirmingDelete = false;
    go('layouts');
  }

  function setRect(rect: { x: number; y: number; w: number; h: number }): boolean {
    if (!draft || !block) return false;
    const cols = columnsOf(draft);
    if (!canPlace(draft.blocks, rect, block.id, cols)) return false;
    const moved = moveTo(draft.blocks, block.id, rect.x, rect.y, cols);
    const sized = moved && resizeTo(moved, block.id, rect.w, rect.h, cols);
    if (!sized) return false;
    draft.blocks = sized;
    return true;
  }

  function removeSelected() {
    // a block of a locked tab stays: the tab is unlocked first
    if (!draft || !selected || isLocked(draft.blocks, selected)) return;
    draft.blocks = removeBlock(draft.blocks, selected);
    selected = null;
  }

  /** A problem of another place of a button (#134) is the button's, named with the place. */
  function onTheButton(i: IssueView, blocks: Block[]): IssueView {
    if (!i.block_id || !isDestination(i.block_id)) return i;
    const id = mainButton(i.block_id);
    const n = Number(i.block_id.slice(id.length + 1));
    const button = blocks.find((b) => b.id === id);
    const c = button?.type === 'sharing_button' ? connections.find((x) => x.id === button.also?.[n - 1]?.connection_id) : undefined;
    return { ...i, block_id: id, message: `${c?.name ?? t('Place {n}', { n: n + 1 })}: ${i.message}` };
  }
  // Re-check the layout shortly after each edit; the backend knows about connections and rules.
  let timer: ReturnType<typeof setTimeout> | undefined;
  let checks = 0;
  $effect(() => {
    if (!draft) return;
    const snapshot = $state.snapshot(draft);
    clearTimeout(timer);
    timer = setTimeout(async () => {
      // a slow answer for an older draft never covers the newer one's
      const run = ++checks;
      try {
        const api = await getApi();
        const [found, worked] = await Promise.all([api.validateLayout(snapshot), api.buttonReach(snapshot)]);
        if (run !== checks) return;
        issues = found.map((i) => onTheButton(i, snapshot.blocks));
        reach = worked;
      } catch {
        if (run !== checks) return;
        issues = [];
        reach = {};
      }
    }, 150);
    return () => clearTimeout(timer);
  });

  const counts = $derived({
    error: issues.filter((i) => i.severity === 'error').length,
    warning: issues.filter((i) => i.severity === 'warning').length,
    debug: issues.filter((i) => i.severity === 'debug').length,
  });


  function onKey(e: KeyboardEvent) {
    if (!(e.ctrlKey || e.metaKey) || !draft) return;
    const key = e.key.toLowerCase();
    if (key === 's') {
      e.preventDefault();
      void save();
    } else if ((key === 'z' || key === 'y') && !e.altKey && !isTyping(e)) {
      e.preventDefault();
      step(key === 'z' && !e.shiftKey);
    }
  }
</script>

<svelte:window onkeydown={onKey} onblur={flush} onpagehide={flush} />
<svelte:document onvisibilitychange={() => { if (document.visibilityState === 'hidden') flush(); }} />

<div class="page">
  {#if layouts.failure}<Chip kind="err" label={layouts.failure} />{/if}
  {#each layouts.problems as p (p)}<Chip kind="warn" label={t('Could not read a layout file: {problem}', { problem: p })} />{/each}

  <div class="bar">
    <!-- the tab above already says Layouts: no label of its own (#106) -->
    <label class="pick">
      <select
        value={currentId ?? ''}
        onchange={(e) => { const v = e.currentTarget.value; if (v) { go('layouts', v); open(v); } }}
        aria-label={t('Layout to edit')}
      >
        <option value="" disabled>{layouts.items.length ? t('Choose a layout…') : t('No layouts yet')}</option>
        {#each layouts.items as l (l.id)}<option value={l.id}>{l.item.name}</option>{/each}
      </select>
    </label>
    <button onclick={create}>{t('New layout')}</button>
    <button data-tour="layouts.templates" onclick={() => (picking = !picking)} aria-expanded={picking}>
      {picking ? t('Hide templates') : t('Start from a template')}
    </button>
  </div>

  {#if picking}
    <section class="templates" aria-label={t('Templates')}>
      <p class="quiet">
        {t('Ready-made windows for the connections you have. A template opens here as an unsaved layout: change anything, then save, and your own copy is made. The template itself never changes.')}
      </p>
      {#each groups as g (g.id)}
        <div class="group">
          <h3>
            {g.title}
            <Chip kind={g.state === 'ready' || g.state === 'local' ? 'ok' : 'warn'} label={g.detail} />
          </h3>
          {#each g.offers as o (o.key)}
            <div class="offer">
              <div>
                <strong>{o.name}</strong>
                <p class="quiet small">{o.description}</p>
              </div>
              <button data-tour={`template-${o.key}`} onclick={() => useTemplate(o)} aria-label={o.connectionId ? t('Use {name} for {connection}', { name: o.name, connection: g.title }) : t('Use {name}', { name: o.name })}>{t('Use')}</button>
            </div>
          {/each}
        </div>
      {/each}
      {#if !connections.length}
        <p class="quiet small">
          {t('Add a connection to see the layouts made for it.')}
          <button class="link" onclick={() => go('connections')}>{t('Go to Connections')}</button>
        </p>
      {/if}
    </section>
  {/if}

  {#if layouts.loaded && layouts.items.length === 0 && !draft}
    <div class="empty">
      <h2>{t('No layouts yet')}</h2>
      <p class="quiet">{t('A layout is the window a shortcut opens. Start from a template made for your connections, or from an empty one and add the screenshot, text boxes, files, dropdowns and a sharing button you want.')}</p>
      <div class="buttons">
        <button class="primary" onclick={() => (picking = true)}>{t('Start from a template')}</button>
        <button onclick={create}>{t('Create an empty layout')}</button>
      </div>
    </div>
  {/if}

  {#if draft}
    <div class="titlebar" data-layout={draft.id}>
      <div class="top">
        <input class="name" type="text" bind:value={draft.name} aria-label={t('Layout name')} data-layout-name />
        <div class="actions" data-tour={fromTemplate ? undefined : 'layouts.save'}>
          {#if fromTemplate}
            <Chip kind="dbg" label={t('Not saved yet')} />
            <button class="primary" data-tour="layouts.save" onclick={save} disabled={busy}>{t('Save as my layout')}</button>
            <button onclick={discardTemplate}>{t('Discard')}</button>
          {:else}
            {#if managedLayout}
              <!-- the organisation's layout: a copy of it is the person's own to change -->
              <Managed />
              {#if dirty}<Chip kind="warn" label={t('Changed here only: save it as a copy to keep it')} />{/if}
              <button onclick={saveAsCopy} disabled={busy}>{t('Save as copy')}</button>
            {:else}
              {#if saveError}<Chip kind="err" label={saveError} />{/if}
              <button onclick={saveAsCopy} disabled={busy}>{t('Save as copy')}</button>
              {#if confirmingDelete}
                <button class="danger" onclick={remove}>{t('Delete for good')}</button>
                <button onclick={() => (confirmingDelete = false)}>{t('Keep')}</button>
              {:else}
                <button onclick={() => (confirmingDelete = true)}>{t('Delete')}</button>
              {/if}
            {/if}
          {/if}
        </div>
          {#if fromTemplate}
            <span class="quiet used">
              {t('Template “{name}”: saving makes your own copy, the template stays as it is', { name: fromTemplate.name })}
            </span>
          {:else if usedBy.length}
            <span class="quiet used">{t('Used by {names}', { names: usedBy.map((u) => u.item.name).join(', ') })}</span>
          {:else}
            <span class="quiet used">{t('Not used by any shortcut yet')}</span>
          {/if}
        <button
          class="icon gear"
          class:on={draft.accepts_input === true}
          aria-label={t('Other programs')}
          title={draft.accepts_input ? t('Other programs: can fill this layout') : t('Other programs')}
          aria-expanded={showOthers}
          onclick={() => (showOthers = !showOthers)}
        ><Icon name="gear" size={16} /></button>
      </div>
      <div class="chips">
        {#if counts.error}<Chip kind="err" label={t('{n} to fix', { n: counts.error })} />{/if}
        {#if counts.warning}<Chip kind="warn" label={t('{n} to check', { n: counts.warning })} />{/if}
        {#if counts.debug}<Chip kind="dbg" label={t('{n} unknown', { n: counts.debug })} />{/if}
      </div>
    </div>
    {#if message}<Chip kind={message.kind} label={message.text} />{/if}
    {#if showOthers}
      <section class="others" aria-label={t('Other programs')}>
        <Toggle
          label={t('Other programs can fill this layout')}
          bind:checked={() => draft?.accepts_input === true, (on) => { if (draft) draft.accepts_input = on; }}
        />
        <p class="quiet">
          {t('A program on this computer can then open the window with values in its text boxes, dropdowns and tags, and files in its first Files block; a layout that records starts recording. Nothing is sent until you press a button.')}
        </p>
        {#if draft.accepts_input}
          {@const call = otherProgramCall(draft.blocks, usedBy.map((u) => u.id))}
          <code class="example selectable">{call.command}</code>
          <table class="args">
            <tbody>
              {#each call.args as a (a.arg)}<tr><td><code class="selectable">{a.arg}</code></td><td class="quiet">{a.about}</td></tr>{/each}
            </tbody>
          </table>
        {/if}
      </section>
    {/if}

    <div class="workspace">
      <Canvas bind:blocks={draft.blocks} bind:selected bind:columns={draft.columns} {issues} {reach} {connections} {history} onstep={step} />
      <aside class="side" aria-label={t('Block settings')}>
        {#if block}
          {#key block.id}
            <Properties
              {block}
              blocks={draft.blocks}
              rules={rules.items}
              infoTypes={infos.items}
              layoutId={draft.id ?? null}
              columns={columnsOf(draft)}
              onfills={() => void infos.reload()}
              {connections}
              {variables}
              {issues}
              {reach}
              onrect={setRect}
              onremove={removeSelected}
              onblocks={(next) => { if (draft) draft.blocks = next; }}
            />
          {/key}
        {:else}
          <div class="hint">
            <h2>{t('Nothing selected')}</h2>
            <p class="quiet">{t('Add blocks from the strip above the grid, drag them where you want them, and drag the corner to resize. Select a block to change what it does.')}</p>
            {#if issues.length}
              <h3>{t('To look at')}</h3>
              {#each issues as i, n (n)}
                <p class="issue {i.severity}"><span aria-hidden="true">{i.severity === 'error' ? '✕' : i.severity === 'warning' ? '!' : '?'}</span> {i.message}</p>
              {/each}
            {/if}
          </div>
        {/if}
      </aside>
    </div>
  {/if}
</div>

<style>
  .others { display: grid; gap: 8px; border: 1px solid var(--border); border-radius: var(--radius-sm); padding: 10px 12px; background: var(--surface); }
  .others p { margin: 0; }
  .args { border-collapse: collapse; font-size: 12.5px; }
  .args td { padding: 2px 12px 2px 0; vertical-align: top; }
  .gear { display: grid; place-items: center; width: 32px; height: 32px; padding: 0; margin-left: auto; }
  .gear.on { color: var(--accent-text); }
  .example { display: block; padding: 6px 8px; background: var(--surface-2); border-radius: var(--radius-sm); font-size: 12.5px; overflow-x: auto; }
  .page { display: grid; gap: 12px; min-width: 0; }
  .bar { display: flex; gap: 12px; align-items: center; flex-wrap: wrap; }
  .pick { display: flex; }
  .pick select { min-width: 220px; }
  .empty { background: var(--surface); border: 1px solid var(--border); border-radius: var(--radius); padding: 16px; display: grid; gap: 8px; justify-items: start; }
  .templates { background: var(--surface); border: 1px solid var(--border); border-radius: var(--radius); padding: 14px; display: grid; gap: 12px; }
  .group { display: grid; gap: 6px; }
  .group h3 { font-size: 13.5px; display: flex; gap: 8px; align-items: center; flex-wrap: wrap; }
  .offer { display: flex; gap: 12px; justify-content: space-between; align-items: center; padding: 8px 10px; border: 1px solid var(--border); border-radius: var(--radius-sm); }
  .offer p { margin: 2px 0 0; }
  .small { font-size: 12.5px; }
  .buttons { display: flex; gap: 8px; flex-wrap: wrap; }
  .link { border: 0; background: transparent; padding: 0; color: var(--accent-text); text-decoration: underline; }
  .titlebar { display: grid; gap: 8px; }
  .name { font-size: 16px; font-weight: 600; max-width: 420px; }
  .chips { display: flex; gap: 8px; align-items: center; flex-wrap: wrap; }
  .used { font-size: 13px; overflow-wrap: anywhere; }
  .actions { display: flex; gap: 8px; align-items: center; flex-wrap: wrap; }
  .top { display: flex; gap: 8px; align-items: center; flex-wrap: wrap; }
  .top .name { flex: 1 1 240px; }
  /* the layout and its details share the width equally; below one another when it is narrow */
  /* the grid takes more of the width than the block's settings: its chips hold on one line (#170) */
  .workspace { display: grid; grid-template-columns: minmax(0, 3fr) minmax(320px, 2fr); gap: 16px; align-items: start; }
  .side { background: var(--surface); border: 1px solid var(--border); border-radius: var(--radius); padding: 14px; position: sticky; top: 0; max-height: calc(100vh - 48px); overflow: auto; }
  .hint { display: grid; gap: 8px; }
  .hint h3 { font-size: 13px; margin-top: 6px; }
  .issue { font-size: 12.5px; padding: 6px 8px; border-radius: var(--radius-sm); border: 1px solid var(--quiet); }
  .issue.error { border-color: var(--err); background: color-mix(in srgb, var(--err) 12%, transparent); }
  .issue.warning { border-color: var(--warn); background: color-mix(in srgb, var(--warn) 12%, transparent); }
  .issue.debug { border-color: var(--dbg); background: color-mix(in srgb, var(--dbg) 12%, transparent); }
  .danger { border-color: var(--err); background: color-mix(in srgb, var(--err) 14%, transparent); }
  @media (max-width: 1100px) { .workspace { grid-template-columns: 1fr; } .side { position: static; max-height: none; } }
</style>

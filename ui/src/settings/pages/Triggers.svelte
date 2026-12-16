<script lang="ts">
  import Managed from '../../lib/components/Managed.svelte';
  import { t } from '../../lib/i18n/index.svelte';
  import { onDestroy, onMount } from 'svelte';
  import Chip from '../../lib/components/Chip.svelte';
  import Field from '../../lib/components/Field.svelte';
  import Toggle from '../../lib/components/Toggle.svelte';
  import ShortcutInput from '../../lib/components/ShortcutInput.svelte';
  import { createItems } from '../../lib/items.svelte';
  import { getApi } from '../../lib/ipc';
  import { keyLabel, keycaps, watchedByCargoFrame } from '../../lib/shortcut';
  import type { CaptureMode, Layout, ShortcutStatus, Trigger } from '../../lib/types';
  import { go, route } from '../route.svelte';

  const triggers = createItems<Trigger>('trigger');
  const layouts = createItems<Layout>('layout');
  let status = $state<ShortcutStatus>({ route: null, note: null, errors: {}, commands: {} });
  const errors = $derived(status.errors);
  let copied = $state<string | null>(null);
  /** The shortcut being edited. `fresh`: made here, so its form stays at the top until closed. */
  let draft = $state<{ id: string | null; value: Trigger; fresh: boolean } | null>(null);
  /** The draft as last saved: a change from it is saved a moment later, with no button (#173). */
  let lastSaved = '';
  let timer: ReturnType<typeof setTimeout> | undefined;
  let formError = $state('');
  let confirming = $state<string | null>(null);
  let busy = $state(false);

  const MODES: { value: CaptureMode; label: string; hint: string }[] = [
    { value: 'active_window', label: t('The program in focus'), hint: t('Falls back to the screen it is on when no window can be read.') },
    { value: 'display', label: t('The screen under the mouse'), hint: t('The whole display where the pointer is.') },
    { value: 'all_displays', label: t('All screens'), hint: t('Every display as one picture.') },
  ];
  /** The card's line for what a press captures: one whole sentence per mode, so each language says it its own way. */
  const capturesLine = (m: CaptureMode) =>
    m === 'display' ? t('Captures the screen under the mouse') : m === 'all_displays' ? t('Captures all screens') : t('Captures the program in focus');

  async function refresh() {
    await Promise.all([triggers.reload(), layouts.reload()]);
    status = await (await getApi()).getShortcutStatus();
  }
  onMount(refresh);
  // Add a shortcut, on the title's line (App.svelte)
  $effect(() => {
    if (route.arg === 'new') {
      route.arg = null;
      add();
    }
  });

  const blank = (): Trigger => ({ name: '', enabled: true, shortcut: '', capture: 'active_window', layout_id: null });

  /** A press records the screen when the trigger's layout has a Video block; else it takes a screenshot. */
  function records(layoutId: string | null): boolean {
    const layout = layoutId ? layouts.find(layoutId) : null;
    return layout?.blocks.some((b) => b.type === 'video') ?? false;
  }

  function open(next: { id: string | null; value: Trigger; fresh: boolean }) {
    void flush();
    formError = '';
    draft = next;
    lastSaved = JSON.stringify(next.value);
  }
  const add = () => open({ id: null, value: blank(), fresh: true });
  const edit = (id: string, t: Trigger) => open({ id, value: { ...t }, fresh: false });

  // every change is saved a moment after it is made; a new shortcut once it has a name
  $effect(() => {
    if (!draft) return;
    const now = JSON.stringify(draft.value);
    if (now === lastSaved) return;
    clearTimeout(timer);
    timer = setTimeout(() => void flush(), 400);
  });

  /** Save the draft now if it changed. A failure is said in the form and tried again at the next change. */
  async function flush() {
    clearTimeout(timer);
    const d = draft;
    if (!d || busy) return;
    const now = JSON.stringify(d.value);
    if (now === lastSaved || !d.value.name.trim()) return;
    busy = true;
    try {
      const id = await triggers.save(d.id, $state.snapshot(d.value));
      lastSaved = now;
      d.id = id;
      if (draft === d) formError = '';
      status = await (await getApi()).getShortcutStatus();
    } catch (e) {
      if (draft === d) formError = String(e);
    }
    busy = false;
    // changed again while it was saved
    if (draft === d && JSON.stringify(d.value) !== lastSaved) void flush();
  }

  async function close() {
    await flush();
    draft = null;
  }
  onDestroy(() => void flush());

  async function remove(id: string) {
    await triggers.remove(id);
    confirming = null;
    status = await (await getApi()).getShortcutStatus();
  }

  async function toggle(id: string, t: Trigger, enabled: boolean) {
    try {
      await triggers.save(id, { ...t, enabled });
      status = await (await getApi()).getShortcutStatus();
    } catch (e) {
      formError = String(e);
    }
  }

  /** The command must be added by hand: on desktops without a way in, or when the desktop refused it. */
  const showCommand = (id: string) => !!status.commands[id] && (status.route === 'manual' || !!status.errors[id]);

  async function copy(id: string) {
    try {
      await navigator.clipboard.writeText(status.commands[id]!);
      copied = id;
      setTimeout(() => (copied = null), 2500);
    } catch {
      // the command is on the page to select by hand
    }
  }

  const layoutName = (id: string | null) => (id ? layouts.find(id)?.name ?? null : null);
</script>

<div class="page">
  {#if triggers.failure}<Chip kind="err" label={triggers.failure} />{/if}
  {#each triggers.problems as p (p)}<Chip kind="warn" label={t('Could not read a shortcut file: {problem}', { problem: p })} />{/each}

  {#if status.note}<p class="note" role="note" data-tour="triggers.desktop">{status.note}</p>{/if}

  {#if triggers.loaded && triggers.items.length === 0 && !draft}
    <div class="empty">
      <h2>{t('No shortcuts yet')}</h2>
      <p class="quiet">{t('A shortcut captures your screen, or records it, and opens a CargoFrame window with the layout you choose.')}</p>
    </div>
  {/if}
  {#if draft?.fresh}{@render editor()}{/if}

  {#each triggers.items.filter((e) => !(draft?.fresh && e.id === draft.id)) as { id, item, managed } (id)}
    <article class="card" class:off={!item.enabled}>
      <div class="main">
        <div class="head">
          <h2>{item.name}</h2>
          {#if item.shortcut}
            <span class="keys">{#each keycaps(item.shortcut) as k, i (i)}<kbd>{keyLabel(k)}</kbd>{/each}</span>
          {:else}
            <span class="quiet">{t('Tray menu only')}</span>
          {/if}
        </div>
        <p class="quiet">
          {records(item.layout_id) ? t('Records the screen') : capturesLine(item.capture)}
          · {item.layout_id
            ? t('Layout: {name}', { name: layoutName(item.layout_id) ?? item.layout_id })
            : t('Layout: none (opens an empty window)')}
        </p>
        <div class="chips">
          {#if errors[id]}<Chip kind="err" label={errors[id]!} />{/if}
          {#if item.layout_id && layouts.loaded && !layouts.find(item.layout_id)}
            <Chip kind="warn" label={t('This layout no longer exists')} />
          {/if}
          {#if item.enabled && !item.layout_id}<Chip kind="dbg" label={t('No layout chosen')} />{/if}
        </div>
        {#if item.enabled && showCommand(id)}
          <div class="command">
            <span class="quiet">{t('Command for your desktop\'s shortcut:')}</span>
            <code>{status.commands[id]}</code>
            <button type="button" onclick={() => copy(id)}>{copied === id ? t('Copied') : t('Copy')}</button>
          </div>
        {/if}
      </div>
      <div class="actions">
        {#if managed}
          <Managed />
        {:else}
          <Toggle label={t('On')} checked={item.enabled} onchange={(v) => toggle(id, item, v)} />
          <button onclick={() => edit(id, item)}>{t('Edit')}</button>
          {#if confirming === id}
            <button class="danger" onclick={() => remove(id)}>{t('Delete for good')}</button>
            <button onclick={() => (confirming = null)}>{t('Keep')}</button>
          {:else}
            <button onclick={() => (confirming = id)}>{t('Delete')}</button>
          {/if}
        {/if}
      </div>
      {#if draft?.id === id && !draft.fresh}{@render editor()}{/if}
    </article>
  {/each}

</div>

{#snippet editor()}{#if draft}
  <form class="editor" onsubmit={(e) => { e.preventDefault(); void close(); }}>
    <h2>{draft.fresh ? t('New shortcut') : t('Edit shortcut')}</h2>
    <Field label={t('Name')}><input type="text" bind:value={draft.value.name} placeholder={t('Bug report')} /></Field>
    <div class="field" data-tour="triggers.shortcut">
      <span class="label">{t('Keys')}</span>
      <ShortcutInput bind:value={draft.value.shortcut} label={t('Keys')} />
      <p class="quiet hint">{t('Click the box, then hold the keys together and let go: Ctrl, Alt, Shift or Win with up to three other keys, any of them (the number pad, the <> key, the sound keys). Leave it empty to start this shortcut from the tray menu only.')}</p>
      {#if draft.value.shortcut && watchedByCargoFrame(draft.value.shortcut)}
        <p class="quiet hint">{t('CargoFrame watches these keys itself: they still reach the program in use. On Wayland a shortcut is modifiers and one key.')}</p>
      {/if}
    </div>
    <Field label={t('Layout')} hint={t('The window this shortcut opens. It also says what a press does.')} tour="triggers.layout">
      <select bind:value={draft.value.layout_id}>
        <option value={null}>{t('None (empty window)')}</option>
        {#each layouts.items as l (l.id)}<option value={l.id}>{l.item.name}</option>{/each}
      </select>
    </Field>
    {#if records(draft.value.layout_id)}
      <p class="quiet what" role="note" data-tour="triggers.makes">
        {t('This layout has a Video block, so a press records the screen: the first press starts, the next one stops and opens the window with the clip. What is recorded and its sound are set in the Video block. Needs ffmpeg (System).')}
      </p>
    {:else}
      <Field label={t('Screenshot of')} hint={MODES.find((m) => m.value === draft!.value.capture)?.hint}>
        <select bind:value={draft.value.capture} data-tour="triggers.makes">
          {#each MODES as m (m.value)}<option value={m.value}>{m.label}</option>{/each}
        </select>
      </Field>
      <p class="quiet what">{t('A press takes a screenshot. Add a Video block to the layout to record the screen instead.')}</p>
    {/if}
    <button type="button" class="link" onclick={() => go('layouts')}>{t('Build a layout…')}</button>
    <Toggle label={t('Enabled')} bind:checked={draft.value.enabled} />
    {#if formError}<p class="error" role="alert">{formError}</p>{/if}
    <!-- saved as it is changed: only closing the form is left (#173) -->
    <div class="buttons">
      <button type="submit" data-tour="triggers.save">{t('Done')}</button>
    </div>
  </form>
{/if}{/snippet}

<style>
  .page { display: grid; gap: 12px; }
  .empty, .card, .editor {
    background: var(--surface); border: 1px solid var(--border); border-radius: var(--radius); padding: 16px;
  }
  .empty { display: grid; gap: 8px; justify-items: start; }
  .card { display: flex; gap: 16px; justify-content: space-between; flex-wrap: wrap; }
  .card.off .main { opacity: 0.6; }
  .main { display: grid; gap: 4px; min-width: 0; }
  .head { display: flex; gap: 12px; align-items: center; flex-wrap: wrap; }
  .keys { display: inline-flex; gap: 4px; }
  kbd {
    font: 600 12px var(--mono); padding: 1px 7px; border-radius: 5px;
    background: var(--surface-2); border: 1px solid var(--border-strong); border-bottom-width: 2px;
  }
  .chips { display: flex; gap: 6px; flex-wrap: wrap; }
  .note { margin: 0; padding: 10px 12px; border-radius: var(--radius); background: var(--surface-2); font-size: 13px; max-width: 80ch; }
  .command { display: flex; gap: 8px; align-items: center; flex-wrap: wrap; font-size: 12.5px; }
  .command code { font: 12px var(--mono); padding: 2px 6px; border-radius: 4px; background: var(--surface-2); overflow-wrap: anywhere; }
  .actions { display: flex; gap: 8px; align-items: center; flex-wrap: wrap; align-self: start; }
  .editor { display: grid; gap: 14px; }
  .card .editor { flex-basis: 100%; border: 0; padding: 0; background: none; }
  .field { display: grid; gap: 4px; }
  .label { font-weight: 600; font-size: 13px; }
  .hint { font-size: 12.5px; }
  .what { margin: -6px 0 0; font-size: 12.5px; max-width: 70ch; }
  .buttons { display: flex; gap: 8px; }
  .error { color: var(--err-text); font-size: 13px; }
  .danger { border-color: var(--err); background: color-mix(in srgb, var(--err) 14%, transparent); }
  .link { justify-self: start; border: 0; background: transparent; color: var(--accent-text); padding: 0; text-decoration: underline; }
</style>

<script lang="ts">
  import { t, tn } from '../../lib/i18n/index.svelte';
  import Tr from '../../lib/i18n/Tr.svelte';
  import { onMount } from 'svelte';
  import Chip from '../../lib/components/Chip.svelte';
  import Section from '../../lib/components/Section.svelte';
  import { getApi } from '../../lib/ipc';
  import type {
    ImportAction, ImportPreview, ImportPreviewItem, ImportReport, ItemEntry, Layout, Rule,
    TransferGroup, InfoType, Trigger,
  } from '../../lib/types';

  const GROUPS: { group: TransferGroup; label: string; kind: 'layout' | 'rule' | 'infotype' | 'connection' }[] = [
    { group: 'layouts', label: t('Layouts'), kind: 'layout' },
    { group: 'rules', label: t('Values'), kind: 'rule' },
    { group: 'infotypes', label: t('Field fills'), kind: 'infotype' },
    // their settings only: tokens and sign-ins stay in this computer's password store (#93)
    { group: 'connections', label: t('Connections'), kind: 'connection' },
  ];

  type Row = { id: string; name: string; on: boolean };
  let rows = $state<Record<TransferGroup, Row[]>>({ layouts: [], rules: [], infotypes: [], connections: [] });
  let exported = $state<{ kind: 'ok' | 'err'; text: string; path?: string } | null>(null);
  /** The shortcuts, to say which would open nothing once their layout is deleted. */
  let shortcuts = $state<ItemEntry<Trigger>[]>([]);
  let confirmingDelete = $state(false);
  let deleted = $state<{ kind: 'ok' | 'err'; text: string } | null>(null);
  let busy = $state(false);

  let preview = $state<ImportPreview | null>(null);
  let actions = $state<Record<string, ImportAction>>({});
  let report = $state<ImportReport | null>(null);
  let importError = $state('');

  const keyOf = (i: { group: TransferGroup; id: string }) => `${i.group}/${i.id}`;
  const selectedCount = $derived(GROUPS.reduce((n, g) => n + rows[g.group].filter((r) => r.on).length, 0));
  const total = $derived(GROUPS.reduce((n, g) => n + rows[g.group].length, 0));
  const toImport = $derived(preview?.items.filter((i) => !i.error && actions[keyOf(i)] !== 'skip').length ?? 0);

  async function loadRows() {
    const api = await getApi();
    const nameOf = (e: ItemEntry<Layout | Rule | InfoType>) => (e.item as { name?: string }).name?.trim() || e.id;
    // Fetch every group first so the lists appear together, not one after another.
    const [lists, triggers] = await Promise.all([
      Promise.all(GROUPS.map((g) => api.listItems<Layout | Rule | InfoType>(g.kind).catch(() => null))),
      api.listItems<Trigger>('trigger').catch(() => null),
    ]);
    shortcuts = triggers?.items ?? [];
    GROUPS.forEach((g, n) => {
      const before = new Map(rows[g.group].map((r) => [r.id, r.on]));
      // what the organisation set up is neither exported nor deleted from here
      rows[g.group] = (lists[n]?.items ?? []).filter((e) => !e.managed).map((e) => ({
        id: e.id,
        name: nameOf(e),
        on: before.get(e.id) ?? true,
      }));
    });
  }

  onMount(loadRows);

  function setGroup(group: TransferGroup, on: boolean) {
    for (const r of rows[group]) r.on = on;
  }

  async function doExport() {
    busy = true;
    exported = null;
    try {
      const selection = GROUPS.map((g) => ({
        group: g.group,
        ids: rows[g.group].filter((r) => r.on).map((r) => r.id),
      })).filter((s) => s.ids.length > 0);
      const path = await (await getApi()).exportSettings(selection);
      if (path) exported = { kind: 'ok', text: t('Exported'), path };
    } catch (e) {
      exported = { kind: 'err', text: String(e) };
    }
    busy = false;
  }

  /** What is ticked, by group, with its names. */
  const picked = $derived(GROUPS.flatMap((g) => rows[g.group].filter((r) => r.on).map((r) => ({ ...r, group: g.group, kind: g.kind }))));
  /** The shortcuts whose layout is among those ticked: they would open nothing. */
  const orphaned = $derived.by(() => {
    const gone = new Set(picked.filter((p) => p.group === 'layouts').map((p) => p.id));
    return shortcuts.filter((s) => s.item.layout_id && gone.has(s.item.layout_id)).map((s) => s.item.name.trim() || s.id);
  });

  /** Delete what is ticked, after the person said so: each item's file goes (like Delete on its page). */
  async function doDelete() {
    busy = true;
    deleted = null;
    const api = await getApi();
    const failed: string[] = [];
    let done = 0;
    for (const p of picked) {
      try {
        await api.deleteItem(p.kind, p.id);
        done++;
      } catch (e) {
        failed.push(`${p.name}: ${String(e)}`);
      }
    }
    confirmingDelete = false;
    deleted = failed.length
      ? { kind: 'err', text: t('Deleted {n}; could not delete {failed}', { n: done, failed: failed.join('; ') }) }
      : { kind: 'ok', text: tn('Deleted {n} item', t('Deleted {n} items'), done) };
    await loadRows();
    busy = false;
  }

  /** New items are brought in by default; ones that exist are kept next to the old one when they can be. */
  function defaultAction(i: ImportPreviewItem): ImportAction {
    if (i.error) return 'skip';
    if (!i.exists) return 'replace';
    return i.can_copy ? 'copy' : 'skip';
  }

  async function chooseFile() {
    busy = true;
    importError = '';
    report = null;
    try {
      const p = await (await getApi()).openImport();
      if (p) {
        preview = p;
        actions = Object.fromEntries(p.items.map((i) => [keyOf(i), defaultAction(i)]));
      }
    } catch (e) {
      preview = null;
      importError = String(e);
    }
    busy = false;
  }

  async function doImport() {
    if (!preview) return;
    busy = true;
    importError = '';
    try {
      const picks = preview.items
        .filter((i) => !i.error)
        .map((i) => ({ group: i.group, id: i.id, action: actions[keyOf(i)] ?? 'skip' }));
      report = await (await getApi()).applyImport(picks);
      preview = null;
      await loadRows();
    } catch (e) {
      importError = String(e);
    }
    busy = false;
  }

  async function cancelImport() {
    preview = null;
    importError = '';
    await (await getApi()).discardImport().catch(() => {});
  }

  const groupLabel = (g: TransferGroup) => GROUPS.find((x) => x.group === g)!.label;
</script>

<Section
  title={t('Export and import')}
  tour="files.transfer"
  hint={t('Back up layouts, values, field fills and connections, move them to another computer, or delete several at once. Tokens, passwords, sign-ins and shortcuts are never included: add them again after an import.')}
>
  <div class="panel">
    <h3>{t('Export')}</h3>
    {#if total === 0}
      <p class="quiet">{t('Nothing here yet. Layouts, values, field fills and connections you create show up here.')}</p>
    {:else}
      {#each GROUPS as g (g.group)}
        {#if rows[g.group].length > 0}
          <details class="group">
            <summary>
              <input
                type="checkbox"
                aria-label={t('All {kind}', { kind: g.label.toLowerCase() })}
                checked={rows[g.group].every((r) => r.on)}
                indeterminate={rows[g.group].some((r) => r.on) && !rows[g.group].every((r) => r.on)}
                onclick={(e) => e.stopPropagation()}
                onchange={(e) => setGroup(g.group, e.currentTarget.checked)}
              />
              <span>{g.label}</span>
              <span class="quiet">{t('{n} of {total}', { n: rows[g.group].filter((r) => r.on).length, total: rows[g.group].length })}</span>
            </summary>
            <ul>
              {#each rows[g.group] as r (r.id)}
                <li><label><input type="checkbox" bind:checked={r.on} /> {r.name}</label></li>
              {/each}
            </ul>
          </details>
        {/if}
      {/each}
      <div class="line">
        <button type="button" onclick={doExport} disabled={busy || selectedCount === 0}>
          {tn('Export {n} item…', t('Export {n} items…'), selectedCount)}
        </button>
        <button
          type="button"
          class="danger-line"
          onclick={() => { confirmingDelete = true; deleted = null; }}
          disabled={busy || selectedCount === 0 || confirmingDelete}
        >
          {tn('Delete {n} item…', t('Delete {n} items…'), selectedCount)}
        </button>
        {#if exported}
          <Chip kind={exported.kind} label={exported.text} />
          {#if exported.path}<span class="mono selectable path">{exported.path}</span>{/if}
        {/if}
        {#if deleted}<Chip kind={deleted.kind} label={deleted.text} />{/if}
      </div>
      {#if confirmingDelete}
        <div class="confirm" role="alert">
          <p>
            <strong>{tn('Delete {n} item for good?', t('Delete {n} items for good?'), selectedCount)}</strong>
            {t('It cannot be undone: export them first to keep a copy.')}
          </p>
          <p class="quiet names">{picked.map((p) => p.name).join(', ')}</p>
          {#if orphaned.length}
            <p class="warn">{tn('The shortcut {names} opens one of these layouts: it will open nothing until another is chosen.', t('The shortcuts {names} open these layouts: they will open nothing until another is chosen.'), orphaned.length, { names: orphaned.join(', ') })}</p>
          {/if}
          <div class="line">
            <button type="button" class="danger" onclick={doDelete} disabled={busy}>{t('Delete for good')}</button>
            <button type="button" onclick={() => (confirmingDelete = false)} disabled={busy}>{t('Keep')}</button>
          </div>
        </div>
      {/if}
    {/if}
  </div>

  <div class="panel">
    <h3>{t('Import')}</h3>
    {#if !preview}
      <p class="quiet">
        {t('Choose a file made by Export. You see what is in it, and what is already here, before anything changes.')}
      </p>
      <div class="line">
        <button type="button" onclick={chooseFile} disabled={busy}>{t('Choose a file…')}</button>
        {#if importError}<Chip kind="err" label={importError} />{/if}
      </div>
    {:else}
      <p><Tr text={t('From {file}')}>{#snippet file()}<span class="mono selectable">{preview!.file_name}</span>{/snippet}</Tr></p>
      <ul class="items">
        {#each preview.items as i (keyOf(i))}
          <li>
            <div class="what">
              <strong>{i.name}</strong>
              <span class="quiet">{groupLabel(i.group)}</span>
              {#if i.error}
                <Chip kind="err" label={t('Cannot be imported: {error}', { error: i.error })} />
              {:else if i.exists}
                <Chip kind="warn" label={i.existing_name ? t('Already here as “{name}”', { name: i.existing_name }) : t('Already here')} />
              {:else}
                <Chip kind="ok" label={t('New')} />
              {/if}
              {#each i.notes as n (n)}<p class="quiet note">{n}</p>{/each}
            </div>
            {#if !i.error}
              <select bind:value={actions[keyOf(i)]} aria-label={t('What to do with {name}', { name: i.name })}>
                {#if i.exists}
                  <option value="skip">{t('Leave mine')}</option>
                  <option value="replace">{t('Replace mine')}</option>
                  {#if i.can_copy}<option value="copy">{t('Import as a copy')}</option>{/if}
                {:else}
                  <option value="replace">{t('Import')}</option>
                  <option value="skip">{t('Skip')}</option>
                {/if}
              </select>
            {/if}
          </li>
        {/each}
      </ul>
      <div class="line">
        <button class="primary" type="button" onclick={doImport} disabled={busy || toImport === 0}>
          {tn('Import {n} item', t('Import {n} items'), toImport)}
        </button>
        <button type="button" onclick={cancelImport} disabled={busy}>{t('Cancel')}</button>
        {#if importError}<Chip kind="err" label={importError} />{/if}
      </div>
    {/if}
    {#if report}
      <div class="report" role="status">
        <Chip
          kind={report.imported.length ? 'ok' : 'warn'}
          label={report.skipped ? t('Imported {n}, left {skipped} as they were', { n: report.imported.length, skipped: report.skipped }) : t('Imported {n}', { n: report.imported.length })}
        />
        {#each report.failed as f (f)}<Chip kind="err" label={f} />{/each}
      </div>
    {/if}
  </div>
</Section>

<style>
  .panel { display: grid; gap: 8px; }
  .panel + .panel { border-top: 1px solid var(--border); padding-top: 12px; }
  h3 { font-size: 13.5px; }
  .group { border: 1px solid var(--border); border-radius: var(--radius-sm); padding: 6px 10px; }
  .group summary { display: flex; gap: 8px; align-items: center; cursor: pointer; }
  .group ul { list-style: none; margin: 8px 0 2px; padding: 0 0 0 26px; display: grid; gap: 4px; }
  .line { display: flex; gap: 8px; align-items: center; flex-wrap: wrap; }
  .items { list-style: none; margin: 0; padding: 0; display: grid; gap: 6px; }
  .items li {
    display: flex; gap: 12px; justify-content: space-between; align-items: start;
    padding: 8px 10px; border: 1px solid var(--border); border-radius: var(--radius-sm);
  }
  .what { display: flex; gap: 6px 8px; align-items: center; flex-wrap: wrap; min-width: 0; }
  .note { flex-basis: 100%; margin: 0; font-size: 12.5px; }
  .report { display: flex; gap: 6px; flex-wrap: wrap; }
  .path { font-size: 12.5px; overflow-wrap: anywhere; }
  .danger-line:not(:disabled):hover { color: var(--err-text); border-color: var(--err); }
  .confirm {
    display: grid; gap: 6px; padding: 10px 12px; border-radius: var(--radius-sm);
    border: 1px solid var(--err); background: color-mix(in srgb, var(--err) 7%, var(--surface));
  }
  .confirm p { margin: 0; }
  .confirm .names { font-size: 12.5px; overflow-wrap: anywhere; }
  .confirm .warn { color: var(--warn-text); font-size: 13px; }
  .danger { border-color: var(--err); background: color-mix(in srgb, var(--err) 14%, transparent); }
</style>

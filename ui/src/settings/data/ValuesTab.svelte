<script lang="ts">
  import { msg, t } from '../../lib/i18n/index.svelte';
  // Every value, with where it is read, how, what it gave in the last capture and where it is used.
  import type { ItemEntry, Layout, ValuesPreview } from '../../lib/types';
  import { token } from '../../lib/valueNames';
  import { describe } from '../ruleValues';
  import { layoutsUsingRule } from '../usage';
  import { baseName } from './files';
  import { describePick } from './pick';
  import { filesOf, type Source, type ValueEntry } from './values';

  let {
    entries,
    preview,
    layouts,
    onopen,
    q = '',
  }: {
    entries: ValueEntry[];
    /** What the list is narrowed to. */
    q?: string;
    preview: ValuesPreview | null;
    layouts: ItemEntry<Layout>[];
    onopen: (v: ValueEntry) => void;
  } = $props();

  /** The column the list is sorted by, a click on its title turning it the other way (#176). */
  type Col = 'value' | 'from' | 'how' | 'last' | 'used';
  let sort = $state<{ col: Col; up: boolean }>({ col: 'value', up: true });
  function sortBy(col: Col) {
    sort = { col, up: sort.col === col ? !sort.up : true };
  }
  /** What a row says in each column, as text: what it is sorted and found by. */
  function cells(v: ValueEntry): Record<Col, string> {
    return { value: `${v.key} ${v.name}`, from: from(v).main, how: how(v), last: last(v)?.value ?? '', used: used(v) };
  }
  // found by any word it shows: its name, its files, how, what the last capture gave, where it is used
  const shown = $derived.by(() => {
    const words = q.trim().toLowerCase();
    const rows = entries.map((v) => ({ v, c: cells(v) }));
    const found = words ? rows.filter(({ c }) => Object.values(c).join(' ').toLowerCase().includes(words)) : rows;
    // an empty cell sorts last either way
    const key = (c: Record<Col, string>) => c[sort.col].toLowerCase();
    return found
      .sort((a, b) => {
        const x = key(a.c);
        const y = key(b.c);
        if (!x !== !y) return x ? -1 : 1;
        return (sort.up ? 1 : -1) * x.localeCompare(y, undefined, { numeric: true });
      })
      .map((r) => r.v);
  });
  /** The name under the value only when it says more than the value itself (#177). */
  const plain = (s: string) => s.toLowerCase().replace(/[\s_.-]+/g, '');
  const COLUMNS: { col: Col; label: string }[] = [
    { col: 'value', label: msg('Value') },
    { col: 'from', label: msg('Read from') },
    { col: 'how', label: msg('How') },
    { col: 'last', label: msg('Last capture') },
    { col: 'used', label: msg('Used in') },
  ];

  const howOne = (s: Source) => (s.step.find.type === 'pick' ? describePick(s.step.find, s.step.which) : describe(s.step.find));
  function how(v: ValueEntry): string {
    if (v.combined) return v.sources.map((s) => howOne(s)).join('; ');
    const all = [...new Set(v.sources.map(howOne))];
    return all.length === 1 ? all[0]! : t('A different way in each file');
  }
  function from(v: ValueEntry): { main: string; note: string } {
    if (v.combined) return { main: t('Other values'), note: t('no file read') };
    const files = filesOf(v);
    const main = files.length > 3 ? t('{files} and {n} more', { files: files.slice(0, 3).join(', '), n: files.length - 3 }) : files.join(', ');
    const note = files.length > 1 ? (v.across === 'all' ? t('{n} files · every different value', { n: files.length }) : t('{n} files · the newest wins', { n: files.length })) : '';
    return { main, note };
  }
  function last(v: ValueEntry): { value: string; note: string } | null {
    const value = preview?.values[`rule.${v.key}`];
    if (value === undefined || value === '') {
      const why = preview?.problems[v.key];
      return why ? { value: '', note: why } : null;
    }
    const src = preview?.sources[v.key];
    return { value, note: src ? baseName(src) : v.combined ? t('made from other values') : '' };
  }
  const used = (v: ValueEntry) => {
    const n = layoutsUsingRule(layouts, v.key, [v.key]);
    return n.length ? n.join(', ') : t('not used yet');
  };
</script>

<div class="values">
  <div class="table">
    <table>
      <thead>
        <tr>
          {#each COLUMNS as c (c.col)}
            <th aria-sort={sort.col === c.col ? (sort.up ? 'ascending' : 'descending') : 'none'}>
              <button type="button" class="sort" onclick={() => sortBy(c.col)}>
                {t(c.label)}<span class="arrow" aria-hidden="true">{sort.col === c.col ? (sort.up ? '▲' : '▼') : ''}</span>
              </button>
            </th>
          {/each}
        </tr>
      </thead>
      <tbody>
        {#each shown as v (v.key)}
          {@const f = from(v)}
          {@const l = last(v)}
          <!-- the whole row opens the value; its button is the way in from the keyboard -->
          <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
          <tr class="row" onclick={(e) => { if (!(e.target as HTMLElement).closest('button')) onopen(v); }}>
            <td>
              <button type="button" class="open" onclick={() => onopen(v)} aria-label={t('Open {name}', { name: v.name })}>
                <code>{token(v.key)}</code>
                {#if plain(v.name) !== plain(v.key)}<span class="name">{v.name}</span>{/if}
              </button>
            </td>
            <td><div class="cut" title={f.main}>{f.main}</div>{#if f.note}<div class="note">{f.note}</div>{/if}</td>
            <td class="how"><div class="cut2" title={how(v)}>{how(v)}</div></td>
            <td>
              {#if l && l.value}
                <div class="mono cut" title={l.value}>{l.value}</div>
                {#if l.note}<div class="note cut">{l.note}</div>{/if}
              {:else}
                <div class="empty"><span class="dot" aria-hidden="true"></span>{t('Empty')}</div>
                {#if l?.note}<div class="note cut" title={l.note}>{l.note}</div>{/if}
              {/if}
            </td>
            <td class="used">{used(v)}</td>
          </tr>
        {:else}
          <tr><td colspan="5" class="none">{t('No value is called that.')}</td></tr>
        {/each}
      </tbody>
    </table>
  </div>
</div>

<style>
  .values { display: grid; gap: 10px; }
  .table { overflow-x: auto; background: var(--surface); border: 1px solid var(--border); border-radius: var(--radius); }
  table { width: 100%; min-width: 760px; border-collapse: collapse; table-layout: fixed; }
  th { text-align: left; color: var(--quiet); font-size: 12px; font-weight: 600; padding: 0; border-bottom: 1px solid var(--border); }
  .sort { display: flex; gap: 4px; align-items: center; width: 100%; min-height: 0; padding: 9px 12px; border: 0; border-radius: 0; background: none; color: inherit; font: inherit; text-align: left; cursor: pointer; }
  .sort:hover { color: var(--text); }
  .arrow { font-size: 9px; }
  .row { cursor: pointer; }
  .row:hover td { background: var(--surface-2); }
  .row:hover code, .open:focus-visible code { border-color: var(--accent); }
  th:nth-child(1) { width: 20%; } th:nth-child(2) { width: 20%; } th:nth-child(3) { width: 24%; } th:nth-child(4) { width: 20%; }
  td { padding: 10px 12px; border-bottom: 1px solid var(--border); vertical-align: top; font-size: 13px; min-width: 0; }
  tr:last-child td { border-bottom: 0; }
  .open { display: grid; gap: 4px; justify-items: start; border: 0; background: none; padding: 0; text-align: left; max-width: 100%; }
  .row:hover .name { text-decoration: underline; }
  code { font: 12.5px var(--mono); padding: 1px 7px; border-radius: 5px; background: color-mix(in srgb, var(--accent) 14%, var(--surface)); border: 1px solid color-mix(in srgb, var(--accent) 40%, transparent); max-width: 100%; overflow: hidden; text-overflow: ellipsis; }
  .name { font-weight: 600; }
  .note { color: var(--quiet); font-size: 12px; }
  .cut { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .cut2 { display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; }
  .how, .used { color: var(--quiet); }
  .mono { font-family: var(--mono); }
  .empty { display: inline-flex; align-items: center; gap: 6px; color: var(--quiet); }
  .dot { width: 8px; height: 8px; border-radius: 50%; border: 1.5px solid var(--quiet); }
  .none { color: var(--quiet); text-align: center; }
</style>

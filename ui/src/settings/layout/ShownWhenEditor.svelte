<script lang="ts">
  // When a block is shown (0.9.3): always, or only for some choices of a dropdown of the layout,
  // such as a Components box for each Jira project. The choices are picked from that dropdown's
  // list (the first step of a path: the project), or typed.
  import { t } from '../../lib/i18n/index.svelte';
  import Field from '../../lib/components/Field.svelte';
  import ListParam from './ListParam.svelte';
  import { blockName } from './reach';
  import type { Block } from '../../lib/types';

  let { block, blocks }: { block: Block; blocks: Block[] } = $props();

  const dropdowns = $derived(blocks.filter((b): b is Extract<Block, { type: 'dropdown' }> => b.type === 'dropdown' && b.id !== block.id));
  const on = $derived(block.shown_when ? dropdowns.find((d) => d.id === block.shown_when!.block) : undefined);
  const web = $derived(on?.source.type === 'web_api' ? on.source : null);
  const choices = $derived(block.shown_when?.any_of ?? []);

  function setOn(id: string) {
    block.shown_when = id ? { block: id, any_of: block.shown_when?.block === id ? choices : [] } : undefined;
  }
  function add(v: string) {
    const value = v.trim();
    if (!value || !block.shown_when || choices.some((c) => c.toLowerCase() === value.toLowerCase())) return;
    block.shown_when = { ...block.shown_when, any_of: [...choices, value] };
  }
  function drop(v: string) {
    if (block.shown_when) block.shown_when = { ...block.shown_when, any_of: choices.filter((c) => c !== v) };
  }
</script>

{#if dropdowns.length > 0 || block.shown_when}
  <Field
    label={t('Shown')}
    hint={block.shown_when
      ? t('Hidden, not needed and not sent for any other choice. Blocks shown for different choices can sit one under the other: the rows of the hidden ones take no room.')
      : t('Always, or only for some choices of a dropdown: a Components box for each project.')}
  >
    <select value={block.shown_when?.block ?? ''} onchange={(e) => setOn(e.currentTarget.value)}>
      <option value="">{t('Always')}</option>
      {#each dropdowns as d (d.id)}
        <option value={d.id}>{t('Only for some choices of “{block}”', { block: blockName(d) })}</option>
      {/each}
      {#if block.shown_when && !on}<option value={block.shown_when.block}>{block.shown_when.block}</option>{/if}
    </select>
  </Field>
  {#if block.shown_when}
    {#if choices.length > 0}
      <ul class="chips" aria-label={t('Shown for')}>
        {#each choices as c (c)}
          <li>{c}<button type="button" aria-label={t('Remove {name}', { name: c })} onclick={() => drop(c)}>×</button></li>
        {/each}
      </ul>
    {/if}
    <ListParam
      connection={web?.connection_id ?? ''}
      param={t('Shown for')}
      from={web?.options_id}
      value=""
      adds
      hint={t('Add each choice that shows it.')}
      onchange={(v) => add(v)}
    />
  {/if}
{/if}

<style>
  .chips { list-style: none; margin: 0 0 6px; padding: 0; display: flex; flex-wrap: wrap; gap: 4px; }
  .chips li {
    display: inline-flex; align-items: center; gap: 4px; padding: 1px 4px 1px 8px; border-radius: 999px;
    border: 1px solid var(--border-strong); background: var(--surface-2); font-size: 12px;
  }
  .chips button { border: 0; background: transparent; padding: 0 4px; min-height: 0; line-height: 1; cursor: pointer; color: var(--quiet); }
  .chips button:hover { color: var(--text); }
</style>

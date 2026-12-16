<script lang="ts" module>
  import { msg } from '../../lib/i18n/index.svelte';
  import type { EditTool } from '../../lib/types';

  /** The tools of the window for each block, in the window's order (`EditTool` in core/layout). */
  const MARKS: { id: EditTool; label: string }[] = [
    { id: 'select', label: msg('Select') },
    { id: 'pen', label: msg('Draw') },
    { id: 'rect', label: msg('Square') },
    { id: 'ellipse', label: msg('Circle') },
    { id: 'arrow', label: msg('Arrow') },
    { id: 'text', label: msg('Text') },
  ];
  export const TOOLS_OF: Record<'screenshot' | 'video', { id: EditTool; label: string }[]> = {
    screenshot: [
      MARKS[0]!, { id: 'crop', label: msg('Crop') }, ...MARKS.slice(1),
      { id: 'hide', label: msg('Hide') }, { id: 'read', label: msg('Read text') },
    ],
    video: [
      { id: 'crop', label: msg('Crop') }, ...MARKS,
      { id: 'keys', label: msg('Keys') }, { id: 'clock', label: msg('Time') },
      { id: 'follow', label: msg('Follow window') }, { id: 'screenshot', label: msg('Take screenshot') },
    ],
  };
</script>

<script lang="ts">
  // The tools the window offers to change the screenshot or the recording: all on, each one a
  // click to turn off (and on again). A tool turned off is not shown in the window.
  import { t } from '../../lib/i18n/index.svelte';
  import Icon from '../../lib/components/Icon.svelte';
  import Field from '../../lib/components/Field.svelte';

  let { block }: { block: { type: 'screenshot' | 'video'; tools_off?: EditTool[]; keys?: boolean; clock?: boolean } } = $props();

  /** Keys and Time are offered only when the recording shows them: turned off above, they are gone. */
  const shown = (id: EditTool) => (id === 'keys' ? block.keys === true : id === 'clock' ? block.clock === true : true);
  const tools = $derived(TOOLS_OF[block.type].filter((x) => block.type !== 'video' || shown(x.id)));
  const all = $derived(TOOLS_OF[block.type]);
  const off = $derived((block.tools_off ?? []).filter((id) => tools.some((x) => x.id === id)));
  const icon = (id: EditTool) => (id === 'screenshot' ? 'camera' : id);

  function flip(id: EditTool) {
    const next = off.includes(id) ? off.filter((x) => x !== id) : [...off, id];
    // in the window's order, and nothing written while every tool is on
    const ordered = all.map((x) => x.id).filter((x) => next.includes(x));
    block.tools_off = ordered.length ? ordered : undefined;
  }
</script>

<Field label={t('Tools in the window')} hint={off.length ? t('{n} turned off: not shown in the window. Click one to offer it again.', { n: off.length }) : t('All offered. Click a tool to turn it off.')}>
  <div class="tools" role="group" aria-label={t('Tools in the window')}>
    {#each tools as x (x.id)}
      <button
        type="button"
        class="tool"
        class:off={off.includes(x.id)}
        aria-pressed={!off.includes(x.id)}
        title={off.includes(x.id) ? t('{tool}: turned off, click to offer it', { tool: t(x.label) }) : t('{tool}: offered, click to turn it off', { tool: t(x.label) })}
        onclick={() => flip(x.id)}
      >
        <Icon name={icon(x.id)} size={15} />
        <span>{t(x.label)}</span>
      </button>
    {/each}
  </div>
</Field>

<style>
  .tools { display: flex; flex-wrap: wrap; gap: 6px; }
  .tool {
    display: inline-flex; align-items: center; gap: 6px; padding: 4px 9px; font-size: 12.5px;
    border: 1px solid color-mix(in srgb, var(--accent) 55%, var(--border)); border-radius: 999px;
    background: color-mix(in srgb, var(--accent) 12%, transparent); color: var(--text);
  }
  .tool.off {
    border-color: var(--border); border-style: dashed; background: transparent; color: var(--quiet);
    text-decoration: line-through;
  }
</style>

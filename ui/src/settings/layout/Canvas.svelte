<script lang="ts">
  import { t, tn } from '../../lib/i18n/index.svelte';
  import { untrack } from 'svelte';
  import Icon from '../../lib/components/Icon.svelte';
  import { roleTag } from '../../lib/roles';
  import { buttonKind, kindStyle } from '../../lib/connector';
  import type { Block, ConnectionView, IssueView, Reach, Rect } from '../../lib/types';
  import { lineFor, type Line } from './reach';
  import {
    BLOCK_TYPES, COLUMNS, MAX_COLUMNS, MAX_SHARING_BUTTONS, MIN_COLUMNS, addBlock, canPlace, copyOf, isLocked,
    moveTo, pasteBlocks, removeBlock, resizeTo, rowsNeeded, typeLabel, usedColumns, type BlockType,
  } from './model';
  import { clipboard } from './clipboard.svelte';
  import { isShown, openTab, tabOf, type OpenTabs } from '../../lib/tabs';

  let {
    blocks = $bindable(),
    selected = $bindable(null),
    columns = $bindable(),
    issues = [],
    reach = {},
    connections = [],
    history = null,
    onstep,
  }: {
    blocks: Block[];
    selected: string | null;
    /** Columns in the grid: more make room on the side, for a wider window. */
    columns?: number;
    issues?: IssueView[];
    /** What each sharing button sends, by button id. */
    reach?: Record<string, Reach>;
    connections?: ConnectionView[];
    /** The layout's undo history: its two arrows lead the toolbar of the block chosen. */
    history?: { canUndo: boolean; canRedo: boolean } | null;
    onstep?: (back: boolean) => void;
  } = $props();

  const ROW = 40;
  const cols = $derived(Math.min(MAX_COLUMNS, Math.max(MIN_COLUMNS, columns ?? COLUMNS)));
  /** A column can go only while no block is in the last one. */
  const canNarrow = $derived(cols > MIN_COLUMNS && usedColumns(blocks) < cols);
  const canWiden = $derived(cols < MAX_COLUMNS);
  const GAP = 8;

  let grid = $state<HTMLDivElement>();
  const rows = $derived(rowsNeeded(blocks));
  /** The tab open in each Tabs block: its blocks are the ones drawn, and a block dropped in it joins it. */
  let open = $state<Record<string, number>>({});
  const opened = (): OpenTabs => open;
  /** The blocks drawn: the Tabs blocks under the blocks of their open tab. */
  const drawn = $derived(
    blocks.filter((b) => isShown(blocks, b.id, open)).sort((a, b) => Number(b.type === 'tabs') - Number(a.type === 'tabs')),
  );
  /** Selecting a block in a closed tab (from the list, or by its issues) opens its tab. */
  $effect(() => {
    const t = selected ? tabOf(blocks, selected) : null;
    if (t) untrack(() => { if (openTab(t.tabs, open) !== t.index) open[t.tabs.id] = t.index; });
  });

  // What is being dragged right now, if anything.
  type Drag =
    | { kind: 'move' | 'resize'; id: string; startX: number; startY: number; origin: Rect }
    | { kind: 'new'; type: BlockType; moved: boolean };
  let drag = $state<Drag | null>(null);
  let preview = $state<{ rect: Rect; valid: boolean } | null>(null);
  let pointer = $state({ x: 0, y: 0 });

  function pitch() {
    const box = grid!.getBoundingClientRect();
    const cellW = (box.width - GAP * (cols - 1)) / cols;
    return { box, x: cellW + GAP, y: ROW + GAP, cellW };
  }

  function clampRect(r: Rect): Rect {
    const w = Math.min(Math.max(1, r.w), cols);
    return { x: Math.min(Math.max(0, r.x), cols - w), y: Math.max(0, r.y), w, h: Math.max(1, r.h) };
  }

  function begin(e: PointerEvent, id: string, kind: 'move' | 'resize') {
    if (e.button !== 0) return;
    const b = blocks.find((k) => k.id === id);
    if (!b) return;
    e.preventDefault();
    e.stopPropagation();
    selected = id;
    // the press is kept from the page (no text selected while dragging), so the block takes the
    // focus itself: Delete, the arrows and Ctrl+C then act on it at once
    (e.currentTarget as HTMLElement | null)?.closest<HTMLElement>('.block')?.focus({ preventScroll: true });
    drag = { kind, id, startX: e.clientX, startY: e.clientY, origin: { ...b.rect } };
    preview = { rect: { ...b.rect }, valid: true };
    pointer = { x: e.clientX, y: e.clientY };
    listen();
  }

  function beginNew(e: PointerEvent, type: BlockType) {
    if (e.button !== 0) return;
    drag = { kind: 'new', type, moved: false };
    pointer = { x: e.clientX, y: e.clientY };
    preview = null;
    listen();
  }

  function listen() {
    window.addEventListener('pointermove', onMove);
    window.addEventListener('pointerup', onUp, { once: true });
    window.addEventListener('pointercancel', cancel, { once: true });
  }
  function unlisten() {
    window.removeEventListener('pointermove', onMove);
    window.removeEventListener('pointerup', onUp);
    window.removeEventListener('pointercancel', cancel);
  }

  function onMove(e: PointerEvent) {
    if (!drag || !grid) return;
    pointer = { x: e.clientX, y: e.clientY };
    const p = pitch();
    if (drag.kind === 'new') {
      drag.moved = true;
      const wanted = drag.type;
      const def = BLOCK_TYPES.find((b) => b.type === wanted)!;
      const inside =
        e.clientX >= p.box.left && e.clientX <= p.box.right && e.clientY >= p.box.top && e.clientY <= p.box.bottom;
      if (!inside) {
        preview = null;
        return;
      }
      const [w, h] = def.size;
      const x = Math.floor((e.clientX - p.box.left) / p.x);
      const y = Math.floor((e.clientY - p.box.top) / p.y);
      const rect = clampRect({ x, y, w, h });
      preview = { rect, valid: canPlace(blocks, rect, undefined, cols, { open: opened(), type: wanted }) };
      return;
    }
    const dx = Math.round((e.clientX - drag.startX) / p.x);
    const dy = Math.round((e.clientY - drag.startY) / p.y);
    const o = drag.origin;
    const rect = drag.kind === 'move'
      ? clampRect({ ...o, x: o.x + dx, y: o.y + dy })
      : clampRect({ ...o, w: Math.min(o.w + dx, cols - o.x), h: o.h + dy });
    preview = { rect, valid: canPlace(blocks, rect, drag.id, cols, { open: opened() }) };
  }

  function onUp() {
    const d = drag;
    const pv = preview;
    finish();
    if (!d) return;
    if (d.kind === 'new') {
      if (!d.moved) {
        // A click: put it in the first free spot.
        addAt(d.type);
      } else if (pv?.valid) {
        const added = addBlock(blocks, d.type, { x: pv.rect.x, y: pv.rect.y }, cols, opened());
        if (added) {
          blocks = added.blocks;
          selected = added.block.id;
        }
      }
      return;
    }
    if (pv?.valid) {
      const next = d.kind === 'move'
        ? moveTo(blocks, d.id, pv.rect.x, pv.rect.y, cols, opened())
        : resizeTo(blocks, d.id, pv.rect.w, pv.rect.h, cols, opened());
      if (next) blocks = next;
    }
  }

  function cancel() {
    finish();
  }
  function finish() {
    unlisten();
    drag = null;
    preview = null;
  }

  export function addAt(type: BlockType) {
    const added = addBlock(blocks, type, undefined, cols, opened());
    if (added) {
      blocks = added.blocks;
      selected = added.block.id;
    }
  }

  // ---- copy, paste, duplicate, delete: the selected block, by its buttons or their keys ----
  const picked = $derived(blocks.find((b) => b.id === selected) ?? null);
  const pickedLocked = $derived(picked ? isLocked(blocks, picked.id) : false);
  let note = $state('');
  function say(text: string) {
    note = text;
    setTimeout(() => { if (note === text) note = ''; }, 2500);
  }
  function copy(b: Block) {
    clipboard.set(copyOf(blocks, b.id));
    say(t('{name} copied: paste it here or in another layout.', { name: label(b) }));
  }
  function paste() {
    const c = clipboard.blocks;
    if (!c) return;
    const done = pasteBlocks(blocks, c, cols);
    if (!done) {
      say(t('A window has room for {MAX_SHARING_BUTTONS} sharing buttons. Remove one to add another.', { MAX_SHARING_BUTTONS }));
      return;
    }
    blocks = done.blocks;
    selected = done.block.id;
  }
  function duplicate(b: Block) {
    const done = pasteBlocks(blocks, copyOf(blocks, b.id), cols);
    if (!done) {
      say(t('A window has room for {MAX_SHARING_BUTTONS} sharing buttons. Remove one to add another.', { MAX_SHARING_BUTTONS }));
      return;
    }
    blocks = done.blocks;
    selected = done.block.id;
  }
  function remove(b: Block) {
    if (isLocked(blocks, b.id)) {
      say(t('{name} is in a locked tab: unlock the tab to remove it.', { name: label(b) }));
      return;
    }
    blocks = removeBlock(blocks, b.id);
    selected = null;
  }

  function onKey(e: KeyboardEvent, b: Block) {
    const mod = (e.ctrlKey || e.metaKey) && !e.altKey;
    const k = e.key.toLowerCase();
    if (mod && k === 'c') {
      e.preventDefault();
      copy(b);
      return;
    }
    if (mod && k === 'v') {
      e.preventDefault();
      paste();
      return;
    }
    if (mod && k === 'd') {
      e.preventDefault();
      duplicate(b);
      return;
    }
    const arrows: Record<string, [number, number]> = {
      ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1],
    };
    const step = arrows[e.key];
    if (step) {
      e.preventDefault();
      const next = e.shiftKey
        ? resizeTo(blocks, b.id, b.rect.w + step[0], b.rect.h + step[1], cols, opened())
        : moveTo(blocks, b.id, b.rect.x + step[0], b.rect.y + step[1], cols, opened());
      if (next) blocks = next;
    } else if (e.key === 'Delete' || e.key === 'Backspace') {
      e.preventDefault();
      remove(b);
    } else if (e.key === 'Escape') {
      selected = null;
    }
  }

  function label(b: Block): string {
    if (b.type === 'screenshot') return t('Screenshot');
    if (b.type === 'video') return t('Video');
    if (b.type === 'tabs') return t('Tabs');
    return b.type === 'sharing_button' ? b.label || t('Share') : b.title || typeLabel(b.type);
  }

  function worst(id: string): 'error' | 'warning' | 'debug' | null {
    const mine = issues.filter((i) => i.block_id === id);
    if (mine.some((i) => i.severity === 'error')) return 'error';
    if (mine.some((i) => i.severity === 'warning')) return 'warning';
    return mine.length ? 'debug' : null;
  }
  const count = (id: string) => issues.filter((i) => i.block_id === id).length;

  // The button whose reach the canvas shows: the selected one, or the only one there is. What it
  // cannot send is greyed out and says why, so the limit is seen where the block is.
  type Button = Extract<Block, { type: 'sharing_button' }>;
  const buttons = $derived(blocks.filter((b): b is Button => b.type === 'sharing_button'));
  const buttonsFull = $derived(buttons.length >= MAX_SHARING_BUTTONS);
  const shown = $derived.by((): Button | null => {
    const pick = buttons.find((b) => b.id === selected);
    if (pick) return pick;
    return buttons.length === 1 ? buttons[0]! : null;
  });
  const kindOf = (b: Button) => buttonKind(b.connection_id, connections);
  const lineOf = (b: Block): Line | null => {
    if (!shown || b.type === 'sharing_button') return null;
    const r = reach[shown.id]?.blocks.find((x) => x.block_id === b.id);
    return r ? lineFor(r, shown, kindOf(shown)) : null;
  };
  /** The short tag on the block; the whole sentence is in its tooltip and in the side panel. */
  const tag = (l: Line) => (l.state === 'cannot_send' ? t('✕ Cannot send') : l.state === 'sent' ? t('✓ Sent') : l.state === 'switched_off' ? t('– Left out') : t('– Not used'));

  const gridStyle = $derived(
    `grid-template-columns:repeat(${cols},minmax(0,1fr));grid-template-rows:repeat(${rows},${ROW}px);gap:${GAP}px;` +
      `min-width:${Math.round((560 * cols) / COLUMNS)}px;background-size:calc((100% + ${GAP}px) / ${cols}) ${ROW + GAP}px;`,
  );
  const cell = (r: Rect) => `grid-column:${r.x + 1} / span ${r.w};grid-row:${r.y + 1} / span ${r.h};`;
  const ghostType = $derived.by(() => {
    const d = drag;
    return d?.kind === 'new' ? BLOCK_TYPES.find((b) => b.type === d.type) : undefined;
  });
</script>

<div class="canvas">
  <div class="palette" role="toolbar" aria-label={t('Add a block')}>
    {#each BLOCK_TYPES as item (item.type)}
      <button
        type="button"
        class="chip"
        disabled={item.type === 'sharing_button' && buttonsFull}
        title={item.type === 'sharing_button' && buttonsFull
          ? t('A window has room for {MAX_SHARING_BUTTONS} sharing buttons. Remove one to add another.', { MAX_SHARING_BUTTONS })
          : t('{hint}. Click to add, or drag onto the grid.', { hint: item.hint })}
        onpointerdown={(e) => beginNew(e, item.type)}
        onkeydown={(e) => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); addAt(item.type); } }}
      ><span class="plus" aria-hidden="true">+</span>{item.label}</button>
    {/each}
  </div>

  <div class="actions" role="toolbar" aria-label={t('The block chosen')}>
    {#if history && onstep}
      <button type="button" class="act" aria-label={t('Undo')} title={t('Undo the last change (Ctrl+Z)')} disabled={!history.canUndo} onclick={() => onstep(true)}><Icon name="undo" size={14} /></button>
      <button type="button" class="act" aria-label={t('Redo')} title={t('Redo (Ctrl+Shift+Z)')} disabled={!history.canRedo} onclick={() => onstep(false)}><Icon name="redo" size={14} /></button>
    {/if}
    <button type="button" class="act" disabled={!picked} onclick={() => picked && copy(picked)} title={t('Copy (Ctrl+C)')}>
      <Icon name="copy" size={14} />{t('Copy')}
    </button>
    <button type="button" class="act" disabled={!clipboard.blocks} onclick={paste} title={t('Paste (Ctrl+V): at the first free place')}>
      <Icon name="paste" size={14} />{t('Paste')}
    </button>
    <button type="button" class="act" disabled={!picked} onclick={() => picked && duplicate(picked)} title={t('Duplicate (Ctrl+D)')}>
      <Icon name="duplicate" size={14} />{t('Duplicate')}
    </button>
    <button
      type="button"
      class="act danger"
      disabled={!picked || pickedLocked}
      onclick={() => picked && remove(picked)}
      title={pickedLocked ? t('In a locked tab: unlock the tab to remove it') : t('Delete (Delete key)')}
    >
      <Icon name="trash" size={14} />{t('Delete')}
    </button>
    {#if note}<span class="quiet note" aria-live="polite">{note}</span>{/if}
    <span class="cols" role="group" aria-label={t('Columns')}>
      <span class="quiet">{t('Columns:')}</span>
      <button
        type="button"
        class="step"
        disabled={!canNarrow}
        aria-label={t('Remove the last column')}
        title={canNarrow ? t('Remove the last column') : cols <= MIN_COLUMNS ? t('A layout has at least {MIN_COLUMNS} columns', { MIN_COLUMNS }) : t('Move the blocks out of the last column first')}
        onclick={() => (columns = cols - 1 === COLUMNS ? undefined : cols - 1)}
      >−</button>
      <span class="count-cols" aria-live="polite">{cols}</span>
      <button
        type="button"
        class="step"
        disabled={!canWiden}
        aria-label={t('Add a column on the side')}
        title={canWiden ? t('Add a column on the right side: the window opens wider') : t('A layout has at most {MAX_COLUMNS} columns', { MAX_COLUMNS })}
        onclick={() => (columns = cols + 1)}
      >＋</button>
    </span>
  </div>

  <div class="scroll">
    <div class="grid" bind:this={grid} style={gridStyle} class:dragging={drag !== null}>
      {#each drawn as b (b.id)}
        {@const w = worst(b.id)}
        {@const l = lineOf(b)}
        <!-- a group: its tabs, grip and handles are buttons in it; focused, the keys move it -->
        <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
        <div
          class="block {b.type}"
          data-name={`${typeLabel(b.type)}: ${label(b)}`}
          class:sharing={b.type === 'sharing_button'}
          class:greyed={l?.state === 'cannot_send' || l?.state === 'switched_off'}
          class:unused={l?.state === 'not_used'}
          class:selected={selected === b.id}
          class:fixed={isLocked(blocks, b.id)}
          class:lifted={drag && drag.kind !== 'new' && drag.id === b.id}
          class:err={w === 'error'}
          class:warn={w === 'warning'}
          class:dbg={w === 'debug'}
          style={cell(b.rect) + (b.type === 'sharing_button' ? kindStyle(kindOf(b)) : '')}
          role="group"
          aria-roledescription={t('block')}
          tabindex="0"
          aria-label={t('{type} block {name}, column {x}, row {y}, {w} by {h}. Arrow keys move it, Shift with arrows resizes it, Delete removes it.', { type: typeLabel(b.type), name: label(b), x: b.rect.x + 1, y: b.rect.y + 1, w: b.rect.w, h: b.rect.h }) + (l ? ` ${l.text}.` : '')}
          aria-current={selected === b.id ? 'true' : undefined}
          onpointerdown={(e) => begin(e, b.id, 'move')}
          onfocus={() => (selected = b.id)}
          onkeydown={(e) => onKey(e, b)}
        >
          <!-- One line, so a block a single row high still shows its title: the title shrinks first,
               the small (type) after it and the badges on the right stay visible. -->
          {#if b.type === 'tabs'}
            <!-- The names, on their side: a click opens the tab, to see and place its blocks. -->
            <div class="tabnames {b.side ?? 'top'}" role="tablist" aria-label={t('Tabs')}>
              {#each b.tabs as item, i (i)}
                <!-- a locked tab (locked in the block's properties) is greyed, and still opens -->
                <button
                  type="button"
                  role="tab"
                  class:locked={item.locked}
                  aria-selected={openTab(b, open) === i}
                  title={item.locked
                    ? t('{name} is locked: its blocks stay where they are, and none is dropped in it.', { name: item.name })
                    : tn('{name}: {n} block. Click to see it; a block dropped here goes in this tab.', t('{name}: {n} blocks. Click to see them; a block dropped here goes in this tab.'), (item.blocks ?? []).length, { name: item.name })}
                  onpointerdown={(e) => e.stopPropagation()}
                  onclick={() => { open[b.id] = i; selected = b.id; }}
                >{#if item.locked}<Icon name="lock" size={10} />{/if}{item.name || t('Tab {n}', { n: i + 1 })}</button>
              {/each}
            </div>
            <!-- A grip that stays over the blocks of its tabs: when one fills a tab, the Tabs block
                 can still be picked and moved. -->
            <button
              type="button"
              class="grip"
              tabindex="-1"
              aria-label={t('Move {label}', { label: label(b) })}
              title={t('Drag to move the tabs and their blocks; click to choose them')}
              onpointerdown={(e) => begin(e, b.id, 'move')}
            ><Icon name="move" size={14} /></button>
          {/if}
          <div class="line">
            <span class="name" title={label(b)}>{label(b)}</span>
            <span class="kind">({typeLabel(b.type).toLowerCase()})</span>
            {#if b.type === 'text' && roleTag(b.role)}<span class="tag">{roleTag(b.role)}</span>{/if}
            {#if b.shown_when}<span class="tag when" title={t('Shown only for: {choices}', { choices: b.shown_when.any_of.join(', ') })}>{b.shown_when.any_of.join(', ') || '–'}</span>{/if}
            {#if l}<span class="reach {l.state}" title={l.text}>{tag(l)}</span>{/if}
            {#if count(b.id)}<span class="count {w}" title={t('{count} to look at', { count: count(b.id) })}>{w === 'error' ? '✕' : w === 'warning' ? '!' : '?'} {count(b.id)}</span>{/if}
          </div>
          <button
            type="button"
            class="handle"
            tabindex="-1"
            aria-label={t('Resize {label}', { label: label(b) })}
            onpointerdown={(e) => begin(e, b.id, 'resize')}
          ></button>
        </div>
      {/each}
      {#if preview}
        <div class="ghost" class:bad={!preview.valid} style={cell(preview.rect)} aria-hidden="true"></div>
      {/if}
    </div>
  </div>

  {#if drag?.kind === 'new' && drag.moved && ghostType}
    <div class="follow" style="left:{pointer.x + 12}px;top:{pointer.y + 12}px" aria-hidden="true">{ghostType.label}</div>
  {/if}
</div>

<style>
  .canvas { display: grid; gap: 8px; min-width: 0; }
  .actions { display: flex; gap: 6px; align-items: center; flex-wrap: wrap; font-size: 13px; }
  .act { display: inline-flex; gap: 5px; align-items: center; padding: 2px 9px; font-size: 12.5px; min-height: 26px; }
  .act.danger:not(:disabled):hover { color: var(--err-text); border-color: var(--err); }
  .note { font-size: 12px; }
  /* A locked tab and its blocks are greyed: they open and can be chosen, not changed. */
  .tabnames button.locked { opacity: 0.6; display: inline-flex; align-items: center; gap: 3px; }
  .block.fixed { cursor: default; opacity: 0.6; filter: grayscale(0.6); }
  .block.fixed.selected { opacity: 0.8; }
  .block.fixed .handle { display: none; }
  /* narrow chips, so they hold on one line over a grid of a usual width (#170); a narrow window still wraps them,
     so every block stays in sight */
  .palette { display: flex; gap: 4px; align-items: center; flex-wrap: wrap; }
  .chip { display: inline-flex; gap: 3px; align-items: center; flex: none; padding: 2px 8px; border-radius: 999px; font-size: 12.5px; white-space: nowrap; touch-action: none; }
  /* the + of each block to add in the accent, the chip lighting up under the pointer (#194) */
  .plus { font-weight: 700; color: var(--accent-text); }
  .chip:not(:disabled):hover { border-color: var(--accent); background: color-mix(in srgb, var(--accent) 12%, var(--surface)); }
  .act:not(:disabled):hover { color: var(--accent-text); }
  .cols { margin-left: auto; display: inline-flex; align-items: center; gap: 4px; font-size: 13px; }
  .cols .step { width: 24px; height: 24px; padding: 0; display: inline-grid; place-items: center; }
  .count-cols { min-width: 2ch; text-align: center; font-variant-numeric: tabular-nums; font-weight: 600; }
  /* the grid is a well, below the section that holds it (#194) */
  .scroll { overflow: auto; border: 1px solid var(--border); border-radius: var(--radius); background: var(--sunken); padding: 10px; }
  .grid {
    display: grid; position: relative;
    /* Faint cell guides, so it is clear where blocks can go. */
    background-image:
      linear-gradient(to right, color-mix(in srgb, var(--text) 6%, transparent) 1px, transparent 1px),
      linear-gradient(to bottom, color-mix(in srgb, var(--text) 6%, transparent) 1px, transparent 1px);
    user-select: none;
  }
  .grid.dragging { cursor: grabbing; }
  .block {
    position: relative; display: flex; align-items: flex-start; gap: 2px;
    background: var(--surface); border: 1px solid var(--border-strong); border-radius: var(--radius-sm);
    padding: 6px 8px; overflow: hidden; cursor: grab; touch-action: none; min-width: 0;
  }
  .block.selected { border-color: var(--accent); box-shadow: 0 0 0 2px color-mix(in srgb, var(--accent) 35%, transparent); }
  .block:not(.selected):not(.sharing):hover { border-color: color-mix(in srgb, var(--accent) 60%, var(--border-strong)); }
  /* a block picked gives a small pop, a chip lifts under the pointer (#194) */
  @media (prefers-reduced-motion: no-preference) {
    :global(:root:not([data-motion='off'])) .block.selected { animation: pick 0.18s ease-out; }
    :global(:root:not([data-motion='off'])) .chip { transition: transform 0.12s ease, border-color 0.12s ease, background-color 0.12s ease; }
    :global(:root:not([data-motion='off'])) .chip:not(:disabled):hover { transform: translateY(-1px); }
  }
  @keyframes pick { from { transform: scale(0.97); } to { transform: scale(1); } }
  .block.lifted { opacity: 0.45; }
  /* A sharing button wears its destination's colour and outline; the label says where. */
  .block.sharing { background: var(--kind); color: var(--on-kind); border: 2px solid var(--kind-line); }
  .block.sharing .kind { color: inherit; opacity: 0.85; }
  .block.greyed { opacity: 0.55; border-style: dashed; background: var(--surface-2); }
  .block.unused { border-style: dashed; }
  .reach { flex: none; margin-left: auto; font-size: 10.5px; font-weight: 600; padding: 0 6px; border-radius: 999px; border: 1px solid var(--border-strong); white-space: nowrap; }
  .reach.sent { border-color: var(--ok); }
  .reach.cannot_send { border-color: var(--err); background: color-mix(in srgb, var(--err) 14%, transparent); }
  .reach.switched_off, .reach.not_used { color: var(--quiet); }
  .reach + .count { margin-left: 0; }
  .block.err { border-color: var(--err); }
  .block.warn { border-color: var(--warn); }
  .block.dbg { border-color: var(--dbg); }
  .block.selected.err, .block.selected.warn, .block.selected.dbg { box-shadow: 0 0 0 2px color-mix(in srgb, var(--accent) 35%, transparent); }
  .line { display: flex; gap: 6px; align-items: baseline; min-width: 0; width: 100%; padding-right: 10px; }
  /* the kind gives way first, then the name (#128) */
  .kind { font-size: 10px; color: var(--quiet); flex: 0 1000 auto; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .tag {
    flex: none; font-size: 11px; font-weight: 600; padding: 0 6px; border-radius: 999px; border: 1px solid var(--accent);
    background: color-mix(in srgb, var(--accent) 16%, transparent);
  }
  .tag.when { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; flex: 0 1 auto; border-style: dashed; }
  .count { flex: none; margin-left: auto; font-size: 11px; font-weight: 700; padding: 0 6px; border-radius: 999px; border: 1px solid var(--quiet); }
  .count.error { border-color: var(--err); background: color-mix(in srgb, var(--err) 16%, transparent); }
  .count.warning { border-color: var(--warn); background: color-mix(in srgb, var(--warn) 16%, transparent); }
  .count.debug { border-color: var(--dbg); background: color-mix(in srgb, var(--dbg) 16%, transparent); }
  .name { font-weight: 600; flex: 0 1 auto; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .screenshot, .video { background: repeating-linear-gradient(45deg, var(--surface), var(--surface) 10px, var(--surface-2) 10px, var(--surface-2) 20px); }
  .handle {
    position: absolute; right: 0; bottom: 0; width: 16px; height: 16px; padding: 0; border: 0;
    border-radius: 0; background: transparent; cursor: nwse-resize; touch-action: none;
  }
  .handle::after {
    content: ''; position: absolute; right: 3px; bottom: 3px; width: 8px; height: 8px;
    border-right: 2px solid var(--quiet); border-bottom: 2px solid var(--quiet);
  }
  .ghost {
    pointer-events: none; border: 2px dashed var(--accent); border-radius: var(--radius-sm);
    background: color-mix(in srgb, var(--accent) 14%, transparent);
  }
  .ghost.bad { border-color: var(--err); background: color-mix(in srgb, var(--err) 14%, transparent); }
  .follow {
    position: fixed; pointer-events: none; z-index: 10; padding: 2px 10px; border-radius: 999px;
    background: var(--accent); color: var(--on-accent); font-weight: 600; font-size: 12px;
  }
  /* A Tabs block lies under the blocks of its open tab. Its names stick out of its chosen side,
     like a binder's, over the blocks inside, so they are always there to click. */
  .block.tabs { overflow: visible; background: color-mix(in srgb, var(--surface) 55%, transparent); border-style: dashed; }
  .block.tabs .line { opacity: 0.8; margin-top: 10px; }
  .block:not(.tabs) { z-index: 1; }
  .tabnames { position: absolute; z-index: 2; display: flex; gap: 2px; }
  /* On the top edge, right, sticking out like the names: a Tabs block filled by a block is still
     picked and moved here, and it covers no block inside (it hid their "✓ Sent", 0.9.3). Once
     picked, its resize corner comes over them too (else the corner is the block's inside). */
  .grip {
    position: absolute; z-index: 2; top: -11px; right: 10px; width: 22px; height: 20px; padding: 0;
    display: grid; place-items: center; cursor: grab; touch-action: none;
    background: var(--surface); border: 1px solid var(--border-strong); border-radius: var(--radius-sm); color: var(--quiet);
  }
  .grip:hover, .block.tabs.selected .grip { color: var(--accent-text); border-color: var(--accent); }
  .block.tabs.lifted .grip { cursor: grabbing; }
  .tabnames.right ~ .grip { right: 18px; }
  .block.tabs.selected > .handle { z-index: 2; }
  .tabnames.top { top: -11px; left: 10px; }
  .tabnames.bottom { bottom: -11px; left: 10px; }
  .tabnames.left, .tabnames.right { flex-direction: column; top: 10px; }
  .tabnames.left { left: -11px; }
  .tabnames.right { right: -11px; }
  .tabnames.left button, .tabnames.right button { writing-mode: vertical-rl; padding: 6px 1px; max-height: 12ch; max-width: none; }
  .tabnames.left button { transform: rotate(180deg); }
  .tabnames button {
    padding: 0 8px; height: auto; font-size: 11.5px; line-height: 18px; border-radius: var(--radius-sm);
    max-width: 20ch; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; background: var(--surface);
  }
  .tabnames button[aria-selected='true'] { background: var(--accent); border-color: var(--accent); color: var(--on-accent); }
</style>

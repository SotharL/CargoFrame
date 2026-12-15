<script lang="ts">
  import { t, tn } from '../../lib/i18n/index.svelte';
  // A log viewer: one of the files the window offers, line by line. The search row shows only the
  // lines with its words in them (case aside); Copy all copies those. When the lines say when
  // they were written, the button at the start of the row turns it from a text search (the
  // magnifier) into a time search (the clock), which keeps the lines of a moment: during the
  // recording (or around the capture), or between two times (typed, or set from a line picked).
  // Both searches keep applying; the button shows a dot while the one not shown is on. The time of
  // each line is found by itself; for a log that writes it its own way, the person selects the
  // time in a line and its format is worked out from it (logInfer.ts), or writes it
  // ([YYYY-MM-DD HH:mm], logFormat.ts). A data rule can say it for the file it finds, and the last
  // one used for a file of that name comes back next time (logFormats.ts). While the clip plays,
  // the lines follow it: those written up to the moment shown, the newest coming in as it plays
  // (playhead.svelte.ts). A line picked is shown whole under the list, to read and copy. The
  // expand button opens it large, in the middle of the window (× or Escape closes it). Nothing
  // of it is sent: the files go as the Files blocks say.
  import Icon from '../../lib/components/Icon.svelte';
  import { untrack } from 'svelte';
  import type { Api } from '../../lib/ipc';
  import type { Block, LogText, SessionView } from '../../lib/types';
  import { formatSize } from '../values';
  import { matching, splitLines, type LogLine } from './logLines';
  import { during, hms, onDay, stamps, type Span } from './logTimes';
  import { COMMON_FORMATS, FORMAT_HELP, compile, example, isFormat } from './logFormat';
  import { formatFor, keepFormat, recentFormats, sameFile } from './logFormats';
  import { inferFormat } from './logInfer';
  import { playhead } from '../playhead.svelte';

  type LogViewBlock = Extract<Block, { type: 'log_view' }>;

  let {
    block,
    view,
    files,
    api,
  }: {
    block: LogViewBlock;
    view: SessionView;
    /** The ticked files of each Files block: they come first in the list. */
    files: Record<string, string[]>;
    api: Api | null;
  } = $props();

  /** The most lines drawn at once: the last ones that match. */
  const SHOWN = 2000;

  /** Every file the window offers, ticked ones first, each once. */
  const offered = $derived.by(() => {
    const ticked = Object.values(files).flat();
    const all = Object.values(view.files).flatMap((f) => f.entries.map((e) => e.path));
    return [...new Set([...ticked, ...all])];
  });

  let path = $state('');
  let loaded = $state<LogText | null>(null);
  let problem = $state('');
  let loading = $state(false);
  // the filter the layout starts it with; the person changes it from there
  let query = $state(untrack(() => block.filter ?? ''));
  let picked = $state<number | null>(null);
  let large = $state(false);
  let copied = $state<'line' | 'all' | null>(null);

  // The moment of the capture: the recording (a few seconds either side, as the clock and the log
  // may not agree to the second), or the minute before a screenshot.
  const MARGIN = 5_000;
  const recorded = $derived(view.video?.started_at_ms ? { from: view.video.started_at_ms, to: view.video.started_at_ms + view.video.duration_ms } : null);
  const moment = $derived<Span | null>(
    recorded
      ? { from: recorded.from - MARGIN, to: recorded.to + MARGIN }
      : view.captured_at_ms
        ? { from: view.captured_at_ms - 60_000, to: view.captured_at_ms + MARGIN }
        : null,
  );
  const day = $derived(view.video?.started_at_ms ?? view.captured_at_ms ?? Date.now());
  let utc = $state(untrack(() => block.utc === true));
  let when = $state<'all' | 'moment' | 'between'>(untrack(() => (block.during ? 'moment' : 'all')));
  /** Which search the row shows: the words (always at first, even when the block starts on the
   *  recording: the time search then applies, and the clock says so with its dot), or the time. */
  let mode = $state<'text' | 'time'>('text');
  let fromText = $state('');
  let toText = $state('');

  // start on the first ticked file (a log, if there is one)
  $effect(() => {
    if (path || offered.length === 0) return;
    path = offered.find((p) => /\.(log|txt)$/i.test(p)) ?? offered[0]!;
  });

  let latest = 0;
  $effect(() => {
    const p = path;
    if (!p || !api) return;
    const mine = ++latest;
    loading = true;
    problem = '';
    picked = null;
    api
      .readOfferedFile(view.session_id, p)
      .then((t) => mine === latest && (loaded = t))
      .catch((e) => mine === latest && ((loaded = null), (problem = String(e))))
      .finally(() => mine === latest && (loading = false));
  });

  const all = $derived<LogLine[]>(loaded ? splitLines(loaded.text) : []);
  /** The data rule that says how the file shown writes its time, if one found it. */
  const ruled = $derived(view.log_times?.find((t) => sameFile(path, t.file)) ?? null);
  /** How the lines write their time: the rule's, the block's, or the last one used for a file of
   *  this name; empty, it is found by itself. Set again for each file shown. */
  let formatText = $state('');
  $effect(() => {
    const p = path;
    if (!p) return;
    formatText = untrack(() => ruled?.format ?? (block.time_format?.trim() || formatFor(p) || ''));
  });
  const compiled = $derived(formatText.trim() ? compile(formatText) : null);
  const format = $derived(compiled && isFormat(compiled) ? compiled : null);
  const formatProblem = $derived(compiled && !isFormat(compiled) ? compiled.problem : '');
  const offeredFormats = $derived([...new Set([...(ruled ? [ruled.format] : []), ...recentFormats(), ...COMMON_FORMATS])]);
  /** A format that reads the file's times is kept for files of this name. */
  function formatChosen() {
    if (path && (!formatText.trim() || (format && timed))) keepFormat(path, formatText);
  }
  const times = $derived(stamps(all, day, utc, format));
  const timed = $derived(times.some((t) => t !== null));
  /** The part of the day kept, when the lines are kept by time. */
  const span = $derived.by<Span | null>(() => {
    if (when === 'moment') return moment;
    if (when === 'between') {
      const from = onDay(day, fromText);
      const to = onDay(day, toText);
      return from !== null && to !== null ? { from: Math.min(from, to), to: Math.max(from, to) + 999 } : null;
    }
    return null;
  });
  const byTime = $derived(timed && span ? during(all, times, span) : all);
  const found = $derived(matching(byTime, query));

  /** While the clip is watched, the lines follow it: those written up to the moment shown. */
  let follow = $state(true);
  const following = $derived(follow && timed && !!view.video && playhead.at !== null);
  const lines = $derived.by(() => {
    if (!following) return found;
    const until = playhead.at!;
    // the lines are mostly in time order: cut at the first written after the moment
    let end = found.length;
    for (let i = 0; i < found.length; i++) {
      const at = times[found[i]!.n - 1];
      if (at && at.at > until) {
        end = i;
        break;
      }
    }
    return found.slice(0, end);
  });
  // the newest line in sight as it comes in, unless the person scrolled up to read
  let list = $state<HTMLElement | null>(null);
  let atBottom = true;
  $effect(() => {
    void lines.length;
    if (following && list && atBottom) list.scrollTop = list.scrollHeight;
  });

  /** A time selected in a line: its format is worked out, and the lines are read with it. */
  let suggestion = $state<{ format: string; text: string } | null>(null);
  let editing = $state(false);
  function onSelect() {
    const sel = typeof window !== 'undefined' ? window.getSelection() : null;
    const text = sel?.toString().trim() ?? '';
    if (!text || text.includes('\n')) return;
    const f = inferFormat(text, day, utc);
    if (!f) {
      if (mode === 'time') problemTime = t('“{text}” does not look like a time: select the date and time of a line, as it is written.', { text });
      return;
    }
    problemTime = '';
    if (mode === 'time') useFormat(f);
    else suggestion = { format: f, text };
  }
  let problemTime = $state('');
  function useFormat(f: string) {
    formatText = f;
    suggestion = null;
    if (mode !== 'time') switchMode();
    if (path) keepFormat(path, f);
  }
  /** From or to the time of the line picked. */
  function fromLine(which: 'from' | 'to') {
    if (picked === null) return;
    const at = times[picked - 1];
    if (!at) return;
    when = 'between';
    if (which === 'from') fromText = hms(at.at);
    else toText = hms(at.at + Math.max(0, at.unit - 1));
    if (which === 'from' && !toText) toText = fromText;
    if (which === 'to' && !fromText) fromText = toText;
  }

  /** The time search starts on the moment of the capture, when there is one. */
  function switchMode() {
    mode = mode === 'text' ? 'time' : 'text';
    if (mode === 'time' && when === 'all' && moment) when = 'moment';
  }
  /** The search not shown is on: the button says so with a dot. */
  const otherOn = $derived(mode === 'text' ? !!(timed && span) : query.trim() !== '');

  /** Between two times: it starts on the moment of the capture, or on the file's own first and last. */
  function pickBetween() {
    const known = times.flatMap((t) => (t ? [t.at] : []));
    const from = moment?.from ?? known[0];
    const to = moment?.to ?? known[known.length - 1];
    if (!fromText && from !== undefined) fromText = hms(from);
    if (!toText && to !== undefined) toText = hms(to);
  }
  const shown = $derived(lines.length > SHOWN ? lines.slice(-SHOWN) : lines);
  const total = $derived(all.length);
  const pickedLine = $derived(picked === null ? null : (lines.find((l) => l.n === picked) ?? null));
  const words = $derived(query.trim().toLowerCase().split(/\s+/).filter(Boolean));

  /** A line cut into what matches the search and what does not, to mark the words. */
  function pieces(text: string): { t: string; hit: boolean }[] {
    if (words.length === 0) return [{ t: text, hit: false }];
    const lower = text.toLowerCase();
    const marks = new Array<boolean>(text.length).fill(false);
    for (const w of words) {
      for (let at = lower.indexOf(w); at >= 0; at = lower.indexOf(w, at + w.length)) marks.fill(true, at, at + w.length);
    }
    const out: { t: string; hit: boolean }[] = [];
    for (let i = 0; i < text.length; i++) {
      const last = out[out.length - 1];
      if (last && last.hit === marks[i]) last.t += text[i];
      else out.push({ t: text[i]!, hit: marks[i]! });
    }
    return out;
  }

  async function copy(text: string, what: 'line' | 'all') {
    try {
      await navigator.clipboard.writeText(text);
      copied = what;
      setTimeout(() => (copied = null), 1500);
    } catch {
      problem = t('The text could not be copied: select it and press Ctrl+C');
    }
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === 'Escape' && large) {
      e.preventDefault();
      large = false;
    }
  }

  /** The line under the lines: how many, which, and how their times were read. */
  const foot = $derived.by(() => {
    const words = query.trim();
    let main = words || (timed && span) || following ? t('{n} of {total} lines', { n: lines.length, total }) : tn('{n} line', '{n} lines', total);
    if (words) main += ' ' + t('with “{words}”', { words });
    if (timed && span) main += ', ' + t('written {from} to {to}', { from: hms(span.from), to: hms(span.to) });
    if (lines.length > SHOWN) main += ', ' + t('the last {n} shown', { n: SHOWN });
    if (following) main += ', ' + t('up to {time} in the clip', { time: hms(playhead.at!) });
    const notes = [main];
    if (loaded?.cut) notes.push(t('the end of a {size} file', { size: formatSize(loaded.size) }));
    if (!timed && (mode === 'time' || when !== 'all') && total > 0)
      notes.push(
        format
          ? t('no line has a time written as {example}, so every line shows', { example: example(format, day, utc) })
          : t('no times CargoFrame can read in this file, so every line shows'),
      );
    if (formatProblem && mode === 'time') notes.push(formatProblem);
    if (format && timed && mode === 'time')
      notes.push(
        ruled
          ? t('times read as {example} (data rule “{rule}”)', { example: example(format, day, utc), rule: ruled.rule })
          : t('times read as {example}', { example: example(format, day, utc) }),
      );
    return notes.join(' · ');
  });
</script>

<svelte:window onkeydown={onKey} />

{#if large}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="backdrop" onclick={() => (large = false)}></div>
{/if}
<div class="log" class:large data-content role="region" aria-label={block.title || t('Log')}>
  <div class="bar">
    <span class="title one-line" title={block.title}>{block.title}</span>
    {#if offered.length > 1}
      <select bind:value={path} aria-label={t('File to show')}>
        {#each offered as p (p)}<option value={p}>{p}</option>{/each}
      </select>
    {:else if offered.length === 1}
      <span class="quiet mono one" title={offered[0]}>{offered[0]}</span>
    {/if}
    <button
      type="button"
      class="small square"
      onclick={() => (large = !large)}
      aria-pressed={large}
      aria-label={large ? t('Close the large view') : t('Open large')}
      title={large ? t('Close (Escape)') : t('Open large')}
    >
      {#if large}
        <Icon name="close" size={15} />
      {:else}
        <Icon name="expand" size={15} />
      {/if}
    </button>
  </div>
  <div class="bar">
    <!-- one button: its icon is the search it turns to (the clock while the words are searched,
         the magnifier while the time is) -->
    <button
      type="button"
      class="mode"
      class:other={otherOn}
      onclick={switchMode}
      aria-label={mode === 'text' ? t('Search by time') : t('Search by text')}
      title={mode === 'text' ? t('Search by time') : t('Search by text')}
    >
      {#if mode === 'text'}
        <Icon name="clock" size={15} />
      {:else}
        <Icon name="search" size={15} />
      {/if}
    </button>
    {#if mode === 'text'}
      <input type="search" class="search" bind:value={query} placeholder={t('Show only lines with…')} aria-label={t('Show only the lines with these words')} />
    {:else}
      <select class="when" bind:value={when} onchange={() => when === 'between' && pickBetween()} aria-label={t('Lines written')}>
        <option value="all">{t('Written any time')}</option>
        {#if moment}
          <option value="moment">{t('{when} ({from} to {to})', { when: recorded ? t('During the recording') : t('Around the capture'), from: hms(moment.from), to: hms(moment.to) })}</option>
        {/if}
        <option value="between">{t('Written between…')}</option>
      </select>
      {#if when === 'between'}
        <input type="time" step="1" class="time" bind:value={fromText} aria-label={t('From')} />
        <span class="quiet">{t('to')}</span>
        <input type="time" step="1" class="time" bind:value={toText} aria-label={t('To')} />
      {/if}
      {#if editing || formatProblem}
        <input
          type="text"
          class="format mono"
          class:bad={!!formatProblem || (!!format && loaded && !timed)}
          bind:value={formatText}
          onchange={formatChosen}
          list={`formats-${block.id}`}
          placeholder={t('Time format: found by itself')}
          aria-label={t('How the lines write their time')}
          title={(ruled ? t('Set by the data rule “{rule}”.', { rule: ruled.rule }) + ' ' : '') + t('Write it the way the log does, e.g. [YYYY-MM-DD HH:mm]: {help}. Empty: found by itself.', { help: t(FORMAT_HELP) })}
          autocomplete="off"
          spellcheck="false"
        />
        <datalist id={`formats-${block.id}`}>
          {#each offeredFormats as f (f)}<option value={f}></option>{/each}
        </datalist>
      {:else}
        <button
          type="button"
          class="small chip mono"
          class:bad={!timed && total > 0}
          onclick={() => (editing = true)}
          title={t('Change how times are read')}
          aria-label={t('Change how times are read')}
        >{format ? example(format, day, utc) : timed ? t('Times found by themselves') : t('No time found')} ✎</button>
      {/if}
      <label class="utc quiet" title={t('The times written in this file are UTC, not this computer\'s time (Unreal Engine\'s logs are, by default)')}>
        <input type="checkbox" bind:checked={utc} /> UTC
      </label>
    {/if}
    <button type="button" class="small" disabled={lines.length === 0} onclick={() => copy(lines.map((l) => l.text).join('\n'), 'all')}>
      {copied === 'all' ? t('Copied') : query.trim() || (timed && span) ? tn('Copy {n} line', 'Copy {n} lines', lines.length) : t('Copy all')}
    </button>
  </div>
  {#if mode === 'time' && loaded}
    <p class="hint quiet" class:err={!!problemTime} role={problemTime ? 'alert' : undefined}>
      {problemTime || (timed ? t('Select the time in a line to read this log’s times that way. Pick a line to start or end there.') : t('Select the date and time in a line, as it is written: CargoFrame reads every line’s time that way.'))}
    </p>
  {/if}
  {#if suggestion}
    <div class="suggest" role="status">
      <span>{t('“{text}” is a time: read every line’s time that way ({format})?', { text: suggestion.text, format: suggestion.format })}</span>
      <button type="button" class="small" onclick={() => useFormat(suggestion!.format)}>{t('Read the times')}</button>
      <button type="button" class="small square" aria-label={t('Close')} onclick={() => (suggestion = null)}><Icon name="close" size={13} /></button>
    </div>
  {/if}
  {#if view.video && timed}
    <label class="follow quiet" title={t('While the clip plays, show the lines written up to the moment shown, the newest coming in as it plays.')}>
      <input type="checkbox" bind:checked={follow} />
      {following ? t('Following the clip: {time}', { time: hms(playhead.at!) }) : t('Follow the clip as it plays')}
    </label>
  {/if}
  {#if offered.length === 0}
    <p class="quiet note">{t('No file to show: the Files blocks of this capture list none.')}</p>
  {:else if problem}
    <p class="quiet note" role="alert">{problem}</p>
  {:else if loading && !loaded}
    <p class="quiet note">{t('Reading the file…')}</p>
  {:else if loaded}
    <!-- a line is picked with a click; text selected in it (a time) is read as the time format -->
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
    <ol
      class="lines mono"
      aria-label={t('Lines')}
      bind:this={list}
      onmouseup={onSelect}
      onscroll={(e) => { const l = e.currentTarget; atBottom = l.scrollTop + l.clientHeight >= l.scrollHeight - 24; }}
    >
      {#each shown as l (l.n)}
        <li class:on={picked === l.n}>
          <div
            class="line"
            role="button"
            tabindex="0"
            aria-pressed={picked === l.n}
            onclick={() => { if (!window.getSelection()?.toString()) picked = picked === l.n ? null : l.n; }}
            onkeydown={(e) => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); picked = picked === l.n ? null : l.n; } }}
          >
            <span class="n" aria-hidden="true">{l.n}</span>
            <span class="t">{#each pieces(l.text) as p, i (i)}{#if p.hit}<mark>{p.t}</mark>{:else}{p.t}{/if}{/each}</span>
          </div>
        </li>
      {:else}
        <li class="quiet note">{query.trim() ? t('No line has these words.') : timed && span ? t('No line was written then.') : t('The file is empty.')}</li>
      {/each}
    </ol>
    <p class="quiet foot">
      {foot}
    </p>
    {#if pickedLine}
      <div class="picked" role="group" aria-label={t('Line {n}', { n: pickedLine.n })}>
        <pre class="mono selectable">{pickedLine.text}</pre>
        <div class="actions">
          <button type="button" class="small" onclick={() => copy(pickedLine.text, 'line')}>{copied === 'line' ? t('Copied') : t('Copy line')}</button>
          {#if mode === 'time' && times[pickedLine.n - 1]}
            <button type="button" class="small" onclick={() => fromLine('from')}>{t('Start here')}</button>
            <button type="button" class="small" onclick={() => fromLine('to')}>{t('End here')}</button>
          {/if}
        </div>
      </div>
    {/if}
  {/if}
</div>

<style>
  /* a column: the bars (the time one only when the lines have times), the lines taking the rest */
  /* in its block it has no background of its own; opened large, it is a panel in the middle of
     the window, never taller than it, so the picked line under the list always shows */
  .log { display: flex; flex-direction: column; gap: 4px; height: 100%; min-height: 0; }
  .log.large {
    position: fixed; z-index: 50; inset: 0; margin: auto; box-sizing: border-box;
    width: min(1100px, calc(100vw - 32px)); height: calc(100vh - 32px);
    padding: 12px; background: var(--surface); border: 1px solid var(--border-strong);
    border-radius: var(--radius); box-shadow: 0 8px 40px rgb(0 0 0 / 0.35);
  }
  .backdrop { position: fixed; inset: 0; z-index: 49; background: rgb(0 0 0 / 0.35); }
  .square { width: 28px; height: 26px; padding: 0; display: grid; place-items: center; flex: none; }
  .bar { display: flex; gap: 6px; align-items: center; min-width: 0; }
  .title { font-weight: 600; font-size: 13px; }
  .bar select { min-width: 0; flex: 1; font-size: 12.5px; }
  .one { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 12px; }
  .search { flex: 1; min-width: 0; font-size: 13px; }
  .bar select.when { flex: 0 1 auto; min-width: 0; }
  .mode { position: relative; flex: none; width: 28px; height: 26px; padding: 0; display: grid; place-items: center; }
  /* the search not shown is on */
  .mode.other::after {
    content: ''; position: absolute; top: 3px; right: 3px; width: 6px; height: 6px; border-radius: 50%; background: var(--accent);
  }
  .time { font-size: 12.5px; padding: 1px 4px; }
  .format { flex: 1 1 120px; min-width: 90px; max-width: 220px; font-size: 12px; padding: 2px 6px; }
  .format.bad { border-color: var(--err); }
  .utc { display: inline-flex; gap: 4px; align-items: center; font-size: 12px; margin-left: auto; white-space: nowrap; }
  .small { padding: 2px 8px; font-size: 12.5px; white-space: nowrap; }
  .lines {
    margin: 0; padding: 0; list-style: none; overflow: auto; min-height: 0; flex: 1 1 auto; font-size: 12px;
    border: 1px solid var(--border); border-radius: var(--radius-sm); background: var(--surface-2);
  }
  .line { display: flex; gap: 8px; width: 100%; box-sizing: border-box; text-align: left; padding: 0 6px; cursor: text; white-space: pre; user-select: text; -webkit-user-select: text; }
  .line:focus-visible { outline: 2px solid var(--accent); outline-offset: -2px; }
  .chip { flex: 0 1 auto; min-width: 0; max-width: 240px; overflow: hidden; text-overflow: ellipsis; }
  .chip.bad { border-color: var(--err); }
  .hint { margin: 0; font-size: 11.5px; }
  .hint.err { color: var(--err-text); }
  .suggest { display: flex; gap: 6px; align-items: center; font-size: 12.5px; padding: 4px 6px; border-radius: var(--radius-sm); background: color-mix(in srgb, var(--accent) 12%, var(--surface)); }
  .suggest span { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .follow { display: inline-flex; gap: 6px; align-items: center; font-size: 12px; }
  .actions { display: flex; flex-direction: column; gap: 4px; flex: none; }
  .line:hover { background: color-mix(in srgb, var(--accent) 8%, transparent); }
  .on .line { background: color-mix(in srgb, var(--accent) 20%, transparent); }
  .n { color: var(--quiet); min-width: 4ch; text-align: right; user-select: none; }
  .t { overflow: hidden; text-overflow: ellipsis; }
  mark { background: color-mix(in srgb, #ffd400 55%, transparent); color: inherit; border-radius: 2px; }
  .foot { margin: 0; font-size: 11.5px; }
  .picked { display: flex; gap: 6px; align-items: flex-start; flex: none; }
  .picked pre {
    flex: 1; margin: 0; padding: 6px 8px; max-height: 8em; overflow: auto; font-size: 12px; white-space: pre-wrap; overflow-wrap: anywhere;
    border: 1px solid var(--border-strong); border-radius: var(--radius-sm); background: var(--surface-2);
  }
  .note { margin: 0; padding: 6px; font-size: 12.5px; }
</style>

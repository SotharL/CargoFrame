<script lang="ts" module>
  /** A text over the recording as the share uploads it: each line's time, and its pictures
   *  (a blank one first, then one per line). */
  export type DrawnLayer = { times: [number, number][]; pictures: Blob[] };
</script>

<script lang="ts">
  import { clearPlayhead, movePlayhead } from '../playhead.svelte';
  import { t } from '../../lib/i18n/index.svelte';
  import { onDestroy, onMount, tick as settled, untrack } from 'svelte';
  import { getApi } from '../../lib/ipc';
  import type { ClipEdit, EditTool, KeyLine, VideoClipInfo } from '../../lib/types';
  import { formatSize } from '../values';
  import TrimStrip from './TrimStrip.svelte';
  import CropBox from './CropBox.svelte';
  import MarkCanvas, { type MarkTool } from './MarkCanvas.svelte';
  import PlayerControls from './PlayerControls.svelte';
  import StylePicker from '../editor/StylePicker.svelte';
  import Icon from '../../lib/components/Icon.svelte';
  import { COLORS, THICKNESS, canRedo, canUndo, clearAll, emptyState, redo, undo, type EditorState, type TextStyle, type Thickness } from '../editor/model';
  import { containRect } from './contain';
  import { drawMarks } from './drawMark';
  import { stepRate } from './player';
  import { CLOCK_START, KEY_START, clockLines, drawKeys, lineAt, placeAt } from './keyLayer';
  import TextOverlay from './TextOverlay.svelte';

  /**
   * `edit` is what the person chose: the part to keep and perhaps an area to crop to. It is
   * `null` while nothing is changed, which is what the share sends along as "send it as it is".
   */
  let {
    info,
    edit = $bindable(null),
    clockShown = false,
    onshot,
    off = [],
  }: {
    info: VideoClipInfo;
    edit?: ClipEdit | null;
    /** The time shows over the clip from the start (the layout's Video block asks for it). */
    clockShown?: boolean;
    /** Given when the layout has a screenshot block: the button takes the frame on screen for it. */
    onshot?: (frame: Blob) => void;
    /** The tools the layout turned off (all are on by default). */
    off?: EditTool[];
  } = $props();
  const on = (tool: EditTool) => !off.includes(tool);

  type Box = { x: number; y: number; w: number; h: number };

  const total = $derived(info.duration_ms / 1000);
  let url = $state<string | null>(null);
  let problem = $state('');
  let cannotPlay = $state(false);
  let player = $state<HTMLVideoElement | null>(null);
  let stage = $state<HTMLElement | null>(null);
  let space = $state({ w: 0, h: 0 });
  let now = $state(0);
  let start = $state(0);
  // The block is made again for each capture, so the recording's length is read once.
  let end = $state(untrack(() => info.duration_ms / 1000));

  let playing = $state(false);
  let rate = $state(1);
  let volume = $state(1);
  let muted = $state(false);
  let fullscreen = $state(false);
  let hot = $state(false);
  let shotProblem = $state('');

  /**
   * One tool has the mouse at a time. Crop shows the whole picture with its box; the other
   * tool, and playing, work on the picture as it will be sent (so on the cropped one).
   */
  let mode = $state<'none' | 'crop' | 'mark'>('none');
  /** The area to keep, in the recording's own pixels. It is live: what the box shows is what is sent. */
  // a continuous recording of the whole screen starts on the window that was in focus
  let crop = $state<Box | null>(untrack(() => (info.crop ? { ...info.crop } : null)));
  let cropBefore: Box | null = null;
  /** The marks drawn over the recording, and the tool, colour and size they are drawn with. */
  let marks = $state<EditorState>(emptyState());
  // a circle first, or the first tool the layout left on
  let markTool = $state<MarkTool>(untrack(() => (off.includes('ellipse') ? (off.includes('pen') ? 'select' : 'pen') : 'ellipse')));
  let markColor = $state(COLORS[0]!);
  let markThickness = $state<Thickness>('medium');
  let markText = $state<TextStyle>({ bold: true, italic: false, box: false });
  let markCanvas = $state<ReturnType<typeof MarkCanvas>>();
  const markOn = $derived(marks.annotations.length > 0);

  /** The crop follows the recorded window as it was moved (the places the capture noted). */
  // the block is made again for each capture, so these are read once
  const canFollow = untrack(() => (info.follow?.length ?? 0) > 1 && !!info.crop);
  let followOn = $state(canFollow);
  /** The keys pressed show over the clip, where the person put them (parts of the picture). */
  const hasKeys = untrack(() => (info.keys?.length ?? 0) > 0);
  let keysOn = $state(hasKeys);
  let keysAt = $state({ ...KEY_START });
  const showKeys = $derived(keysOn && hasKeys);
  /** The time of each moment, on this computer's clock, when the capture knows when it started. */
  const clock = untrack(() => (info.started_at_ms ? clockLines(info.started_at_ms, info.duration_ms) : []));
  const clockFirst = untrack(() => clock.length > 0 && clockShown);
  let clockOn = $state(clockFirst);
  let clockAt = $state({ ...CLOCK_START });

  const kept = $derived(Math.max(0, end - start));
  const wholeClip = $derived(start <= 0 && end >= total && crop === null && !markOn && !showKeys && !clockOn);
  /** Nothing changed from how the window opened: Reset edits has nothing to do. */
  const pristine = $derived(
    start <= 0 &&
      end >= total &&
      !markOn &&
      followOn === canFollow &&
      keysOn === hasKeys &&
      keysAt.fx === KEY_START.fx &&
      keysAt.fy === KEY_START.fy &&
      clockOn === clockFirst &&
      clockAt.fx === CLOCK_START.fx &&
      clockAt.fy === CLOCK_START.fy &&
      JSON.stringify(crop) === JSON.stringify(info.crop ?? null),
  );

  /** The size of the picture as it is sent: the crop, or the whole recording (made even). */
  const sent = $derived(crop ? { w: crop.w, h: crop.h } : { w: info.width & ~1, h: info.height & ~1 });

  $effect(() => {
    edit = wholeClip
      ? null
      : {
          start_ms: Math.round(start * 1000),
          end_ms: end >= total ? null : Math.round(end * 1000),
          crop: crop ? { ...crop } : null,
          mark: markOn,
          // said only when on, so a plain edit stays as it was
          ...(followOn && crop ? { follow: true } : {}),
          ...(showKeys ? { keys: { x: Math.round(keysAt.fx * sent.w), y: Math.round(keysAt.fy * sent.h) } } : {}),
          ...(clockOn ? { clock: { x: Math.round(clockAt.fx * sent.w), y: Math.round(clockAt.fy * sent.h) } } : {}),
        };
  });

  /** Where the crop is at this moment: it moves with the window when it follows it. */
  const liveCrop = $derived<Box | null>(crop && followOn && info.follow ? { ...crop, ...placeAt(info.follow, now * 1000) } : crop);
  /** The line of keys showing now. */
  const keyLine = $derived(showKeys ? lineAt(info.keys, now * 1000) : null);
  const clockLine = $derived(clockOn ? lineAt(clock, now * 1000) : null);

  // What is on screen: the whole picture while the crop box is being set, else the part that
  // will be sent. The picture is laid out so that part fills the space, and the rest is clipped.
  const visible = $derived<Box>(mode === 'crop' || !liveCrop ? { x: 0, y: 0, w: info.width, h: info.height } : liveCrop);
  const shown = $derived(containRect(space, visible.w, visible.h));
  const k = $derived(shown.w > 0 ? shown.w / visible.w : 0);

  const even = (n: number) => Math.round(n / 2) * 2;
  /** Crop as on a screenshot: drag over the picture to draw the part to keep, then apply. */
  function startCrop() {
    markCanvas?.commitText();
    // a crop set by hand stays where it is put: it starts from where the window is now
    if (followOn && liveCrop) crop = { ...liveCrop };
    followOn = false;
    cropBefore = crop ? { ...crop } : null;
    mode = 'crop';
    // the keys of the crop (Enter applies, Escape cancels) go to the picture, not the button
    void settled().then(() => stage?.focus());
  }
  /** Follow the window again, from the crop the capture started with. */
  function toggleFollow() {
    if (followOn) {
      if (liveCrop) crop = { ...liveCrop };
      followOn = false;
    } else if (info.crop) {
      crop = { ...info.crop };
      followOn = true;
    }
  }
  /** For the keyboard, or to start from something: a box in the middle, a little smaller than the picture. */
  function middleBox() {
    const w = even(info.width * 0.8);
    const h = even(info.height * 0.8);
    crop = { x: even((info.width - w) / 2), y: even((info.height - h) / 2), w, h };
  }
  const applyCrop = () => (mode = 'none');
  function cancelCrop() {
    crop = cropBefore;
    mode = 'none';
  }
  /** Back to the whole capture. */
  const resetCrop = () => {
    crop = null;
    followOn = false;
    if (mode === 'crop') mode = 'none';
  };
  const startMark = () => (mode = 'mark');
  function doneMark() {
    markCanvas?.commitText();
    mode = 'none';
  }
  function removeMarks() {
    markCanvas?.forget();
    marks = clearAll(marks);
    if (mode === 'mark') mode = 'none';
  }
  /** The texts over the recording the share uploads, by name (each line's time, and its
   *  pictures: a blank one first, then one per line); `null` for one not shown. */
  export async function exportLayers(): Promise<{ keys: DrawnLayer | null; clock: DrawnLayer | null }> {
    const drawn = async (lines: readonly KeyLine[]): Promise<DrawnLayer> => ({
      times: lines.map((l) => [l.from_ms, l.to_ms]),
      pictures: await drawKeys(lines, sent.h),
    });
    return {
      keys: showKeys && info.keys ? await drawn(info.keys) : null,
      clock: clockOn ? await drawn(clock) : null,
    };
  }

  /** The picture of the marks the share uploads, or `null` while there are none. */
  export async function exportMark(): Promise<Blob | null> {
    markCanvas?.commitText();
    return marks.annotations.length > 0 ? drawMarks(info.width, info.height, marks.annotations) : null;
  }
  const MARK_TOOLS: { tool: MarkTool; label: string; title: string }[] = [
    { tool: 'select', label: t('Select'), title: t('Select: click a mark to move it; drag a corner to stretch it, with Ctrl to keep its shape; Delete removes it') },
    { tool: 'pen', label: t('Draw'), title: t('Draw') },
    { tool: 'rect', label: t('Square'), title: t('Square') },
    { tool: 'ellipse', label: t('Circle'), title: t('Circle') },
    { tool: 'arrow', label: t('Arrow'), title: t('Arrow') },
    { tool: 'text', label: t('Text'), title: t('Text') },
  ].filter((x) => on(x.tool as EditTool)) as { tool: MarkTool; label: string; title: string }[];

  // The player's own controls are not used, so nothing else changes these.
  $effect(() => {
    if (!player) return;
    player.playbackRate = rate;
    player.volume = volume;
    player.muted = muted;
  });

  // The picture is laid out from the size of its space, which exists once the recording does.
  $effect(() => {
    const el = stage;
    if (!el) return;
    const measure = () => (space = { w: el.clientWidth, h: el.clientHeight });
    measure();
    if (typeof ResizeObserver === 'undefined') return;
    const watch = new ResizeObserver(measure);
    watch.observe(el);
    return () => watch.disconnect();
  });

  onMount(() => {
    getApi()
      .then((api) => api.getSessionClip())
      // a block gone before the clip came makes no address that nothing would let go
      .then((blob) => { if (!gone) url = URL.createObjectURL(blob); })
      .catch((e) => (problem = String(e)));
    const changed = () => (fullscreen = document.fullscreenElement === stage);
    document.addEventListener('fullscreenchange', changed);
    return () => document.removeEventListener('fullscreenchange', changed);
  });
  let gone = false;
  onDestroy(() => {
    gone = true;
    clearPlayhead();
    if (url) URL.revokeObjectURL(url);
    if (typeof document !== 'undefined' && document.fullscreenElement === stage) void document.exitFullscreen?.();
  });

  function seek(secs: number) {
    if (!player) return;
    player.currentTime = secs;
    now = secs;
  }
  /** Playing stays inside the part that is kept: it stops at the end and starts again from the start. */
  function tick() {
    if (!player) return;
    now = player.currentTime;
    if (now >= end && !player.paused) {
      player.pause();
      seek(end);
    }
  }
  function played() {
    if (player && (player.currentTime < start || player.currentTime >= end - 0.05)) seek(start);
    watched = true;
  }
  // Once played, the log viewers follow the clip: the moment shown, as the computer's clock said
  let watched = $state(false);
  $effect(() => {
    if (watched && info.started_at_ms) movePlayhead(info.started_at_ms + now * 1000, playing);
  });
  // while it plays, the keys and a following crop keep up with every picture
  $effect(() => {
    if (!playing || !player || typeof requestAnimationFrame === 'undefined') return;
    let id = requestAnimationFrame(function step() {
      tick();
      id = requestAnimationFrame(step);
    });
    return () => cancelAnimationFrame(id);
  });
  function playOrPause() {
    if (!player) return;
    if (player.paused) void player.play();
    else player.pause();
  }
  function stop() {
    player?.pause();
    seek(start);
  }
  function toggleMute() {
    muted = !muted;
    // coming back from silence at volume 0 would stay silent
    if (!muted && volume === 0) volume = 0.5;
  }
  function setVolume(v: number) {
    volume = v;
    muted = v === 0;
  }
  function toggleFullscreen() {
    if (!stage) return;
    if (document.fullscreenElement === stage) void document.exitFullscreen?.();
    else void stage.requestFullscreen?.()?.catch?.(() => {});
  }
  function onStageKey(e: KeyboardEvent) {
    // while cropping, Enter applies and Escape puts the crop back as it was
    if (mode === 'crop' && (e.key === 'Enter' || e.key === 'Escape')) {
      e.preventDefault();
      e.stopPropagation();
      if (e.key === 'Enter' && crop) applyCrop();
      else if (e.key === 'Escape') cancelCrop();
      return;
    }
    // only when the picture itself has focus: the handles and boxes use the arrow keys
    if (e.target !== e.currentTarget || e.ctrlKey || e.metaKey || e.altKey) return;
    const key = e.key.toLowerCase();
    // with Select, the arrows move the mark picked
    if (mode === 'mark' && markTool === 'select' && key.startsWith('arrow')) return;
    if (key === ' ' || key === 'k') playOrPause();
    else if (key === 'f') toggleFullscreen();
    else if (key === 'm' && info.audio) toggleMute();
    else if (key === 'arrowleft') seek(Math.max(start, now - 1));
    else if (key === 'arrowright') seek(Math.min(end, now + 1));
    else return;
    e.preventDefault();
  }

  /** The frame on screen, whole (not cropped), at the recording's own size. */
  async function takeShot() {
    if (!player || !onshot) return;
    shotProblem = '';
    try {
      const canvas = document.createElement('canvas');
      canvas.width = info.width;
      canvas.height = info.height;
      canvas.getContext('2d')!.drawImage(player, 0, 0, info.width, info.height);
      const frame = await new Promise<Blob | null>((done) => canvas.toBlob(done, 'image/png'));
      if (!frame) throw new Error('empty');
      onshot(frame);
    } catch {
      shotProblem = t('This window could not take a picture from the recording.');
    }
  }

  /** Back to how the window opened: all of it, the crop it started with, the keys where they were. */
  function resetEdits() {
    start = 0;
    end = total;
    crop = info.crop ? { ...info.crop } : null;
    followOn = canFollow;
    keysOn = hasKeys;
    keysAt = { ...KEY_START };
    clockOn = clockFirst;
    clockAt = { ...CLOCK_START };
    markCanvas?.forget();
    marks = clearAll(marks);
    mode = 'none';
  }
</script>

<div class="clip">
  {#if !problem}
    <!-- The tools sit above the picture, as on a screenshot; icons, so they take one short row. -->
    <div class="bar" role="toolbar" aria-label={t('Recording tools')}>
      {#if on('crop')}
        <button type="button" class="tool" aria-label={crop && mode !== 'crop' ? t('Edit crop') : t('Crop')} title={crop && mode !== 'crop' ? t('Edit crop') : t('Crop: keep a part of the picture')} aria-pressed={mode === 'crop'} onclick={() => (mode === 'crop' ? applyCrop() : startCrop())}>
          <Icon name="crop" />
        </button>
      {/if}
      {#if MARK_TOOLS.length}
        <button type="button" class="tool" aria-label={markOn && mode !== 'mark' ? t('Edit marks') : t('Mark')} title={markOn && mode !== 'mark' ? t('Edit marks') : t('Mark: draw on the recording')} aria-pressed={mode === 'mark'} onclick={() => (mode === 'mark' ? doneMark() : startMark())}>
          <Icon name="pen" />
        </button>
      {/if}
      {#if mode === 'crop'}
        <span class="sep" aria-hidden="true"></span>
        {#if !crop}<button type="button" class="small" onclick={middleBox}>{t('Start from the middle')}</button>{/if}
        <button type="button" class="small primary" onclick={applyCrop} disabled={!crop}>{t('Apply crop')}</button>
        <button type="button" class="small" onclick={cancelCrop}>{t('Cancel')}</button>
        <span class="quiet hint">{crop ? t('Drag the box or its corner, or draw a new one') : t('Drag over the picture to choose the part to keep')}</span>
      {:else if mode === 'mark'}
        <span class="sep" aria-hidden="true"></span>
        <span class="tools" role="toolbar" aria-label={t('Marks on the recording')} data-mark-tools>
          {#each MARK_TOOLS as item (item.tool)}
            <button type="button" class="tool" aria-label={item.label} title={item.title} aria-pressed={markTool === item.tool} onmousedown={(e) => e.preventDefault()} onclick={() => { markCanvas?.commitText(); markTool = item.tool; }}>
              <Icon name={item.tool} />
            </button>
          {/each}
          {#if markTool === 'text'}
            <button type="button" class="tool letter" aria-label={t('Bold')} title={t('Bold')} aria-pressed={!!markText.bold} onmousedown={(e) => e.preventDefault()} onclick={() => (markText.bold = !markText.bold)}><b>B</b></button>
            <button type="button" class="tool letter" aria-label={t('Italic')} title={t('Italic')} aria-pressed={!!markText.italic} onmousedown={(e) => e.preventDefault()} onclick={() => (markText.italic = !markText.italic)}><i>I</i></button>
            <button type="button" class="tool" aria-label={t('On a box')} title={t('On a box: readable on any picture')} aria-pressed={!!markText.box} onmousedown={(e) => e.preventDefault()} onclick={() => (markText.box = !markText.box)}><Icon name="onBox" /></button>
          {/if}
          {#if markTool !== 'select'}<StylePicker colors={COLORS} thicknesses={THICKNESS} bind:color={markColor} bind:thickness={markThickness} />{/if}
          <button type="button" class="tool" aria-label={t('Undo')} title={t('Undo')} disabled={!canUndo(marks)} onclick={() => { markCanvas?.forget(); marks = undo(marks); }}><Icon name="undo" /></button>
          <button type="button" class="tool" aria-label={t('Redo')} title={t('Redo')} disabled={!canRedo(marks)} onclick={() => { markCanvas?.forget(); marks = redo(marks); }}><Icon name="redo" /></button>
          {#if markOn}<button type="button" class="tool" aria-label={t('Remove marks')} title={t('Remove marks')} onclick={removeMarks}><Icon name="eraser" /></button>{/if}
        </span>
        <button type="button" class="small primary" onclick={doneMark}>{t('Done')}</button>
        <span class="quiet hint">{markTool === 'text' ? t('Click to write, click a text to change it') : markTool === 'select' ? t('Click a mark, then drag it or a corner (Ctrl keeps its shape)') : t('Drag on the picture')}</span>
      {:else}
        {#if hasKeys && on('keys')}
          <button type="button" class="tool" aria-label={t('Keys')} title={t('The keys pressed while it recorded')} aria-pressed={keysOn} onclick={() => (keysOn = !keysOn)}><Icon name="keys" /></button>
        {/if}
        {#if clockShown && clock.length && on('clock')}
          <button type="button" class="tool" aria-label={t('Time')} title={t('The time of each moment, on this computer\'s clock')} aria-pressed={clockOn} onclick={() => (clockOn = !clockOn)}><Icon name="clock" /></button>
        {/if}
        {#if canFollow && on('follow')}
          <button type="button" class="tool" aria-label={t('Follow window')} title={t('Follow window: the crop moves with the window as it was moved')} aria-pressed={followOn} onclick={toggleFollow}><Icon name="follow" /></button>
        {/if}
        <span class="sep" aria-hidden="true"></span>
        {#if crop}
          <button type="button" class="tool" aria-label={t('Reset to full capture')} title={t('Reset to full capture: show the whole picture again')} onclick={resetCrop}><Icon name="wholePicture" /></button>
        {/if}
        {#if markOn}
          <button type="button" class="tool" aria-label={t('Remove marks')} title={t('Remove marks')} onclick={removeMarks}><Icon name="eraser" /></button>
        {/if}
        {#if onshot && on('screenshot')}
          <button type="button" class="tool" aria-label={t('Take screenshot')} title={t('Take screenshot: keep the picture on screen for the screenshot block')} onclick={takeShot} disabled={!url || cannotPlay}><Icon name="camera" /></button>
        {/if}
        <button type="button" class="tool" aria-label={t('Reset edits')} title={t('Reset edits: back to how the window opened')} onclick={resetEdits} disabled={pristine}><Icon name="reset" /></button>
      {/if}
      {#if shotProblem}<span class="error" role="alert">{shotProblem}</span>{/if}
    </div>
  {/if}
  {#if problem}
    <p class="problem" role="alert">{problem}</p>
  {:else if cannotPlay}
    <p class="quiet note" role="status" data-content>{t('This window cannot play the recording, but it is there and will be sent.')}</p>
  {:else if url}
    <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
    <div
      class="stage"
      class:full={fullscreen}
      bind:this={stage}
      tabindex="0"
      role="group"
      aria-label={t('Recording player')}
      onkeydown={onStageKey}
    >
      <!-- the picture itself is what a sharing button lights up, not the tools around it -->
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div
        class="picture"
        class:hot
        data-content="media"
        style:left="{shown.left}px"
        style:top="{shown.top}px"
        style:width="{shown.w}px"
        style:height="{shown.h}px"
        onmouseenter={() => (hot = true)}
        onmouseleave={() => (hot = false)}
      >
        <div
          class="frame"
          style:left="{-visible.x * k}px"
          style:top="{-visible.y * k}px"
          style:width="{info.width * k}px"
          style:height="{info.height * k}px"
        >
          <!-- svelte-ignore a11y_media_has_caption -->
          <video
            bind:this={player}
            src={url}
            aria-label={t('Recording')}
            onclick={playOrPause}
            ondblclick={toggleFullscreen}
            ontimeupdate={tick}
            onplay={() => { playing = true; played(); }}
            onpause={() => (playing = false)}
            onerror={() => (cannotPlay = true)}
          ></video>
          {#if markOn || mode === 'mark'}
            <MarkCanvas
              bind:this={markCanvas}
              width={info.width}
              height={info.height}
              bind:doc={marks}
              tool={markTool}
              bind:color={markColor}
              thickness={markThickness}
              bind:textStyle={markText}
              active={mode === 'mark'}
            />
          {/if}
          {#if mode === 'crop'}<CropBox width={info.width} height={info.height} bind:crop />{/if}
        </div>
        {#if showKeys && mode !== 'crop'}
          <TextOverlay text={keyLine?.text ?? null} placeholder={t('Keys')} name={t('the keys pressed')} bind:at={keysAt} {shown} {hot} onremove={() => (keysOn = false)} />
        {/if}
        {#if clockOn && mode !== 'crop'}
          <TextOverlay text={clockLine?.text ?? null} placeholder={t('Time')} name={t('the time')} bind:at={clockAt} {shown} {hot} onremove={() => (clockOn = false)} />
        {/if}
        {#if mode !== 'crop'}
          <PlayerControls
            {playing}
            {rate}
            {muted}
            {volume}
            {now}
            {total}
            {fullscreen}
            audio={info.audio}
            onplaypause={playOrPause}
            onstop={stop}
            onslower={() => (rate = stepRate(rate, -1))}
            onfaster={() => (rate = stepRate(rate, 1))}
            onmute={toggleMute}
            onvolume={setVolume}
            onfullscreen={toggleFullscreen}
          />
        {/if}
      </div>
    </div>
  {:else}
    <p class="quiet note">{t('Loading the recording…')}</p>
  {/if}
  {#if !problem}
    <div class="trim">
      <TrimStrip duration={total} bind:start bind:end {now} onseek={seek} />
      <p class="quiet meta" aria-live="polite">
        {#if wholeClip}
          {total.toFixed(1)} s · {info.width}×{info.height} · {formatSize(info.bytes)}
        {:else}
          {[
            start > 0 || end < total
              ? t('Keeping {from} s to {to} s ({kept} s of {total} s)', { from: start.toFixed(1), to: end.toFixed(1), kept: kept.toFixed(1), total: total.toFixed(1) })
              : t('Keeping all {total} s', { total: total.toFixed(1) }),
            crop ? (followOn ? t('cropped to {w}×{h} following the window', { w: crop.w, h: crop.h }) : t('cropped to {w}×{h}', { w: crop.w, h: crop.h })) : '',
            markOn ? t('marked') : '',
            showKeys ? t('with the keys') : '',
            clockOn ? t('with the time') : '',
          ].filter(Boolean).join(', ')}
        {/if}
      </p>
    </div>
  {:else}
    <p class="quiet meta">{total.toFixed(1)} s · {info.width}×{info.height} · {formatSize(info.bytes)}</p>
  {/if}
</div>

<style>
  .clip { height: 100%; min-height: 0; display: flex; flex-direction: column; gap: 4px; }
  .bar { display: flex; flex-wrap: wrap; align-items: center; gap: 2px 4px; }
  .sep { width: 1px; height: 18px; background: var(--border-strong); margin: 0 2px; }
  .trim { display: grid; gap: 2px; }
  .stage { position: relative; flex: 1 1 0; min-height: 0; background: #000; border-radius: var(--radius-sm); overflow: hidden; outline-offset: 2px; }
  .stage.full { border-radius: 0; }
  .picture { position: absolute; overflow: hidden; }
  .frame { position: absolute; }
  video { position: absolute; inset: 0; width: 100%; height: 100%; object-fit: fill; display: block; background: #000; cursor: pointer; }
  .note, .problem { margin: 0; padding: 12px; font-size: 13px; }
  .problem { color: var(--err-text); }
  .meta { margin: 0; font-size: 12px; }
  .hint { font-size: 12px; }
  .error { color: var(--err-text); font-size: 12px; }
  .small { padding: 2px 8px; font-size: 12px; }
  .tools { display: inline-flex; flex-wrap: wrap; gap: 2px; align-items: center; }
  .tool { width: 28px; height: 28px; padding: 0; display: inline-grid; place-items: center; font-size: 14px; }
  .tool[aria-pressed='true'] { background: var(--accent); border-color: var(--accent); color: var(--on-accent); }
  .tool.letter { font-family: Georgia, serif; }
  /* Room at its end for the dots of the sharing buttons (App sets --corner). */
  .bar { padding-right: var(--corner, 0px); }
</style>

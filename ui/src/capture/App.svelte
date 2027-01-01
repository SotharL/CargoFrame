<script lang="ts">
  import { isTyping } from '../lib/keys';
  import { t } from '../lib/i18n/index.svelte';
  import { onMount, untrack } from 'svelte';
  import Chip from '../lib/components/Chip.svelte';
  import { getApi, type Api } from '../lib/ipc';
  import type { Block, ClipEdit, DropdownOption, SessionView, ShareResult } from '../lib/types';
  import ScreenshotBlock from './blocks/ScreenshotBlock.svelte';
  import VideoBlock from './blocks/VideoBlock.svelte';
  import TextBlock from './blocks/TextBlock.svelte';
  import DropdownBlock from './blocks/DropdownBlock.svelte';
  import FilesBlock from './blocks/FilesBlock.svelte';
  import TagsBlock from './blocks/TagsBlock.svelte';
  import LogViewBlock from './blocks/LogViewBlock.svelte';
  import SharingBlock from './blocks/SharingBlock.svelte';
  import { collectShare, promptIsEmpty } from './collect';
  import { initialValues, type FormValues } from './values';
  import { filterQuery, loadDropdowns, waitFor, waiting, withFailure, withOptions, type Memory } from './options';
  import { destinationsOf, isDestination, nowhereToPost } from './destination';
  import { recentChoices, type Recent } from '../lib/recent';
  import { rememberChoices, remembers } from './remembering';
  import { marksFor } from './blocks/formatting';
  import { fitsItsContent, gridTracks, rowMinimums, tabRows, tabTracks, MAX_ROWS } from './rows';
  import TabsBlock from './blocks/TabsBlock.svelte';
  import { tabOf, openTab } from '../lib/tabs';
  import { hiddenBlocks, withoutHidden } from '../lib/shown';
  import ShareStatus, { type Outcome } from './ShareStatus.svelte';
  import TickBoxes from './TickBoxes.svelte';
  import { boxesFor, cornerWidth, initialTicks, isTicked, setTick, type Ticks as TickState } from './ticks';
  import { chatToOpen, missing, pairedWithRecording, willSend } from './willSend';
  import { emptyNeeds, needsAsk, unsent } from './needs';
  import { KIND_NAME, kindKey, kindStyle } from '../lib/connector';
  import { afterPaint } from '../lib/paint';
  import { applyLook } from '../lib/theme';
  import VoiceButton from './VoiceButton.svelte';

  let api = $state<Api>();
  let view = $state<SessionView | null>(null);
  let image = $state<Blob | null>(null);
  let values = $state<FormValues>({ texts: {}, dropdowns: {}, deeper: {}, files: {}, tags: {} });
  // What the service needs for what is picked, per button (Jira: the project and issue type;
  // Reddit: the subreddit): asked once per choice.
  let needs = $state<Record<string, { ask: string; fields: DropdownOption[] }>>({});
  const asked = new Map<string, string>();
  $effect(() => {
    const v = view;
    if (!v || !api) return;
    for (const b of v.layout?.blocks ?? []) {
      if (b.type !== 'sharing_button') continue;
      const ask = needsAsk(v, b, values);
      if (!ask || asked.get(b.id) === ask) continue;
      asked.set(b.id, ask);
      const session = v.session_id;
      void api.fetchOptions(session, b.id, ask).then(
        (fields) => {
          if (view?.session_id === session && asked.get(b.id) === ask) needs[b.id] = { ask, fields };
        },
        // the service could not say (no right to Jira's create screen, an old Server): nothing is held back
        () => {},
      );
    }
  });
  // A list that comes after another choice (#82: Jira's issue types after the project) waits for
  // it, is asked for with it, and is asked again when it changes: the choice it was asked with.
  let askedWith = $state<Record<string, string>>({});
  /** The lists that come after other blocks, set when the capture opens (a list whose connection
   *  is missing has nothing to ask for, whatever is chosen above it). */
  let dependents = $state.raw<{ id: string; after: string[] }[]>([]);
  /** The choice each waiting list is asked with now (its first block's), or what it waits for.
   *  It reads the choices only: the lists' own state is what the effect below writes. */
  const afterNow = $derived(view ? dependents.map((d) => ({ id: d.id, ...waitFor(view!, values, d.after) })) : []);
  $effect(() => {
    const now = afterNow;
    untrack(() => {
      const v = view;
      if (!v || !api) return;
      for (const a of now) {
        if ('missing' in a) {
          delete askedWith[a.id];
          const was = v.dropdowns[a.id]!;
          if (was.status !== 'waiting' || values.dropdowns[a.id] !== null) {
            v.dropdowns[a.id] = waiting(was, a.missing);
            values.dropdowns[a.id] = null;
          }
          continue;
        }
        if (askedWith[a.id] === a.given) continue;
        askedWith[a.id] = a.given;
        v.dropdowns[a.id] = { ...v.dropdowns[a.id]!, status: 'loading', options: [], message: null };
        const session = v.session_id;
        const current = () => view?.session_id === session && askedWith[a.id] === a.given;
        void api.fetchOptions(session, a.id, undefined, undefined, a.given).then(
          (options) => {
            if (!current() || !view) return;
            // a choice made for another project is not kept
            const next = withOptions(view.dropdowns[a.id]!, options, values.dropdowns[a.id] ?? null, memoryOf(a.id));
            view.dropdowns[a.id] = next;
            values.dropdowns[a.id] = next.selected;
          },
          (e) => {
            if (!current() || !view) return;
            const err = e && typeof e === 'object' && 'message' in e ? (e as { message: string; reconnect?: boolean }) : { message: String(e) };
            view.dropdowns[a.id] = withFailure(view.dropdowns[a.id]!, err.message, err.reconnect === true);
          },
        );
      }
    });
  });
  let imageEdited = $state(false);
  /** The part of the recording to send; `null` sends all of it. */
  let clipEdit = $state<ClipEdit | null>(null);
  let failure = $state<string | null>(null);
  let notice = $state<string | null>(null);
  /** The sharing button being sent, if any; every button waits while one is sending. */
  let sending = $state<string | null>(null);
  /** What each destination of the last press answered (#134), shown on the header's line (#137). */
  let outcomes = $state<Outcome[]>([]);
  /** What is being done now, said on the header's line. */
  let working = $state<string | null>(null);
  /** The blocks each sharing button sends this time: the boxes under the blocks. */
  let ticks = $state<TickState>({});
  /** The sharing button under the pointer or keyboard focus: the blocks it sends light up. */
  let hovered = $state<string | null>(null);
  /** The Claude chat the last share opened, kept to say "Opened: …" once it is done. */
  let opened = $state<string | null>(null);
  /** The choices made before in each dropdown block (newest first), read when the capture opens. */
  let recents = $state<Record<string, Recent[]>>({});
  let screenshot = $state<ReturnType<typeof ScreenshotBlock>>();
  /** Files added to a Files block by hand: listed (ticked) with the ones found. */
  async function addFiles(blockId: string): Promise<string> {
    if (!api || !view?.files[blockId]) return '';
    try {
      const added = await api.addFiles(view.session_id, blockId);
      if (added.length === 0) return '';
      view.files[blockId]!.entries = [...view.files[blockId]!.entries, ...added];
      values.files[blockId] = [...(values.files[blockId] ?? []), ...added.map((e) => e.path)];
      return '';
    } catch (e) {
      return String(e);
    }
  }

  /** Read the text in a part of the screenshot, on this computer. */
  const readText = (png: Blob, attempt: number) => {
    if (!api) return Promise.reject(new Error(t('CargoFrame is not ready yet')));
    return api.readText(png, attempt);
  };
  /** With a recording and a screenshot block: the picture taken from it, or `null` while there is none. */
  let still = $state<Blob | null>(null);
  /** The values of this capture a text can be given (#168): those it has, the picture or the
   *  clip only when there is one to put there. */
  const offered = $derived(
    Object.entries(view?.variables ?? {}).filter(
      ([k, v]) => v.trim() !== '' && (k !== 'capture.screenshot' || image !== null || still !== null) && (k !== 'capture.recording' || !!view?.video),
    ),
  );
  let stillSize = $state({ width: 0, height: 0 });
  /** The picture is the one taken when the recording stopped, which the app already holds. */
  let stillIsPoster = $state(false);
  /** Counts the pictures taken, so the editor starts again on each. */
  let stillKey = $state(0);
  let clip = $state<ReturnType<typeof VideoBlock>>();

  function reportPainted() {
    void api?.reportPainted('capture').catch(() => {});
  }

  /** The latest load: an older one answering last does not replace the newer capture. */
  let loads = 0;
  /** Typing by voice is on in Preferences: the window shows its microphone (#182). */
  let voiceOn = $state(false);
  async function load() {
    if (!api) return;
    clearTimeout(closing);
    const run = ++loads;
    // A window kept ready between captures picks up a theme or accent changed in Settings.
    void api
      .getGeneral()
      .then((g) => {
        applyLook(g);
        voiceOn = !!g.voice?.enabled;
      })
      .catch(() => {});
    try {
      const [v, img] = await Promise.all([api.getSession(), api.getSessionImage()]);
      if (run !== loads) return;
      dependents = Object.entries(v.dropdowns)
        .filter(([, d]) => d.after?.length && d.status !== 'needs_connection')
        .map(([id, d]) => ({ id, after: d.after! }));
      view = v;
      image = img;
      values = initialValues(v);
      needs = {};
      asked.clear();
      askedWith = {};
      imageEdited = false;
      still = null;
      stillIsPoster = false;
      clipEdit = null;
      failure = null;
      notice = null;
      outcomes = [];
      opened = null;
      hovered = null;
      ticks = initialTicks(v);
      tabOpen = {};
      recents = Object.fromEntries(
        (v.layout?.blocks ?? [])
          .filter((b) => b.type === 'dropdown' || (b.type === 'tags' && b.remember !== false))
          .map((b) => [b.id, recentChoices(v.layout?.id, b.id)]),
      );
      const sessionId = v.session_id;
      // A recording's screenshot block starts empty, or with the picture taken when it stopped.
      const paired = pairedWithRecording(v);
      const atEnd = paired && v.layout?.blocks.some((b) => b.type === 'video' && b.screenshot_at_end === true);
      if (atEnd) {
        still = img;
        stillSize = v.image;
        stillIsPoster = true;
        stillKey++;
      }
      // Without a picture to draw the window is usable as soon as it has drawn.
      if (!v.layout?.blocks.some((b) => b.type === 'screenshot') || (paired && !atEnd)) afterPaint(reportPainted);
      // Lists that come from a service arrive after the window is already usable.
      void loadDropdowns(api, v, () => view?.session_id === sessionId, (blockId, next) => {
        if (!view) return;
        const state = next(view.dropdowns[blockId]!);
        view.dropdowns[blockId] = state;
        values.dropdowns[blockId] = state.selected;
      }, memoryOf);
    } catch (e) {
      failure = String(e);
    }
  }

  const dropdownBlock = (id: string) => {
    const b = view?.layout?.blocks.find((x) => x.id === id);
    return b?.type === 'dropdown' ? b : null;
  };
  /** The choice a Tags block's list is asked with (the project, for Jira's components), once made. */
  function tagsGiven(id: string): string | undefined {
    const after = view?.tags?.[id]?.after ?? [];
    const w = view && after.length ? waitFor(view, values, after) : null;
    return w && 'given' in w ? w.given : undefined;
  }

  function memoryOf(blockId: string): Memory {
    const b = dropdownBlock(blockId);
    // may be left empty (the block is optional, or its list says so: "No parent"): starts empty
    const optional = view?.dropdowns[blockId]?.none != null;
    return { prefer: b && remembers(b) ? (recents[blockId] ?? []).map((r) => r.value) : [], optional, start: b?.starts_on };
  }
  onMount(() => {
    let stop: (() => void) | undefined;
    getApi().then(async (a) => {
      api = a;
      // listened to first: a capture that comes during the first load is not missed
      stop = await a.onSessionChanged(() => void load());
      await load();
    });
    return () => stop?.();
  });

  const blocks = $derived(view?.layout?.blocks ?? []);
  /** Blocks shown only for other choices (a Components box of another project): not drawn,
   *  required or sent, and a row only they cover takes no room (0.9.3). */
  const notShown = $derived(hiddenBlocks(blocks, (id) => values.dropdowns[id]));
  /** The view as the buttons see it: without the hidden blocks. */
  const shownView = $derived(view ? withoutHidden(view, notShown) : null);
  const paired = $derived(view !== null && pairedWithRecording(view));

  function takeShot(frame: Blob) {
    if (!view?.video) return;
    still = frame;
    stillSize = { width: view.video.width, height: view.video.height };
    stillIsPoster = false;
    imageEdited = false;
    stillKey++;
  }
  /** The layout's columns: more than 12 make it wider, with more side by side. */
  const cols = $derived(Math.min(24, Math.max(12, view?.layout?.columns ?? 12)));
  // never past MAX_ROWS (core/layout grid.rs): a hand-edited file must not lay out millions of rows
  const rows = $derived(Math.min(MAX_ROWS, blocks.reduce((m, b) => Math.max(m, b.rect.y + b.rect.h), 0)));
  /** Each row's height: at least 44 px, and as much as the blocks in it need to show one line
   *  (a Text block with its title above, a dropdown…), so none is cut in a short window. */
  const hasToolbar = (b: Block) => (b.type === 'text' && view ? marksFor(view, b).marks.length > 0 : false);
  const rowTemplate = $derived(view ? gridTracks(blocks, rows, notShown) : '');
  const rowLeast = $derived(view ? rowMinimums(blocks, rows, hasToolbar, notShown) : []);
  /** The blocks in no tab; the others are drawn on their Tabs block's page. */
  /** A button's other destinations are in its box, not blocks of their own (#134). */
  const topLevel = $derived(blocks.filter((b) => !tabOf(blocks, b.id) && !isDestination(b.id) && !notShown.has(b.id)));
  /** The tab open in each Tabs block, by its id (the first one when the window opens). */
  let tabOpen = $state<Record<string, number>>({});
  const empty = $derived(view !== null && blocks.length === 0);
  // "This button does not send X" is shown on the block itself, and what a service needs beside
  // its button, so the header does not repeat them.
  const problems = $derived(view?.issues.filter((i) => i.severity !== 'debug' && i.code !== 'cannot_send' && i.code !== 'not_sent' && i.code !== 'service_needs_field') ?? []);
  const debugs = $derived(view?.issues.filter((i) => i.severity === 'debug') ?? []);

  /** Where a block goes in its grid: the window's, or its Tabs block's page (from `origin`). */
  function place(b: Block, origin = { x: 0, y: 0 }): string {
    const r = b.rect;
    return `grid-column:${r.x - origin.x + 1} / span ${r.w};grid-row:${r.y - origin.y + 1} / span ${r.h};`;
  }

  /** Does the block show a first row (a title, or tools) for the dots of the sharing buttons to
   *  sit at the end of? Without one they go on its top edge. */
  function headed(b: Block): boolean {
    switch (b.type) {
      case 'text':
        return (b.placement !== 'inside' && !!b.title) || marksFor(view!, b).marks.length > 0;
      case 'dropdown':
      case 'tags':
        return !!b.title;
      case 'files':
        return true;
      case 'screenshot':
        return paired ? still !== null : image !== null;
      case 'video':
        return !!view?.video;
      default:
        return false;
    }
  }

  /** The buttons that cannot be pressed yet and why, for the header's line (#150). */
  const held = $derived(
    view
      ? topLevel
          .filter((b): b is Extract<Block, { type: 'sharing_button' }> => b.type === 'sharing_button')
          .map((b) => {
            const press = pressOf(shownView!, b);
            const label = press.mode === 'save_locally' ? t('Save locally') : b.label || t('Share');
            return { label, reasons: press.enabled ? [] : press.reasons };
          })
      : [],
  );

  /** What a button and its other destinations (#134) say together: it can be pressed when every
   *  place is ready; what holds one back is said with the place's name when there are several. */
  function pressOf(v: SessionView, b: Extract<Block, { type: 'sharing_button' }>) {
    const dests = destinationsOf(blocks, b.id);
    const stillTaken = !pairedWithRecording(v) || still !== null;
    const several = dests.length > 1;
    let enabled = true;
    const reasons: string[] = [];
    for (const d of dests) {
      const ask = needsAsk(v, d, values);
      const unfilled = [
        ...missing(v, d, values, stillTaken),
        ...emptyNeeds(v, d, values, stillTaken),
        ...(ask && needs[d.id]?.ask === ask ? unsent(v, d, values, needs[d.id]!.fields, stillTaken) : []),
      ];
      enabled &&= (v.sharing[d.id]?.enabled ?? false) && unfilled.length === 0;
      const said = [...(v.sharing[d.id]?.reasons ?? []), ...unfilled];
      const name = KIND_NAME[kindKey(v.sharing[d.id]?.kind ?? null)];
      reasons.push(...said.map((r) => (several ? `${name}: ${r}` : r)));
    }
    const local = (d: Extract<Block, { type: 'sharing_button' }>) => nowhereToPost(v, d) || v.sharing[d.id]?.mode === 'save_locally';
    return {
      enabled,
      reasons: [...new Set(reasons)],
      mode: (dests.every(local) ? 'save_locally' : 'send') as 'save_locally' | 'send',
      others: dests.slice(1).map((d) => v.sharing[d.id]?.kind ?? null),
    };
  }

  /**
   * One press: the button's destinations one after the other (#134), each answer on the header's
   * line as it comes (#137). Pressed again after one did not go, only those that did not are sent.
   */
  async function share(button: Extract<Block, { type: 'sharing_button' }>) {
    if (!view || !api || sending) return;
    const failed = new Set(outcomes.filter((o) => o.result.status === 'failed' || o.result.status === 'blocked').map((o) => o.id));
    const retry = failed.size > 0 && outcomes.every((o) => o.id === button.id || o.id.startsWith(`${button.id}#`));
    const dests = destinationsOf(blocks, button.id).filter((d) => !retry || failed.has(d.id));
    const requests = dests.map((d) => ({ d, request: collectShare(view!, d, values, imageEdited, clipEdit, ticks, paired && still !== null) }));
    opened = null;
    if (requests.some((r) => promptIsEmpty(r.request))) {
      outcomes = [];
      notice = t('Write the prompt first.');
      return;
    }
    notice = null;
    sending = button.id;
    const kept = retry ? outcomes.filter((o) => !failed.has(o.id)) : [];
    outcomes = kept;
    try {
      working = t('Preparing what is sent…');
      // The edits live in this window; the backend sends them as they are now.
      const edited = imageEdited && screenshot ? await screenshot.exportImage() : null;
      // A picture taken from the recording is only here, so it goes up even when it is not edited.
      await api.setEditedImage(view.session_id, paired ? (still && !stillIsPoster ? (edited ?? still) : edited) : edited);
      // The mark on a recording is drawn here too; the backend lays it over the recording.
      if (view.video) await api.setClipMark(view.session_id, clipEdit?.mark && clip ? await clip.exportMark() : null);
      if (view.video) {
        const layers = clip && (clipEdit?.keys || clipEdit?.clock) ? await clip.exportLayers() : null;
        await api.setClipLayer(view.session_id, 'keys', clipEdit?.keys ? (layers?.keys ?? null) : null);
        await api.setClipLayer(view.session_id, 'clock', clipEdit?.clock ? (layers?.clock ?? null) : null);
      }
      for (const [i, { d, request }] of requests.entries()) {
        const kind = view.sharing[d.id]?.kind ?? null;
        const where = view.sharing[d.id]?.mode === 'save_locally' ? t('Saving locally…') : t('Sending to {service}…', { service: KIND_NAME[kindKey(kind)] });
        working = requests.length > 1 ? `${where} (${i + 1}/${requests.length})` : where;
        const chat = chatToOpen(view, d, values);
        let result: ShareResult;
        try {
          result = await api.share(request);
        } catch (e) {
          result = { status: 'blocked', reasons: [String(e)] };
        }
        if (result.status === 'sent' || result.status === 'saved_locally') {
          rememberChoices(view, values, result.status === 'sent' ? (result.place ?? null) : null);
        }
        if (result.status === 'sent' && chat) opened = chat;
        outcomes = [...outcomes, { id: d.id, kind, result }];
      }
      afterShare(button);
    } catch (e) {
      // the picture or the clip could not be made ready: said, not a press that seems ignored
      notice = t('The share could not be prepared: {e}', { e: String(e) });
    } finally {
      sending = null;
      working = null;
    }
  }

  /** Once every destination answered: open what was made when the button says so, and close the
   *  window when all went and the button closes it. A link left to open keeps it a moment longer,
   *  and a click in the window then keeps it open (the link is being used). */
  function afterShare(button: Extract<Block, { type: 'sharing_button' }>) {
    const went = outcomes.every((o) => o.result.status === 'sent' || o.result.status === 'saved_locally');
    if (!went || !api) return;
    const urls = outcomes.flatMap((o) => (o.result.status === 'sent' && o.result.url ? [o.result.url] : []));
    if (button.open_link) for (const u of urls) void api.openLink(u);
    const closes = outcomes.every((o) => (o.result.status === 'sent' || o.result.status === 'saved_locally') && o.result.close);
    if (!closes) return;
    lingering = urls.length > 0 && !button.open_link;
    const local = outcomes.some((o) => o.result.status === 'saved_locally');
    // let the confirmation be read, then go
    closing = setTimeout(() => void api?.closeCapture(), lingering ? 5000 : local ? 2500 : 1500);
  }
  let lingering = false;
  function keepOpen() {
    if (lingering) clearTimeout(closing);
  }
  /** The close after a share: never of the next capture shown in this window. */
  let closing: ReturnType<typeof setTimeout> | undefined;

  function onKey(e: KeyboardEvent) {
    // a key a part of the window used (Escape closing a panel, a picked mark let go) is its
    if (e.defaultPrevented) return;
    // a formatted text box is typed in too: Escape there must not close the window
    if (e.key === 'Escape' && !isTyping(e)) void api?.closeCapture();
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'w') {
      e.preventDefault();
      void api?.closeCapture();
    }
  }

  const subjectLabel = $derived(
    view?.subject === 'window' ? t('Window') : view?.subject === 'display' ? t('Display') : t('All displays'),
  );
</script>

<svelte:window onkeydown={onKey} onpointerdown={keepOpen} />

<div class="frame">
  {#if failure}
    <main class="center">
      <h1>{t('CargoFrame could not open this capture')}</h1>
      <p class="quiet selectable">{failure}</p>
      <button onclick={() => api?.closeCapture()}>{t('Close')}</button>
    </main>
  {:else if !view}
    <main class="center"><p class="quiet">{t('Loading…')}</p></main>
  {:else}
    <header>
      <div class="title">
        <h1>{view.trigger_name}</h1>
        <span class="chips">
          <Chip kind="ok" label={subjectLabel} />
          {#if view.app}<span class="meta selectable">{view.app.exe_name ?? view.app.title}</span>{/if}
          {#if view.project}<span class="meta selectable" title={view.project.how}>{t('Project: {name}', { name: view.project.name })}</span>{/if}
        </span>
      </div>
      <div class="status">
        {#each view.notes as n (n)}<Chip kind="warn" label={n} />{/each}
        {#each problems as p, i (i)}
          <Chip kind={p.severity === 'error' ? 'err' : 'warn'} label={p.message} />
        {/each}
        {#each debugs as p, i (i)}<Chip kind="dbg" label={p.message} />{/each}
        {#if view.layout_problem}<Chip kind="err" label={view.layout_problem} />{/if}
      </div>
      {#if voiceOn && api}<VoiceButton {api} />{/if}
      <ShareStatus
        {working}
        {outcomes}
        {notice}
        waiting={held}
        {opened}
        onopenlink={(url) => void api?.openLink(url)}
        onreconnect={() => void api?.openSettings('connections')}
        onclose={() => void api?.closeCapture()}
      />
    </header>

    {#if empty}
      <main class="center">
        <h2>{t('This window is empty')}</h2>
        <p class="quiet">{t('Add blocks to the layout for “{trigger_name}” to choose what appears here.', { trigger_name: view.trigger_name })}</p>
        <button class="primary" onclick={() => api?.editLayout(view?.layout?.id ?? null)}>{t('Edit layout')}</button>
      </main>
    {:else}
      <main class="grid" data-layout={view.layout?.id} data-layout-name={view.layout?.name} style:grid-template-columns={`repeat(${cols}, minmax(0, 1fr))`} style:grid-template-rows={rowTemplate} style={hovered ? kindStyle(view.sharing[hovered]?.kind ?? null) : ''}>
        {#each topLevel as b (b.id)}{@render slot(b, { x: 0, y: 0 }, false)}{/each}
        {@render struts(rowLeast)}
      </main>
    {/if}
  {/if}
</div>

<!-- One block in its grid: the window's, or a Tabs block's page. Blocks of a closed tab are only
     hidden, so what is typed or edited in them stays. -->
{#snippet struts(least: number[])}
  {#each least as h, y (y)}<div class="strut" aria-hidden="true" style="grid-row:{y + 1};height:{h}px"></div>{/each}
{/snippet}

{#snippet slot(b: Block, origin: { x: number; y: number }, hidden: boolean)}
  {#if view}
    {@const boxes = b.type === 'sharing_button' ? [] : boxesFor(view, b.id, ticks)}
    <div class="slot" class:hidden class:fit={fitsItsContent(b)} style="{place(b, origin)}--corner:{cornerWidth(boxes)}px;">
      {#if b.type === 'tabs'}
        {@const open = openTab(b, tabOpen)}
        <TabsBlock
          block={b}
          bind:open={() => open, (i) => (tabOpen[b.id] = i)}
          lit={b.tabs.map((t) => hovered !== null && (t.blocks ?? []).some((id) => isTicked(ticks, hovered!, id)))}
        >
          <div class="grid inner" style:grid-template-columns={`repeat(${b.rect.w}, minmax(0, 1fr))`} style:grid-template-rows={tabTracks(b, blocks, open, notShown)}>
            {@render struts(tabRows(b, blocks, hasToolbar, open, notShown))}
            {#each b.tabs as item, i (i)}
              {#each item.blocks ?? [] as id (id)}
                {@const child = blocks.find((x) => x.id === id)}
                {#if child && !notShown.has(id)}{@render slot(child, b.rect, i !== open)}{/if}
              {/each}
            {/each}
          </div>
        </TabsBlock>
      {:else}
        <section class="cell" data-block={`${b.type}: ${'title' in b && b.title ? b.title : 'label' in b ? b.label : b.id}`} class:lit={hovered !== null && isTicked(ticks, hovered, b.id)} class:fit={fitsItsContent(b)}>
          <div class="body">
          {#if b.type === 'screenshot' && paired}
            {#if still}
              {#key stillKey}<ScreenshotBlock bind:this={screenshot} original={still} size={stillSize} bind:edited={imageEdited} onpainted={reportPainted} reader={readText} off={b.tools_off ?? []} />{/key}
            {:else}
              <p class="quiet videonote">{t('No screenshot yet. Press “Take screenshot” under the recording to keep the picture on screen.')}</p>
            {/if}
          {:else if b.type === 'screenshot' && image}
            <ScreenshotBlock bind:this={screenshot} original={image} size={view.image} bind:edited={imageEdited} onpainted={reportPainted} reader={readText} off={b.tools_off ?? []} />
          {:else if b.type === 'video'}
            {#if view.video}
              {#key view.session_id}<VideoBlock bind:this={clip} info={view.video} bind:edit={clipEdit} clockShown={b.clock === true} onshot={paired ? takeShot : undefined} off={b.tools_off ?? []} />{/key}
            {:else}
              <p class="quiet videonote">{t('The recording of a shortcut that records appears here. This capture is a screenshot.')}</p>
            {/if}
          {:else if b.type === 'text'}
            {@const formats = marksFor(view, b)}
            <TextBlock
              block={b}
              bind:value={values.texts[b.id]!}
              marks={formats.marks}
              services={formats.services}
              offered={offered}
            />
          {:else if b.type === 'dropdown' && view.dropdowns[b.id]}
            <DropdownBlock
              block={b}
              info={view.dropdowns[b.id]!}
              bind:value={values.dropdowns[b.id]!}
              recent={recents[b.id] ?? []}
              narrowText={b.narrow_by ? (values.texts[b.narrow_by] ?? '') : ''}
              sessionId={view.session_id}
              layoutId={view.layout?.id ?? null}
              bind:deeper={values.deeper[b.id]}
              given={askedWith[b.id]}
              similar={filterQuery(values, view.dropdowns[b.id]!.filters)}
            />
          {:else if b.type === 'files' && view.files[b.id]}
            <FilesBlock block={b} info={view.files[b.id]!} bind:selected={values.files[b.id]!} onadd={api ? () => addFiles(b.id) : undefined} />
          {:else if b.type === 'tags' && values.tags[b.id]}
            {@const sessionId = view.session_id}
            <TagsBlock
              block={b}
              bind:tags={values.tags[b.id]!}
              recent={recents[b.id] ?? []}
              over={view.tags?.[b.id]?.over ?? 0}
              search={view.tags?.[b.id]?.search === true}
              given={tagsGiven(b.id)}
              suggest={b.suggest?.options_id && api ? (q, given) => api!.fetchOptions(sessionId, b.id, undefined, q, given) : undefined}
            />
          {:else if b.type === 'log_view'}
            <LogViewBlock block={b} {view} files={values.files} api={api ?? null} />
          {:else if b.type === 'sharing_button'}
            {@const press = pressOf(shownView!, b)}
            <SharingBlock
              block={b}
              enabled={press.enabled && sending === null}
              sending={sending === b.id}
              reasons={press.reasons}
              mode={press.mode}
              note={view.sharing[b.id]?.note ?? null}
              kind={view.sharing[b.id]?.kind ?? null}
              others={press.others}
              parts={willSend(view, b, values, imageEdited, clipEdit, ticks, still !== null)}
              opening={chatToOpen(view, b, values)}
              lit={hovered === b.id}
              onshare={() => share(b)}
              onhover={(on) => (hovered = on ? b.id : hovered === b.id ? null : hovered)}
            />
          {/if}
          </div>
        </section>
        {#if boxes.length > 0}
          <TickBoxes
            {boxes}
            edge={!headed(b)}
            active={hovered}
            onchange={(buttonId, on) => (ticks = setTick(ticks, buttonId, b.id, on))}
            onhover={(buttonId) => (hovered = buttonId)}
          />
        {/if}
      {/if}
    </div>
  {/if}
{/snippet}

<style>
  .videonote { margin: 0; padding: 12px; font-size: 13px; }
  /* One column as wide as the window, never as wide as its widest line: a long error on the header's
     line is cut there, not a reason to scroll the window sideways (#153). */
  .frame { height: 100%; display: grid; grid-template-rows: auto 1fr; grid-template-columns: minmax(0, 1fr); min-height: 0; }
  header {
    display: flex; flex-wrap: wrap; justify-content: space-between; align-items: center; gap: 8px 16px;
    padding: 10px 14px; border-bottom: 1px solid var(--border); background: var(--surface);
  }
  .title { display: flex; align-items: center; gap: 12px; flex-wrap: wrap; }
  .chips { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
  .meta { color: var(--quiet); font-size: 12.5px; }
  .status { display: flex; flex-wrap: wrap; gap: 4px; align-items: center; }
  .grid {
    /* one small gap between every block, the same in a tab's page (#149); rows.ts counts it as GAP */
    display: grid; grid-template-columns: repeat(12, minmax(0, 1fr)); gap: 8px;
    padding: 12px 14px; overflow: auto; min-height: 0;
    /* rows that keep their height are never stretched: with none growing, they sit at the top */
    align-content: start;
  }
  /* The slot holds the block and the dots of the sharing buttons: the dots sit over the block's
     first row (or its top edge), so they must not be clipped by the block's own scrolling. */
  .slot { position: relative; min-width: 0; min-height: 0; display: grid; container-type: size; }
  .slot.hidden { display: none; }
  /* a block as tall as what it holds makes its row taller, never spilling over the next (#120, #124) */
  .slot.fit { min-height: auto; container-type: inline-size; }
  /* each row's least height (rowMinimums), whatever its blocks hold */
  .strut { grid-column: 1; pointer-events: none; }
  /* A Tabs block's page: the same grid as the window, from the page's corner. */
  .grid.inner { padding: 0; overflow: visible; height: 100%; }
  /* A block never paints over its neighbour; the padding keeps focus rings from being clipped. */
  .cell { min-width: 0; min-height: 0; overflow: auto; padding: 3px; margin: -3px; display: grid; grid-template-rows: minmax(0, 1fr); border-radius: var(--radius); }
  .cell.fit { min-height: auto; overflow: visible; }
  .body { min-width: 0; min-height: 0; }
  /* The blocks the hovered button sends: a ring around what the block holds (each block marks it
     with data-content), not its title. A ring, so layout never shifts. */
  .cell.lit :global([data-content]) { box-shadow: 0 0 0 2px var(--kind-line, var(--accent)); border-radius: var(--radius-sm); }
  /* A picture or a recording: the ring is drawn over its own edge, so nothing around it clips it. */
  .cell.lit :global([data-content='media']) { box-shadow: none; }
  .cell.lit :global([data-content='media'])::after {
    content: ''; position: absolute; inset: 0; pointer-events: none; z-index: 3;
    box-shadow: inset 0 0 0 3px var(--kind-line, var(--accent));
  }
  .center {
    display: grid; place-content: center; justify-items: center; gap: 10px; text-align: center;
    padding: 24px;
  }
</style>

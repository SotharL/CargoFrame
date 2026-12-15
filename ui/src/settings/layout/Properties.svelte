<script lang="ts">
  import { t, tn } from '../../lib/i18n/index.svelte';
  import Tr from '../../lib/i18n/Tr.svelte';
  import { token } from '../../lib/valueNames';
  import Field from '../../lib/components/Field.svelte';
  import TimeFormatField from '../../lib/components/TimeFormatField.svelte';
  import Toggle from '../../lib/components/Toggle.svelte';
  import Icon from '../../lib/components/Icon.svelte';
  import LookInEditor from './LookInEditor.svelte';
  import TextAutomation from './TextAutomation.svelte';
  import SharingPanel from './SharingPanel.svelte';
  import VideoOptions from './VideoOptions.svelte';
  import EditTools from './EditTools.svelte';
  import ListParam from './ListParam.svelte';
  import ShownWhenEditor from './ShownWhenEditor.svelte';
  import { canBeHidden } from '../../lib/shown';
  import { KIND_NAME, buttonKind, kindStyle } from '../../lib/connector';
  import { marksOf, messageField } from '../../capture/blocks/formatting';
  import { blockName, canBeSent, lineFor } from './reach';
  import { roleHint } from '../../lib/roles';
  import type { Block, ConnectionView, InfoType, IssueView, ItemEntry, Reach, Rect, Rule, VariableInfo } from '../../lib/types';
  import { COLUMNS, dropLastTab, isLocked, typeLabel } from './model';
  import { MAX_TAGS, type TabSide } from '../../lib/types';
  import { MAX_TABS, MIN_TABS } from '../../lib/tabs';
  import { stepLines } from '../fills';
  import { go } from '../route.svelte';
  import { getApi } from '../../lib/ipc';
  import { isDestination, place, places } from '../../lib/destinations';

  let {
    block,
    blocks,
    rules,
    infoTypes,
    connections = [],
    variables,
    issues,
    reach = {},
    layoutId = null,
    columns = COLUMNS,
    onfills,
    onrect,
    onremove,
    onblocks,
  }: {
    block: Block;
    blocks: Block[];
    rules: ItemEntry<Rule>[];
    infoTypes: ItemEntry<InfoType>[];
    /** The connections that exist, with what each can fill and list. */
    connections?: ConnectionView[];
    variables: VariableInfo[];
    issues: IssueView[];
    /** What each sharing button sends, by button id, as worked out by the code that shares. */
    reach?: Record<string, Reach>;
    /** The layout's id, once it has one: the fields filled in it. */
    layoutId?: string | null;
    /** Columns in the layout's grid. */
    columns?: number;
    /** The field fills changed (one was made from this button). */
    onfills?: () => void;
    /** Try to give the block a new position and size; returns false when it does not fit. */
    onrect: (rect: Rect) => boolean;
    onremove: () => void;
    /** The layout's blocks, changed (a tab taken away with its blocks). */
    onblocks?: (next: Block[]) => void;
  } = $props();

  let rectError = $state('');

  function setRect(patch: Partial<Rect>) {
    const next = { ...block.rect, ...patch };
    rectError = onrect(next) ? '' : t('That does not fit: it would overlap another block or leave the grid.');
  }

  const lines = (v: string) => v.split('\n').map((l) => l.trim()).filter(Boolean);
  const mine = $derived(issues.filter((i) => i.block_id === block.id));
  type TextBlock = Extract<Block, { type: 'text' }>;
  type DropdownBlock = Extract<Block, { type: 'dropdown' }>;
  const textBlocks = $derived(blocks.filter((b): b is TextBlock => b.type === 'text'));
  const promptBlocks = $derived(blocks.filter((b): b is TextBlock => b.type === 'text' && b.role === 'prompt'));
  const valueBlocks = $derived(
    blocks.filter((b): b is TextBlock | DropdownBlock => b.type === 'text' || b.type === 'dropdown'),
  );
  const connectionOf = (id: string | null | undefined) => connections.find((c) => c.id === id);

  type SharingBlock = Extract<Block, { type: 'sharing_button' }>;

  /** The formatting a text block's starting text can have: that of the buttons it is the message of. */
  const textFormat = $derived(
    block.type === 'text' ? marksOf(blocks, (b) => connectionOf(b.connection_id)?.kind, block) : { marks: [], services: [] },
  );

  /** The field fills a share from this button runs. */
  const fillsFor = (b: SharingBlock) =>
    infoTypes.filter(
      (f) => f.item.connection_id === b.connection_id && (f.item.steps ?? []).length > 0 &&
        ((f.item.layouts ?? []).length === 0 || (layoutId !== null && (f.item.layouts ?? []).includes(layoutId))),
    );
  let moveError = $state('');
  /** A fixed value or a value from a file set on the button, as a field fill of this layout. */
  async function moveToFills(b: SharingBlock, m: SharingBlock['mappings'][number]) {
    moveError = '';
    if (!b.connection_id) return;
    const text = m.source.kind === 'rule' ? `{${m.source.value}}` : m.source.value;
    const fill: InfoType = {
      name: fieldsFor(b.connection_id).find((f) => f.key === m.field)?.label ?? m.field,
      connection_id: b.connection_id, field: m.field, kind: 'text', options: { type: 'none' }, required: false,
      steps: [{ when: null, then: [{ do: 'set', text }] }],
      layouts: layoutId ? [layoutId] : [],
    };
    try {
      const api = await getApi();
      await api.saveItem('infotype', await api.newItemId('infotype', fill.name), fill);
      b.mappings = b.mappings.filter((x) => x !== m);
      onfills?.();
    } catch (e) {
      moveError = String(e);
    }
  }
  /** The steps a list goes on to, each inside the one before (#136): a Discord channel's threads;
   *  a Jira project's issue types, then their parents. A list met twice ends it. */
  function stepsOf(lists: ConnectionView['describe']['lists'], first: ConnectionView['describe']['lists'][number]) {
    const out: NonNullable<typeof first.inside>[] = [];
    for (let l: typeof first | undefined = first; l?.inside && !out.some((s) => s.list === l!.inside!.list); ) {
      out.push(l.inside);
      const next: string = l.inside.list;
      l = lists.find((x) => x.id === next);
    }
    return out;
  }
  /** A button sends to this many places at most: itself and four others (#134). */
  const MAX_PLACES = 5;
  /** The place of the button shown: 0 the button's own, 1 its first other place. */
  let shown = $state(0);
  $effect(() => {
    void block.id;
    shown = 0;
  });
  function addPlace(b: SharingBlock) {
    b.also = [...(b.also ?? []), { connection_id: null, mappings: [] }];
    shown = b.also.length;
  }
  function dropPlace(b: SharingBlock, n: number) {
    b.also = (b.also ?? []).filter((_, i) => i !== n - 1);
    if (b.also.length === 0) delete b.also;
    shown = Math.min(shown >= n ? shown - 1 : shown, b.also?.length ?? 0);
  }
  /** A button's name; with several places, which place too ("Report → Team chat"). */
  function placeName(b: SharingBlock): string {
    const several = isDestination(b.id) || (b.also?.length ?? 0) > 0;
    return blockName(b) + (several ? ` → ${connectionOf(b.connection_id)?.name ?? t('Choose where')}` : '');
  }
  /** Every place of every sharing button, each as a button (#134). */
  const allPlaces = $derived(blocks.flatMap((b) => (b.type === 'sharing_button' ? places(b) : [])));
  /** The sharing buttons a text can be sent by, with the field of each that takes it, if any. */
  const sendingButtons = $derived(
    allPlaces
      .filter((b) => !!b.connection_id)
      .map((b) => {
        const kind = connectionOf(b.connection_id)?.kind ?? null;
        return { button: b, kind, name: placeName(b), message: messageField(kind) };
      }),
  );
  /** The field of `b` this text goes in ('' for none). */
  const fieldOf = (b: SharingBlock, textId: string) =>
    b.mappings.find((m) => m.source.kind === 'block' && m.source.value === textId)?.field ?? '';
  /** Send this text in `field` of a button (or in none): a field takes one thing, a text goes in one field. */
  function sendIn(b: SharingBlock, textId: string, field: string) {
    const rest = b.mappings.filter((m) => !(m.source.kind === 'block' && m.source.value === textId) && m.field !== field);
    b.mappings = field ? [...rest, { field, source: { kind: 'block', value: textId } }] : rest;
  }
  /** Fields to suggest for a connection: what the service offers, then the person's info types. */
  const fieldsFor = (connection: string | null) => {
    const known = connectionOf(connection)?.describe.fields ?? [];
    const out: { key: string; label: string; required?: boolean }[] = [];
    for (const f of known) if (!out.some((o) => o.key === f.key)) out.push({ key: f.key, label: f.label, required: f.required });
    for (const i of infoTypes) {
      if (connection && i.item.connection_id !== connection) continue;
      if (!out.some((o) => o.key === i.item.field)) out.push({ key: i.item.field, label: i.item.name });
    }
    return out;
  };
  const fieldHint = (connection: string | null, key: string) =>
    connectionOf(connection)?.describe.fields.find((f) => f.key === key)?.hint ?? '';
  /** A field that takes several values (labels, hashtags, a "several choices" fill). */
  const takesSeveral = (b: SharingBlock, key: string) =>
    /separate several/i.test(fieldHint(b.connection_id, key)) ||
    infoTypes.some((i) => i.item.connection_id === b.connection_id && i.item.field === key && i.item.kind === 'multi_choice');

  /** A dropdown's options call is `list` or `list:value` (a list that needs a project key). */
  const splitList = (id: string): [string, string] => {
    const at = id.indexOf(':');
    return at < 0 ? [id, ''] : [id.slice(0, at), id.slice(at + 1)];
  };
</script>

<div class="props">
  <div class="head">
    <h2>{typeLabel(block.type)}</h2>
    <span class="id mono quiet">{block.id}</span>
  </div>

  {#each mine as i, n (n)}
    <p class="issue {i.severity}" role="note"><span aria-hidden="true">{i.severity === 'error' ? '✕' : i.severity === 'warning' ? '!' : '?'}</span> {i.message}</p>
  {/each}

  {#if block.type === 'text'}
    <Field label={t('Title')}><input type="text" bind:value={block.title} /></Field>
    <Field label={t('Title position')}>
      <!-- value and onchange, not bind: a select bound to a field it has no option for writes its
           first option into it as soon as the block is picked -->
      <select value={block.placement ?? 'above'} onchange={(e) => (block.placement = e.currentTarget.value as typeof block.placement)}>
        <option value="above">{t('Above the box')}</option>
        <option value="inside">{t('Inside the box')}</option>
      </select>
    </Field>
    <Field label={t('Role')} hint={roleHint(block.role)}>
      <select value={block.role ?? 'plain'} onchange={(e) => (block.role = e.currentTarget.value as typeof block.role)}>
        <option value="plain">{t('Plain text')}</option>
        <option value="prompt">{t('Prompt')}</option>
        <option value="zip_name">{t('Zip name')}</option>
        <option value="screenshot_name">{t('Screenshot name')}</option>
        <option value="recording_name">{t('Recording name')}</option>
      </select>
    </Field>
    {#if block.role === 'plain'}
      {@render sentIn(block.id, false)}
      <div class="toggles">
        <Toggle label={t('Formatting buttons')} checked={block.formatting !== false} onchange={(v) => (block.formatting = v)} />
        <p class="quiet hint">
          {t('Bold, italic, underline, code, quotes, lists and tables above the box, and shown in it, when it is sent in a service\'s message (marked “formatted”): only the ones that service can show, written the way it wants them.')}
        </p>
      </div>
    {/if}
    <div class="toggles">
      <Toggle label={t('One line high')} checked={block.one_line === true} onchange={(v) => (block.one_line = v || undefined)} />
      <p class="quiet hint">{t('The box keeps the height of one line of text, however tall the block is or the window gets. A longer text scrolls in it.')}</p>
    </div>
    <div class="auto-field">
      <span class="auto-title">{t('Text automation')}</span>
      <TextAutomation bind:value={block.default_text} {variables} {rules} marks={textFormat.marks} services={textFormat.services} />
      {#if /\{\{?\s*app\.(link|url)\b/.test(block.default_text ?? '') && !connections.some((c) => c.kind === 'teams')}
        <!-- the link of a Teams chat is asked of a Teams connection: say so where it is used (0.9.4) -->
        <p class="quiet hint">{t('A page or a browser gives its own link. A Teams chat or channel gets one only through a Teams connection: add one in Connections to have it.')}</p>
      {/if}
    </div>
  {:else if block.type === 'dropdown'}
    <Field label={t('Title')}><input type="text" bind:value={block.title} /></Field>
    <Field label={t('Choices come from')}>
      <select
        value={block.source.type}
        onchange={(e) => {
          block.source = e.currentTarget.value === 'claude_chats'
            ? { type: 'claude_chats' }
            : { type: 'web_api', connection_id: '', options_id: '' };
        }}
      >
        <option value="claude_chats">{t('Your pinned and recent Claude chats')}</option>
        <option value="web_api">{t('A service\'s API')}</option>
      </select>
    </Field>
    {#if block.source.type === 'web_api'}
      {@const src = block.source}
      {@const conn = connectionOf(src.connection_id)}
      {@const [listId, listParam] = splitList(src.options_id)}
      {@const spec = conn?.describe.lists.find((l) => l.id === listId)}
      <Field label={t('Connection')} hint={connections.length === 0 ? t('Add a connection on the Connections page first.') : ''}>
        <select value={src.connection_id} onchange={(e) => { src.connection_id = e.currentTarget.value; src.options_id = ''; block.deeper = undefined; block.starts_on = null; }}>
          <option value="">{t('Choose…')}</option>
          {#if src.connection_id && !conn}<option value={src.connection_id}>{t('{connection_id} (missing)', { connection_id: src.connection_id })}</option>{/if}
          {#each connections as c (c.id)}<option value={c.id}>{c.name} ({c.kind_label})</option>{/each}
        </select>
      </Field>
      {#if conn}
        <Field
          label={t('List')}
          hint={conn.describe.lists.length === 0 ? t('This connection offers no lists.') : spec?.search ? t('The service searches it as you type, by name, key or words.') : ''}
        >
          <select
            value={listId}
            onchange={(e) => { src.options_id = e.currentTarget.value; block.deeper = undefined; block.starts_on = null; }}
          >
            <option value="">{t('Choose…')}</option>
            {#if listId && !spec}<option value={listId}>{listId}</option>{/if}
            {#each conn.describe.lists.filter((l) => !l.helper) as l (l.id)}<option value={l.id}>{l.label}</option>{/each}
          </select>
        </Field>
        {#if spec?.param}
          <ListParam connection={conn.id} param={spec.param} from={spec.param_from} value={listParam} onchange={(v) => (src.options_id = `${listId}:${v}`)} />
        {/if}
        {#if spec && (!spec.param || listParam)}
          <ListParam
            connection={conn.id}
            param={t('Starts on')}
            from={src.options_id}
            value={block.starts_on?.value ?? ''}
            shown={block.starts_on?.label}
            search={spec.search === true}
            hint={t('Picked from the list; it can be changed in the window. When the last choices are remembered, the last one used comes first.')}
            onchange={(v, label) => (block.starts_on = v ? { value: v, label } : null)}
          />
        {/if}
      {/if}
      {@render scopeOf(spec, block.scope, (v) => (block.scope = v))}
      {#if spec?.inside}
        <!-- the steps the list goes on to, each inside the one before (#136): on up to the one ticked -->
        {@const chain = stepsOf(conn?.describe.lists ?? [], spec)}
        {@const on = block.deeper?.length ?? 0}
        {@const upTo = (n: number) => (n ? chain.slice(0, n).map(({ list, field }, j) => ({ list, field, scope: block.deeper?.[j]?.scope ?? null })) : undefined)}
        <div class="toggles">
          {#each chain as step, i (step.list)}
            {#if i <= on}
              <Toggle
                label={t('Go on to the {list}', { list: step.label.toLowerCase() })}
                checked={i < on}
                onchange={(v) => (block.deeper = upTo(v ? i + 1 : i))}
              />
              {#if i < on}
                {@render scopeOf(conn?.describe.lists.find((l) => l.id === step.list), block.deeper?.[i]?.scope, (v) => (block.deeper![i]!.scope = v))}
              {/if}
            {/if}
          {/each}
          {#if on}
            <!-- side by side by default, each step as wide as the block lets it (#145) -->
            <Toggle label={t('Steps one under the other')} checked={block.stacked === true} onchange={(v) => (block.stacked = v || undefined)} />
          {/if}
          <p class="quiet hint">
            {block.stacked
              ? t('Each step lists what is inside the choice before it, under it in the same box: give the block a row of height per step.')
              : t('Each step lists what is inside the choice before it, beside it in the same box, going on to a new line when the block is too narrow.')}
          </p>
        </div>
      {/if}
      <div class="toggles">
        <Toggle label={t('Remember the last choices')} checked={block.remember !== false} onchange={(v) => (block.remember = v)} />
        <p class="quiet hint">{t('The last five go to the top of the list, and it starts on the last one used.')}</p>
        {#if spec?.none}
          <p class="quiet hint">{t('It can always be left empty: “{none}” comes first.', { none: spec.none })}</p>
        {:else}
          <Toggle label={t('Allow no choice')} checked={block.optional === true} onchange={(v) => (block.optional = v)} />
          <p class="quiet hint">{t('The box can stay empty, or hold something typed or pasted that is not in the list.')}</p>
        {/if}
      </div>
      {#if textBlocks.length > 0}
        <Field
          label={t('Narrow the list by')}
          hint={block.deeper?.length
            ? t('Only the choices of the last step with this text in their name are shown, so one named like the title is easy to find.')
            : t('Only the choices with this text in their name are shown, for example a thread named like the title.')}
        >
          <select
            value={block.narrow_by ?? ''}
            onchange={(e) => (block.narrow_by = e.currentTarget.value || null)}
          >
            <option value="">{t('Nothing: show them all')}</option>
            {#each textBlocks as item (item.id)}<option value={item.id}>{item.title}</option>{/each}
          </select>
        </Field>
      {/if}
    {/if}
  {:else if block.type === 'tags'}
    {@const tagsBlock = block}
    <Field label={t('Title')}><input type="text" bind:value={tagsBlock.title} /></Field>
    <div class="auto-field">
      <span class="auto-title">{t('Starting tags')}</span>
      <p class="quiet hint">
        <Tr text={t('Each line is a tag. Use a value like {value} or {tag}: the tag is there only when the value is found, and a value with several parts ({parts}) gives several tags. At most {max}.', { max: MAX_TAGS })}>
          {#snippet value()}<code>{'{gpu}'}</code>{/snippet}
          {#snippet tag()}<code>{'gpu-{gpu}'}</code>{/snippet}
          {#snippet parts()}<code>a, b</code>{/snippet}
        </Tr>
      </p>
      {#each tagsBlock.tags as _t, i (i)}
        <div class="tagline">
          <input type="text" class="mono" bind:value={tagsBlock.tags[i]} list="tag-variables" aria-label={t('Starting tag {n}', { n: i + 1 })} placeholder={'{gpu}'} />
          <button type="button" aria-label={t('Remove starting tag {n}', { n: i + 1 })} onclick={() => (tagsBlock.tags = tagsBlock.tags.filter((_, n) => n !== i))}>✕</button>
        </div>
      {/each}
      <datalist id="tag-variables">
        {#each variables as v (v.name)}
          <option value={token(v.name)}>{v.description}</option>
          {#if v.name.startsWith('rule.')}<option value={`${v.name.slice(5)}-${token(v.name)}`}>{v.description}</option>{/if}
        {/each}
      </datalist>
      <button type="button" class="start" disabled={tagsBlock.tags.length >= MAX_TAGS} onclick={() => (tagsBlock.tags = [...tagsBlock.tags, ''])}>{t('Add a starting tag')}</button>
    </div>
    <div class="toggles">
      <Toggle label={t('Remember the last tags')} checked={tagsBlock.remember !== false} onchange={(v) => (tagsBlock.remember = v)} />
      <p class="quiet hint">{t('The last five tags used are offered under the box, one click to add.')}</p>
    </div>
    {@const suggestConn = connectionOf(tagsBlock.suggest?.connection_id ?? null)}
    <Field label={t('Suggest from')} hint={t('Tags of the service shown while typing, like Jira\'s labels or a repository\'s labels.')}>
      <select
        aria-label={t('Suggest tags from a connection')}
        value={tagsBlock.suggest?.connection_id ?? ''}
        onchange={(e) => (tagsBlock.suggest = e.currentTarget.value ? { connection_id: e.currentTarget.value, options_id: '' } : null)}
      >
        <option value="">{t('Nothing')}</option>
        {#each connections as c (c.id)}<option value={c.id}>{c.name} ({c.kind_label})</option>{/each}
      </select>
    </Field>
    {#if tagsBlock.suggest && suggestConn}
      {@const sug = tagsBlock.suggest}
      {@const [sugList, sugParam] = splitList(sug.options_id)}
      {@const sugSpec = suggestConn.describe.lists.find((l) => l.id === sugList)}
      <Field label={t('List')} hint={t('Its entries are offered when the box is clicked, to pick several (Jira\'s components, versions or labels).')}>
        <select
          aria-label={t('List the tags come from')}
          value={sugList}
          onchange={(e) => (sug.options_id = e.currentTarget.value)}
        >
          <option value="">{t('Choose…')}</option>
          {#each suggestConn.describe.lists.filter((l) => !l.inside && !l.helper) as l (l.id)}<option value={l.id}>{l.label}</option>{/each}
        </select>
      </Field>
      {#if sugSpec?.param}
        <ListParam connection={suggestConn.id} param={sugSpec.param} from={sugSpec.param_from} value={sugParam} onchange={(v) => (sug.options_id = `${sugList}:${v}`)} />
      {/if}
    {/if}
    {@render sentIn(tagsBlock.id, true)}
  {:else if block.type === 'log_view'}
    <Field label={t('Title')}><input type="text" bind:value={block.title} /></Field>
    <Field label={t('Start with this filter')} hint={t('Only the lines with this text are shown at first (case aside), like error. Empty: every line.')}>
      <input type="text" value={block.filter ?? ''} oninput={(e) => (block.filter = e.currentTarget.value || undefined)} placeholder="error" />
    </Field>
    <div class="toggles">
      <Toggle label={t('Start on the lines written during the recording')} checked={block.during === true} onchange={(v) => (block.during = v || undefined)} />
      <p class="quiet hint">
        {t('Lines that start with a time (2026-11-12 14:03:27, [2026.11.12-14.03.27:123], 14:03:27…) are kept when written during the recording, a few seconds either side, or in the minute before a screenshot. The person can show them all again, or pick two times.')}
      </p>
      <Toggle label={t('The times in the files are UTC')} checked={block.utc === true} onchange={(v) => (block.utc = v || undefined)} />
      <p class="quiet hint">{t('For logs that write UTC rather than this computer\'s time (Unreal Engine\'s, by default). A time that says its zone is read as it says.')}</p>
    </div>
    <div class="toggles">
      <TimeFormatField
        id={`time-format-${block.id}`}
        label={t('How the lines write their time')}
        value={block.time_format ?? ''}
        onchange={(v) => (block.time_format = v.trim() || undefined)}
      />
      <p class="quiet hint">{t('For every file it shows, unless a data rule says it for that file (Data parsing, Files).')}</p>
    </div>
    <p class="quiet hint">
      {t('Shows a file of the window\'s Files blocks line by line. Pick a line to see it whole and copy it; Copy all copies the lines shown. Nothing of it is sent.')}
    </p>
  {:else if block.type === 'tabs'}
    {@const tabsBlock = block}
    <Field label={t('Tabs')} hint={t('{MIN_TABS} to {MAX_TABS}. Click a tab\'s name on the grid to see its blocks: a block dropped inside goes in the tab open.', { MIN_TABS, MAX_TABS })}>
      <ol class="tablist" data-tour="props.tabs">
        {#each tabsBlock.tabs as item, i (i)}
          <li>
            <input type="text" aria-label={t('Name of tab {n}', { n: i + 1 })} bind:value={item.name} placeholder={t('Tab {n}', { n: i + 1 })} />
            <span class="quiet small">{(item.blocks ?? []).length === 1 ? "1 block" : `${(item.blocks ?? []).length} blocks`}</span>
            <button
              type="button"
              class="lock"
              class:on={item.locked}
              aria-pressed={item.locked === true}
              aria-label={item.locked ? t('Unlock {name}', { name: item.name || t('Tab {n}', { n: i + 1 }) }) : t('Lock {name}', { name: item.name || t('Tab {n}', { n: i + 1 }) })}
              title={item.locked ? t('Unlock: its blocks can be moved again') : t('Lock: its blocks stay where they are')}
              onclick={() => { if (item.locked) delete item.locked; else item.locked = true; }}
            ><Icon name={item.locked ? 'lock' : 'unlock'} size={14} /></button>
          </li>
        {/each}
      </ol>
      {@const last = tabsBlock.tabs.at(-1)}
      {@const inLast = (last?.blocks ?? []).length}
      <div class="tabcount">
        <button
          type="button"
          disabled={last?.locked === true || !onblocks}
          title={last?.locked
            ? t('Unlock the last tab first')
            : tabsBlock.tabs.length <= MIN_TABS
              ? t('Takes away the tabs: the blocks of the last tab go, those of the first stay on the grid')
              : inLast
                ? tn('Remove the last tab and its block', t('Remove the last tab and its {n} blocks'), inLast)
                : t('Remove the last tab')}
          onclick={() => onblocks?.(dropLastTab(blocks, tabsBlock.id))}
        >{t('− Tab')}</button>
        <button
          type="button"
          disabled={tabsBlock.tabs.length >= MAX_TABS}
          title={tabsBlock.tabs.length >= MAX_TABS ? t('A Tabs block has at most {MAX_TABS} tabs', { MAX_TABS }) : t('Add a tab at the end')}
          onclick={() => (tabsBlock.tabs = [...tabsBlock.tabs, { name: t('Tab {n}', { n: tabsBlock.tabs.length + 1 }) }])}
        >{t('＋ Tab')}</button>
      </div>
    </Field>
    <Field label={t('Names on the')}>
      <select aria-label={t('Side of the tab names')} value={tabsBlock.side ?? 'top'} onchange={(e) => (tabsBlock.side = e.currentTarget.value === 'top' ? undefined : (e.currentTarget.value as TabSide))}>
        <option value="top">{t('Top')}</option>
        <option value="bottom">{t('Bottom')}</option>
        <option value="left">{t('Left')}</option>
        <option value="right">{t('Right')}</option>
      </select>
    </Field>
    <p class="quiet hint">
      {t('Like a binder: the window shows one tab at a time, and what is typed in the others stays. The blocks in the tabs are sent as any other block; moving the Tabs block takes them along, and removing it removes them.')}
    </p>
  {:else if block.type === 'video'}
    <VideoOptions {block} />
    <EditTools {block} />
  {:else if block.type === 'screenshot'}
    <EditTools {block} />
  {:else if block.type === 'files'}
    <Field label={t('Title')}><input type="text" bind:value={block.title} /></Field>
    <Field label={t('Show these files')} hint={t('One pattern per line, relative to each folder looked in: *.log, logs/**/*.txt')}>
      <textarea rows="3" value={block.include.join('\n')} oninput={(e) => (block.include = lines(e.currentTarget.value))}></textarea>
    </Field>
    <Field label={t('Tick these by default')} hint={t('One pattern per line. Only files listed above can be ticked.')}>
      <textarea rows="2" value={block.preselect.join('\n')} oninput={(e) => (block.preselect = lines(e.currentTarget.value))}></textarea>
    </Field>
    <LookInEditor {block} />
  {:else if block.type === 'sharing_button'}
    <Field label={t('Button label')}><input type="text" bind:value={block.label} placeholder={t('Share')} /></Field>
    <Field label={t('Prompt')} hint={promptBlocks.length ? t('Required for AI chats: the button stays off until it has text.') : t('Add a Text block and set its role to Prompt to use it here.')}>
      <select
        value={block.prompt_block_id ?? ''}
        onchange={(e) => (block.prompt_block_id = e.currentTarget.value || null)}
      >
        <option value="">{t('None')}</option>
        {#each promptBlocks as p (p.id)}<option value={p.id}>{p.title}</option>{/each}
      </select>
    </Field>
    <Field label={t('After sharing')}>
      <select value={block.on_success ?? 'keep_open'} onchange={(e) => (block.on_success = e.currentTarget.value as typeof block.on_success)}>
        <option value="close_window">{t('Close the window')}</option>
        <option value="keep_open">{t('Keep it open')}</option>
      </select>
    </Field>
    <Toggle
      label={t('Open what was made (the ticket, the post) once it is sent')}
      checked={block.open_link === true}
      onchange={(v) => (block.open_link = v || undefined)}
    />
    {@const all = places(block)}
    {@const n = Math.min(shown, all.length - 1)}
    {@const here = place(block, n)}
    {@const target = connectionOf(here.connection_id)}
    {@const fills = fillsFor(here)}
    {@const own = here.mappings.filter((m) => m.source.kind !== 'block')}
    <!-- one press sends to each place in turn (#134): a tab each, like the accounts of a connection -->
    <div class="places-head">
      <h3>{t('Where this button sends')}</h3>
      <p class="quiet small">{t('One press sends to each place in turn. Add a place with +.')}</p>
    </div>
    <div class="places" role="tablist" aria-label={t('Where this button sends')}>
      {#each all as p, i (p.id)}
        {@const c = connectionOf(p.connection_id)}
        <span class="place" class:on={i === n} style={kindStyle(buttonKind(p.connection_id, connections))}>
          <button role="tab" aria-selected={i === n} onclick={() => (shown = i)}>{c ? c.name : t('Choose where')}</button>
          {#if i > 0}
            <button
              class="drop"
              aria-label={t('Stop sending to {place}', { place: c?.name ?? t('this place') })}
              title={t('Stop sending to {place}', { place: c?.name ?? t('this place') })}
              onclick={() => dropPlace(block, i)}
            >✕</button>
          {/if}
        </span>
      {/each}
      <button
        class="plus"
        aria-label={t('Send to one more place')}
        title={all.length >= MAX_PLACES ? t('A button sends to {count} places at most', { count: MAX_PLACES }) : t('Send to one more place')}
        disabled={all.length >= MAX_PLACES}
        onclick={() => addPlace(block)}
      >＋</button>
    </div>
    <div class="place-body" role="tabpanel">
      <Field
        label={t('Share to')}
        hint={connections.length === 0
          ? t('Add a connection on the Connections page first.')
          : (target?.describe.summary ?? '')}
      >
        <select
          value={here.connection_id ?? ''}
          onchange={(e) => (here.connection_id = e.currentTarget.value || null)}
        >
          <option value="">{t('Choose where this shares to')}</option>
          {#if here.connection_id && !target}<option value={here.connection_id}>{t('{connection_id} (missing)', { connection_id: here.connection_id })}</option>{/if}
          {#each connections as c (c.id)}<option value={c.id}>{c.name} ({c.kind_label})</option>{/each}
        </select>
      </Field>
      <SharingPanel
        block={here}
        {blocks}
        kind={buttonKind(here.connection_id, connections)}
        reach={reach[here.id]}
        fallback={target?.capabilities ?? null}
        fields={fieldsFor(here.connection_id).map(({ key, label }) => ({ key, label }))}
      />
      <div class="maps">
        <h3>{t('Fields filled on each share')}</h3>
        {#each fills as f (f.id)}
          <p class="small"><strong>{f.item.name}</strong> <span class="quiet">({stepLines(f.item).length === 1 ? t('1 step') : t('{count} steps', { count: stepLines(f.item).length })})</span></p>
        {:else}
          <p class="quiet small">{t('None. Send a block in a field above, or fill a field from values found in files.')}</p>
        {/each}
        {#each own as m (m.field)}
          <div class="map">
            <span class="small"><strong>{m.field}</strong> = <span class="mono">{m.source.kind === 'rule' ? `{${m.source.value}}` : m.source.value}</span></span>
            <button type="button" onclick={() => void moveToFills(here, m)}>{t('Move to Fill fields')}</button>
            <button type="button" aria-label={t('Remove this field')} onclick={() => (here.mappings = here.mappings.filter((x) => x !== m))}>✕</button>
          </div>
        {/each}
        {#if own.length > 0}<p class="quiet small">{t('Set on this button, by its template or by hand. Fill fields does the same, with conditions.')}</p>{/if}
        {#if moveError}<p class="error small" role="alert">{moveError}</p>{/if}
        <button type="button" onclick={() => go('layouts', 'fields')}>{t('Open Fill fields')}</button>
      </div>
    </div>
  {/if}

  {#if canBeHidden(block)}
    <ShownWhenEditor {block} {blocks} />
  {/if}

  {#if canBeSent(block)}
    {@const buttons = allPlaces}
    {#if buttons.length > 0}
      <section class="sentby" aria-label={t('Sent by')}>
        <h3>{t('Sent by')}</h3>
        <ul>
          {#each buttons as btn (btn.id)}
            {@const r = reach[btn.id]?.blocks.find((x) => x.block_id === block.id)}
            {@const k = buttonKind(btn.connection_id, connections)}
            {#if r}
              {@const l = lineFor(r, btn, k)}
              <li class={l.state} style={kindStyle(k)}>
                <span class="who">{placeName(btn)}</span>
                <span class="icon" aria-hidden="true">{l.icon}</span> {l.text}
              </li>
            {/if}
          {/each}
        </ul>
      </section>
    {/if}
  {/if}

  <fieldset class="rect">
    <legend>{t('Position and size')}</legend>
    <label>{t('Column')}<input type="number" min="1" max={columns} value={block.rect.x + 1} onchange={(e) => setRect({ x: Number(e.currentTarget.value) - 1 })} /></label>
    <label>{t('Row')}<input type="number" min="1" value={block.rect.y + 1} onchange={(e) => setRect({ y: Number(e.currentTarget.value) - 1 })} /></label>
    <label>{t('Width')}<input type="number" min="1" max={columns} value={block.rect.w} onchange={(e) => setRect({ w: Number(e.currentTarget.value) })} /></label>
    <label>{t('Height')}<input type="number" min="1" value={block.rect.h} onchange={(e) => setRect({ h: Number(e.currentTarget.value) })} /></label>
  </fieldset>
  {#if rectError}<p class="error" role="alert">{rectError}</p>{/if}

  {#if isLocked(blocks, block.id)}
    <p class="quiet hint">{t('This block is in a locked tab: unlock the tab (the lock beside its name) to move or remove it.')}</p>
  {:else}
    <button type="button" class="remove" onclick={onremove}>{t('Remove this block')}</button>
  {/if}
</div>

<!-- which of the narrower lists the service offers the dropdown or a step of its path lists (#140) -->
{#snippet scopeOf(list: ConnectionView['describe']['lists'][number] | undefined, value: string | null | undefined, set: (v: string | null) => void)}
  {#if list?.scopes?.length}
    <Field label={t('Lists')}>
      <select value={value ?? ''} onchange={(e) => set(e.currentTarget.value || null)}>
        <option value="">{t('All of them')}</option>
        {#each list.scopes as [id, label] (id)}<option value={id}>{label}</option>{/each}
      </select>
    </Field>
  {/if}
{/snippet}

{#snippet sentIn(blockId: string, several: boolean)}
  <fieldset class="message-of" data-tour="props.sent_in">
    <legend>{t('Sent in')}</legend>
    {#each sendingButtons as m (m.button.id)}
      {@const fields = fieldsFor(m.button.connection_id)}
      <label class="sent">
        <span>{m.name} <span class="quiet">({m.kind ? KIND_NAME[m.kind] : 'service'})</span></span>
        <select
          aria-label={t('Field of {button}', { button: m.name })}
          value={fieldOf(m.button, blockId)}
          onchange={(e) => sendIn(m.button, blockId, e.currentTarget.value)}
        >
          <option value="">{t('Not sent')}</option>
          <!-- tags go best in a field that takes several values: those come first -->
          {#each several ? [...fields.filter((f) => takesSeveral(m.button, f.key)), ...fields.filter((f) => !takesSeveral(m.button, f.key))] : fields as f (f.key)}
            <option value={f.key}>{f.label}{f.required ? ` ${t('(required)')}` : ''}{!several && f.key === m.message ? ' (formatted)' : ''}{several && takesSeveral(m.button, f.key) ? ' (several)' : ''}</option>
          {/each}
        </select>
      </label>
    {:else}
      <p class="quiet hint">
        {several
          ? t('Add a sharing button to the layout to send the tags in one of its fields (Jira labels, hashtags…).')
          : t('Add a sharing button to the layout to send this box in one of its fields (a Jira summary, a description…).')}
      </p>
    {/each}
  </fieldset>
{/snippet}

<style>
  .tagline { display: flex; gap: 6px; }
  .tagline input { flex: 1; min-width: 0; }
  .tagline button { padding: 2px 8px; }
  .start { justify-self: start; }
  .props { display: grid; grid-template-columns: minmax(0, 1fr); gap: 12px; align-content: start; }
  .head { display: flex; gap: 10px; align-items: baseline; }
  .id { font-size: 12px; }
  .issue { font-size: 12.5px; padding: 6px 8px; border-radius: var(--radius-sm); border: 1px solid var(--quiet); }
  .issue.error { border-color: var(--err); background: color-mix(in srgb, var(--err) 12%, transparent); }
  .issue.warning { border-color: var(--warn); background: color-mix(in srgb, var(--warn) 12%, transparent); }
  .issue.debug { border-color: var(--dbg); background: color-mix(in srgb, var(--dbg) 12%, transparent); }
  .toggles { display: grid; gap: 4px; }
  .message-of { border: 1px solid var(--border); border-radius: var(--radius-sm); padding: 6px 10px 8px; margin: 0; display: grid; gap: 4px; }
  .message-of legend { font-weight: 600; font-size: 12.5px; padding: 0 4px; }
  .message-of .sent { display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1fr); gap: 6px; align-items: center; font-size: 13px; }
  .message-of .hint { margin: 0; font-size: 12px; }
  .toggles .hint { margin: 0 0 6px 46px; font-size: 12px; }
  .auto-field { display: grid; gap: 4px; }
  .auto-title { font-weight: 600; font-size: 13px; }
  .maps { display: grid; gap: 8px; }
  /* the places of a button, as tabs over what each sends (#134) */
  .places { display: flex; flex-wrap: wrap; align-items: end; gap: 2px; border-bottom: 1px solid var(--border); }
  .place { display: inline-flex; align-items: center; border-bottom: 2px solid transparent; min-width: 0; }
  .place.on { border-bottom-color: var(--kind-line, var(--accent)); }
  .place button { background: none; border: 0; border-radius: 0; padding: 6px 10px; color: var(--quiet); }
  .place > button[role='tab'] { max-width: 180px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .place.on > button[role='tab'] { color: var(--text); font-weight: 600; }
  .place .drop { padding: 6px 6px 6px 0; font-size: 11px; }
  .places .plus { font-size: 16px; line-height: 1; min-width: 34px; padding: 4px 8px; margin-left: 4px; align-self: center; }
  .place-body { display: grid; gap: 12px; }
  .places-head h3 { font-size: 13px; margin: 0; }
  .places-head p { margin: 2px 0 0; }
  .maps h3 { font-size: 13px; }
  .map { display: flex; flex-wrap: wrap; gap: 6px; align-items: center; padding: 8px; background: var(--surface-2); border-radius: var(--radius-sm); }
  .map > span { flex: 1 1 100%; min-width: 0; overflow-wrap: anywhere; }
  .map button { padding: 2px 8px; }
  .maps > button { justify-self: start; }
  .small { font-size: 12.5px; }
  .sentby h3 { font-size: 13px; margin: 0 0 4px; }
  .sentby ul { list-style: none; margin: 0; padding: 0; display: grid; gap: 4px; }
  .sentby li { font-size: 12.5px; }
  .sentby li.cannot_send { color: var(--text); }
  .sentby li.not_used, .sentby li.switched_off { color: var(--quiet); }
  .who {
    display: inline-block; padding: 0 7px; margin-right: 4px; border-radius: 999px;
    background: var(--kind); color: var(--on-kind); border: 1px solid var(--kind-line); font-size: 11.5px;
  }
  .icon { font-weight: 700; }
  .hintline { grid-column: 1 / -1; }
  .rect { border: 1px solid var(--border); border-radius: var(--radius-sm); display: grid; grid-template-columns: 1fr 1fr; gap: 8px; padding: 8px 10px 10px; }
  .rect legend { font-size: 12px; font-weight: 600; padding: 0 4px; }
  .rect label { display: grid; gap: 2px; font-size: 12.5px; }
  .rect input {
    width: 100%; background: var(--surface); border: 1px solid var(--border-strong);
    border-radius: var(--radius-sm); padding: 4px 6px;
  }
  .error { color: var(--err-text); font-size: 12.5px; }
  .remove { border-color: var(--err); background: color-mix(in srgb, var(--err) 10%, transparent); justify-self: start; }
  .tablist { margin: 0; padding-left: 20px; display: grid; gap: 4px; }
  .tablist li { display: flex; gap: 8px; align-items: center; }
  .tablist input { flex: 1; min-width: 0; }
  .tablist .small { flex: none; font-size: 12px; }
  .tablist .lock { flex: none; display: inline-flex; padding: 4px 6px; color: var(--quiet); }
  .tablist .lock.on { color: var(--accent-text); border-color: var(--accent); }
  .tabcount { display: flex; gap: 6px; margin-top: 6px; }
</style>

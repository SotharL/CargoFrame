<script lang="ts">
  import { t } from '../../lib/i18n/index.svelte';
  // The part of a sharing button's settings that says what it can send and what it does send:
  // the destination's capability table, one line per block, and the rules for the picture and
  // the files. The answers come from the same Rust code that does the sharing.
  import Field from '../../lib/components/Field.svelte';
  import { KIND_NAME, kindKey, kindStyle } from '../../lib/connector';
  import type { Block, Capabilities, Reach, ServiceKind } from '../../lib/types';
  import { DEFAULT_SEND_RULES, MAX_INLINE_KB } from '../../lib/types';
  import { blockName, canBeSent, CAPABILITY_ROWS, lineFor, SUPPORT_ICON, SUPPORT_WORD } from './reach';
  import { applyRoute, currentRoute, isAutomatic, listRouted, NOT_SENT, PROMPT, routeOptions, type RouteField } from './routes';
  import { canUpdate, fillable, setRequired, setUpdate, updateOf, updateOptions } from './updates';
  import type { UpdateMode } from '../../lib/types';

  type SharingBlock = Extract<Block, { type: 'sharing_button' }>;
  let {
    block,
    blocks,
    kind,
    reach,
    fallback = null,
    fields = [],
  }: {
    block: SharingBlock;
    blocks: Block[];
    /** The destination the button really sends to; `null`: it saves a zip on this computer. */
    kind: ServiceKind | null;
    reach: Reach | undefined;
    /** What to show before the backend has answered. */
    fallback?: Capabilities | null;
    /** The fields the destination offers, to choose from when a block is sent in one. */
    fields?: RouteField[];
  } = $props();

  const caps = $derived(reach?.capabilities ?? fallback);
  const rules = $derived({ ...DEFAULT_SEND_RULES, ...block.send });
  // only the blocks a button could send: tabs and log viewers never are, so they are not listed
  const others = $derived(blocks.filter(canBeSent));
  const verdicts = $derived(
    others.map((b) => ({ b, line: reach ? (reach.blocks.find((r) => r.block_id === b.id) ?? null) : null })),
  );
  // what the service takes as it is goes on one line; only what has a catch, or is refused, is explained.
  // A layout that does not record has no use for the video's row.
  const capRows = $derived(caps ? CAPABILITY_ROWS.filter((r) => r.key !== 'video' || isVideo).map((r) => ({ ...r, c: caps[r.key] })) : []);
  const takes = $derived(capRows.filter((r) => r.c.support === 'yes').map((r) => r.label).join(', '));
  const heading = $derived(kind ? t('{service} can take', { service: KIND_NAME[kindKey(kind)] }) : t('Saving a zip on this computer keeps'));

  /** Send `blockId` as `route` (not sent, the prompt, or a field) by changing the button itself. */
  function route(blockId: string, to: string, was: string) {
    const next = applyRoute(block, blockId, to, was);
    block.prompt_block_id = next.prompt_block_id;
    block.mappings = next.mappings;
  }

  const updates = $derived(canUpdate(kind));
  const required = $derived(new Set(block.required ?? []));
  const waitable = $derived(fillable(blocks));

  function setRules(patch: Partial<typeof rules>) {
    block.send = { ...rules, ...patch };
  }
  // a layout with a video block sends the recording where a screenshot layout sends the picture
  const isVideo = $derived(blocks.some((b) => b.type === 'video'));
  const pictureCap = $derived(isVideo ? caps?.video : caps?.screenshot);
  const pictureOff = $derived(pictureCap?.support === 'no');
  const filesOff = $derived(caps?.files.support === 'no');
  const limit = $derived(Math.min(MAX_INLINE_KB, Math.max(1, rules.inline_limit_kb)));
</script>

<section class="panel" style={kindStyle(kind)} aria-label={t('What this button sends')}>
  {#if caps}
    <h3>{heading}</h3>
    <ul class="caps">
      {#if takes}
        <li class="cap yes">
          <span class="icon" aria-hidden="true">{SUPPORT_ICON.yes}</span>
          <span class="what">{takes}</span>
        </li>
      {/if}
      {#each capRows.filter((r) => r.c.support !== 'yes') as row (row.key)}
        {@const c = row.c}
        <li class="cap {c.support}">
          <span class="icon" aria-hidden="true">{SUPPORT_ICON[c.support]}</span>
          <span class="what"><strong>{row.label}</strong> <span class="word">{SUPPORT_WORD[c.support]}</span></span>
          <span class="quiet note">{c.note}</span>
        </li>
      {/each}
    </ul>
  {/if}

  {#if reach && verdicts.length > 0}
    <h3>{t('What this button does with each block')}</h3>
    <ul class="sends">
      {#each verdicts as v (v.b.id)}
        {#if v.line}
          {@const l = lineFor(v.line, block, kind)}
          {@const choosable = kind !== null && (v.b.type === 'text' || v.b.type === 'dropdown' || v.b.type === 'tags')}
          <li class="send {l.state}">
            <span class="icon" aria-hidden="true">{l.icon}</span>
            {#if choosable}
              {@const current = currentRoute(v.line)}
              {@const automatic = isAutomatic(block, kind, v.line)}
              <span class="choose">
                <!-- not a <label>: a click beside a list must not open it (#125); each list has its own name -->
                <span class="pick">
                  <strong>{blockName(v.b)}</strong>
                  <select
                    aria-label={t('{blockName}: what this button does with it', { blockName: blockName(v.b) })}
                    value={current}
                    disabled={v.line.state === 'cannot_send' || automatic}
                    onchange={(e) => route(v.b.id, e.currentTarget.value, current)}
                  >
                    {#each routeOptions(block, blocks, v.b, fields, current) as o (o.value)}
                      <option value={o.value} disabled={o.disabled}>{o.label}</option>
                    {/each}
                  </select>
                </span>
                {#if updates && current !== NOT_SENT && current !== PROMPT}
                  {@const modes = updateOptions(v.b, current)}
                  {#if modes.length > 0}
                    <span class="when">
                      <span class="quiet">{t('On an issue that is there')}</span>
                      <select
                        aria-label={t('{blockName}: what it does to an issue that is there', { blockName: blockName(v.b) })}
                        value={updateOf(block, current)}
                        onchange={(e) => (block.mappings = setUpdate(block, current, e.currentTarget.value as UpdateMode))}
                      >
                        {#each modes as m (m.value)}<option value={m.value}>{m.label}</option>{/each}
                      </select>
                    </span>
                  {/if}
                {/if}
                {#if v.line.state === 'cannot_send'}
                  <span class="quiet note">{l.text}</span>
                {:else if automatic}
                  <span class="quiet note">{t('Always picks the chat to open')}</span>
                {:else if listRouted(block, v.b.id, current)}
                  <span class="quiet note">{t('Sent here by itself: its list is this field’s. Choose “Not sent” to keep it out')}</span>
                {/if}
              </span>
            {:else}
              <span><strong>{blockName(v.b)}</strong>: {l.text}</span>
            {/if}
          </li>
        {/if}
      {/each}
    </ul>
  {/if}

  {#if waitable.length > 0}
    <h3>{t('Before sharing')}</h3>
    <fieldset class="musts">
      <legend class="label">{t('Must be filled')}</legend>
      <span class="boxes">
        {#each waitable as b (b.id)}
          <label class="check">
            <input
              type="checkbox"
              checked={required.has(b.id)}
              onchange={(e) => { const r = setRequired(block, blocks, b.id, e.currentTarget.checked); block.required = r.length > 0 ? r : undefined; }}
            />
            {blockName(b)}
          </label>
        {/each}
      </span>
      <p class="hint quiet">{t('The button waits until these are filled, and the window says which are not.')}</p>
    </fieldset>
  {/if}
  {#if updates}
    <Field
      label={kind === 'jira' ? t('Vote') : t('React')}
      hint={t('Only when an issue that is there is picked. Leave a block’s choice above on “Leave it as it is” to keep what the issue says.')}
    >
      <span class="check">
        <input
          type="checkbox"
          aria-label={kind === 'jira' ? t('Also vote for the issue') : t('Also react to the issue with 👍')}
          checked={block.react ?? false}
          onchange={(e) => (block.react = e.currentTarget.checked || undefined)}
        />
        {kind === 'jira' ? t('Also vote for the issue') : t('Also react to the issue with 👍')}
      </span>
    </Field>
  {/if}

  <h3>{t('Send rules')}</h3>
  <Field
    label={isVideo ? t('Video') : t('Screenshot')}
    hint={pictureOff ? pictureCap?.note : isVideo ? t('Turn off to leave the video out of what this button sends.') : t('Turn off to leave the picture out of what this button sends.')}
  >
    <span class="check">
      <input
        type="checkbox"
        aria-label={isVideo ? t('Send the video') : t('Send the screenshot')}
        checked={rules.screenshot && !pictureOff}
        disabled={pictureOff}
        onchange={(e) => setRules({ screenshot: e.currentTarget.checked })}
      />
      {isVideo ? t('Send the video') : t('Send the screenshot')}
    </span>
  </Field>
  <Field
    label={t('Ticked files')}
    hint={filesOff
      ? caps?.files.note
      : kind === 'claude'
        ? t('Text files can go inside the message, so Claude reads them without opening attachments. Others stay attached.')
        : t('Attach sends them as a zip.')}
  >
    <select
      aria-label={t('Ticked files')}
      value={filesOff ? 'none' : rules.files}
      disabled={filesOff}
      onchange={(e) => setRules({ files: e.currentTarget.value as typeof rules.files })}
    >
      <option value="attach">{t('Attach them')}</option>
      {#if kind === 'claude'}<option value="inline">{t('Write text files into the message')}</option>{/if}
      <option value="none">{t('Leave them out')}</option>
    </select>
  </Field>
  {#if kind === 'claude' && rules.files === 'inline'}
    <Field label={t('Largest text file to write in')} hint={t('Bigger ones stay attached. 1 to {MAX_INLINE_KB} KB.', { MAX_INLINE_KB })}>
      <input
        type="number"
        min="1"
        max={MAX_INLINE_KB}
        aria-label={t('Largest text file to write in (KB)')}
        value={limit}
        onchange={(e) => setRules({ inline_limit_kb: Math.min(MAX_INLINE_KB, Math.max(1, Math.round(Number(e.currentTarget.value) || DEFAULT_SEND_RULES.inline_limit_kb))) })}
      />
    </Field>
  {/if}
</section>

<style>
  .panel { display: grid; gap: 8px; border: 2px solid var(--kind-line); border-radius: var(--radius); padding: 8px 10px 10px; }
  h3 { font-size: 13px; margin: 4px 0 0; }
  ul { list-style: none; margin: 0; padding: 0; display: grid; gap: 4px; }
  .cap { display: grid; grid-template-columns: 16px 1fr; gap: 0 6px; font-size: 12.5px; }
  .cap .note { grid-column: 2; }
  .icon { font-weight: 700; text-align: center; }
  .cap.no .icon { color: var(--err-text); }
  .cap.limited .icon { color: var(--warn-text); }
  .cap.yes .icon { color: var(--ok); }
  .word { color: var(--quiet); font-size: 11.5px; }
  .send { display: grid; grid-template-columns: 16px 1fr; gap: 6px; font-size: 12.5px; padding: 3px 6px; border-radius: var(--radius-sm); }
  .send.cannot_send { background: color-mix(in srgb, var(--err) 10%, transparent); }
  .send.switched_off, .send.not_used { color: var(--quiet); }
  .choose { display: grid; gap: 2px; min-width: 0; }
  .choose .pick { display: flex; flex-wrap: wrap; gap: 4px 8px; align-items: center; }
  .choose select { min-width: 0; max-width: 100%; }
  .check { display: flex; gap: 6px; align-items: center; font-size: 13px; }
  .musts { border: 0; margin: 0; padding: 0; display: grid; gap: 4px; min-width: 0; }
  .musts .label { font-weight: 600; font-size: 13px; padding: 0; }
  .musts .hint { font-size: 12.5px; margin: 0; }
  .boxes { display: flex; flex-wrap: wrap; gap: 4px 14px; }
  .when { display: flex; flex-wrap: wrap; gap: 4px 8px; align-items: center; font-size: 12px; }
</style>

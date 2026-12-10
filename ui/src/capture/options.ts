import type { Api } from '../lib/ipc';
import type { DropdownOption, DropdownState, SessionView } from '../lib/types';
import type { FormValues } from './values';
import { t } from '../lib/i18n/index.svelte';

/** What a dropdown starts on, apart from its first option. */
export interface Memory {
  /** The values used before, newest first: the list starts on the first that is still offered. */
  prefer: string[];
  /** May be left empty: it starts on nothing, whatever was used before. */
  optional: boolean;
  /** The choice set in the builder to start on, after the last one used (#122). */
  start?: { value: string; label: string } | null;
}

/**
 * A dropdown that has its list now: a choice already made is kept, else the last one used that is
 * still offered, else the one the builder set (listed first when the service searches the list,
 * which then holds only what was found), else the first option. An optional one starts on nothing
 * or on the one the builder set.
 */
export function withOptions(
  state: DropdownState,
  options: DropdownOption[],
  chosen: string | null,
  memory: Memory = { prefer: [], optional: false },
): DropdownState {
  const set = memory.start;
  const inList = !!set && options.some((o) => o.value === set.value);
  const given = set && (inList || state.search) ? set : null;
  const list = given && !inList ? [{ ...given, group: null }, ...options] : options;
  const keep = chosen !== null && list.some((o) => o.value === chosen);
  const remembered = memory.prefer.find((v) => list.some((o) => o.value === v));
  const start = memory.optional ? (given?.value ?? '') : (remembered ?? given?.value ?? list[0]?.value ?? null);
  return {
    ...state,
    status: 'ready',
    options: list,
    selected: keep ? chosen : start,
    message: options.length === 0 ? t('The service returned no options') : null,
  };
}

/** A dropdown whose list could not be loaded, with a sentence saying why. */
export function withFailure(
  state: DropdownState,
  message: string,
  reconnect: boolean,
): DropdownState {
  return {
    ...state,
    status: 'needs_connection',
    options: [],
    selected: null,
    message: reconnect ? t('{message} Reconnect it in Settings.', { message }) : message,
  };
}

/**
 * Fetch the list of every dropdown that is still loading. `apply` is called once per dropdown as
 * its answer arrives (they load side by side); an answer for a capture that has since been
 * replaced is dropped.
 */
export async function loadDropdowns(
  api: Pick<Api, 'fetchOptions'>,
  view: SessionView,
  isCurrent: () => boolean,
  apply: (blockId: string, next: (current: DropdownState) => DropdownState) => void,
  memoryOf: (blockId: string) => Memory = () => ({ prefer: [], optional: false }),
): Promise<void> {
  // a list that comes after another choice is asked for once that choice is made (`waitFor`)
  const loading = Object.entries(view.dropdowns).filter(([, d]) => d.status === 'loading' && !d.after?.length);
  await Promise.all(
    loading.map(async ([blockId]) => {
      try {
        const options = await api.fetchOptions(view.session_id, blockId);
        if (isCurrent()) apply(blockId, (cur) => withOptions(cur, options, cur.selected, memoryOf(blockId)));
      } catch (e) {
        const err =
          e && typeof e === 'object' && 'message' in e
            ? (e as { message: string; reconnect?: boolean })
            : { message: String(e), reconnect: false };
        if (isCurrent()) {
          apply(blockId, (cur) => withFailure(cur, err.message, err.reconnect === true));
        }
      }
    }),
  );
}

/**
 * A list that comes after other choices (#82), such as Jira's issue types after the project: the
 * first block not filled yet (its title, to say so), or the choices the list is asked with, in
 * order (`OOP/10001`: Jira's parents after the project and the issue type, #136).
 */
export function waitFor(
  view: SessionView,
  values: Pick<FormValues, 'dropdowns' | 'texts'>,
  after: readonly string[],
): { missing: string } | { given: string } {
  const valueOf = (id: string) => (values.dropdowns[id] ?? values.texts[id] ?? '').trim();
  const missing = after.find((id) => !valueOf(id));
  if (missing !== undefined) {
    const b = view.layout?.blocks.find((x) => x.id === missing);
    return { missing: b && 'title' in b && b.title ? b.title : missing };
  }
  return { given: after.map(valueOf).join('/') };
}

/** A list waiting for a choice: nothing in it, nothing chosen, and a sentence saying what first. */
export const waiting = (state: DropdownState, missing: string): DropdownState => ({
  ...state,
  status: 'waiting',
  options: [],
  selected: null,
  message: t('Choose “{what}” first', { what: missing }),
});

/**
 * What narrows a list (Jira's similar open tickets) as it is asked: `@labels=crash,gpu;components=10`
 * from the blocks that fill those fields now. Empty when none holds anything, so nothing is asked.
 */
export function filterQuery(
  values: Pick<FormValues, 'dropdowns' | 'texts' | 'tags'>,
  filters: readonly { field: string; block: string }[] | undefined,
): string {
  const clean = (v: string) => v.replace(/[,;=?]/g, ' ').trim();
  const parts: string[] = [];
  for (const f of filters ?? []) {
    const raw = values.tags[f.block] ?? [values.dropdowns[f.block] ?? values.texts[f.block] ?? ''];
    const vals = raw.map(clean).filter(Boolean);
    if (vals.length) parts.push(`${f.field}=${vals.join(',')}`);
  }
  return parts.length ? `@${parts.join(';')}` : '';
}

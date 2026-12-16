<script lang="ts">
  // A value picked by name from a service's own list, or typed: the value after a list's colon
  // (`issue_types:PROJ`, `suggestions:customfield_10050`: Jira's fields, its projects, #115), or
  // the choice a dropdown starts on (#122). What is typed that the list does not hold is kept as it is.
  import { t } from '../../lib/i18n/index.svelte';
  import Field from '../../lib/components/Field.svelte';
  import Combobox from '../../lib/components/Combobox.svelte';
  import { getApi } from '../../lib/ipc';
  import type { ComboOption } from '../../lib/types';

  let { connection, param, from, value, shown = value, search = false, hint = t('The list is read for this value.'), adds = false, onchange }: {
    connection: string;
    /** What the value is (`project key`, `field`). */
    param: string;
    /** The list it is picked from, if the service has one. */
    from?: string;
    value: string;
    /** The name of the value, when the list does not hold it yet (a list the service searches). */
    shown?: string;
    /** The service searches the list as it is typed (teams, people). */
    search?: boolean;
    hint?: string;
    /** Each value adds one to a list: typed ones count once done (Enter or leaving), then the box empties. */
    adds?: boolean;
    onchange: (value: string, label: string) => void;
  } = $props();

  let options = $state<ComboOption[]>([]);
  let asked = 0;
  const ask = (list: string) => {
    const n = ++asked;
    void getApi().then((api) => api.previewOptions(connection, list)).then((o) => n === asked && (options = o), () => {});
  };
  $effect(() => {
    const list = from;
    options = [];
    if (list) ask(list);
  });
  let wait: ReturnType<typeof setTimeout> | undefined;
  const query = (q: string) => {
    clearTimeout(wait);
    wait = setTimeout(() => from && ask(q.trim() ? `${from}?${q.trim()}` : from), 250);
  };
  $effect(() => () => clearTimeout(wait));
  const label = $derived(param[0]!.toUpperCase() + param.slice(1));
  const pick = (v: string) => onchange(v.trim(), options.find((o) => o.value === v)?.label ?? v.trim());
</script>

<Field {label} {hint}>
  {#if from}
    <Combobox {options} also={value ? [{ value, label: shown }] : []} {value} free {label} remote={search} onquery={search ? query : undefined} placeholder={t('Type to search…')} onchange={pick} />
  {:else if adds}
    <input type="text" onchange={(e) => { pick(e.currentTarget.value); e.currentTarget.value = ''; }} />
  {:else}
    <input type="text" {value} oninput={(e) => onchange(e.currentTarget.value.trim(), e.currentTarget.value.trim())} />
  {/if}
</Field>

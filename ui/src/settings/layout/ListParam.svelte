<script lang="ts">
  // The value after a list's colon (`issue_types:PROJ`, `suggestions:customfield_10050`): picked by
  // name from the service's own list when it says which (Jira's fields, its projects: #115), or
  // typed. What is typed that the list does not hold is kept as it is.
  import { t } from '../../lib/i18n/index.svelte';
  import Field from '../../lib/components/Field.svelte';
  import Combobox from '../../lib/components/Combobox.svelte';
  import { getApi } from '../../lib/ipc';
  import type { ComboOption } from '../../lib/types';

  let { connection, param, from, value, onchange }: {
    connection: string;
    /** What the value is (`project key`, `field`). */
    param: string;
    /** The list it is picked from, if the service has one. */
    from?: string;
    value: string;
    onchange: (value: string) => void;
  } = $props();

  let options = $state<ComboOption[]>([]);
  $effect(() => {
    const list = from;
    options = [];
    if (list) void getApi().then((api) => api.previewOptions(connection, list)).then((o) => (options = o), () => {});
  });
  const label = $derived(param[0]!.toUpperCase() + param.slice(1));
</script>

<Field {label} hint={t('The list is read for this value.')}>
  {#if from}
    <Combobox {options} {value} free {label} placeholder={t('Type to search…')} onchange={(v) => onchange(v.trim())} />
  {:else}
    <input type="text" {value} oninput={(e) => onchange(e.currentTarget.value.trim())} />
  {/if}
</Field>

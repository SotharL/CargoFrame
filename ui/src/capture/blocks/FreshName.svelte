<script lang="ts">
  // The name of what a choice makes new with the share (Jira's "New parent issue", #146): typed
  // under the choice, kept in it (`@new:<name>`). Left empty, the service names it as it does by
  // default: the ticket's summary.
  import { t } from '../../lib/i18n/index.svelte';
  import { freshName, named } from '../../lib/recent';

  let { value = $bindable() }: { value: string } = $props();
</script>

<input
  class="fresh"
  type="text"
  aria-label={t('Name of the new one')}
  placeholder={t('Name of the new one (empty: the summary)')}
  value={freshName(value)}
  oninput={(e) => (value = named(e.currentTarget.value))}
/>

<style>
  .fresh { width: 100%; min-width: 0; }
</style>

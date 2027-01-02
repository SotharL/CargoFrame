<script lang="ts">
  import Icon from '../../lib/components/Icon.svelte';
  import { t } from '../../lib/i18n/index.svelte';
  // The list of all guides, at the foot of the sidebar.
  import { startTour } from './tourState.svelte';
  import { TOURS } from './tours';

  // Each service's own guide is on its connection's card (its Guide button, #96): here, the
  // guides about using CargoFrame, with one general way to connect a service.
  const usage = TOURS.filter((t) => !t.id.startsWith('connect-'));

  /** Open or not: the folded sidebar's book opens it. */
  let { open = $bindable(false) }: { open?: boolean } = $props();
  function pick(id: string) {
    open = false;
    startTour(id);
  }
</script>

<details class="menu" bind:open data-tour="nav.guides">
  <summary><Icon name="book" size={18} />{t('Guides')}</summary>
  <ul>
    {#each usage as item (item.id)}
      <li><button type="button" onclick={() => pick(item.id)}>{item.title}</button></li>
    {/each}
  </ul>
</details>

<style>
  .menu { padding: 0 4px; }
  summary { cursor: pointer; padding: 8px 10px; border-radius: var(--radius-sm); font-weight: 600; display: flex; gap: 10px; align-items: center; list-style: none; }
  summary:hover { background: color-mix(in srgb, var(--text) 7%, transparent); }
  summary::-webkit-details-marker { display: none; }
  summary :global(.icon) { color: var(--quiet); }
  ul { list-style: none; margin: 4px 0 0; padding: 0; display: grid; gap: 1px; }
  button {
    width: 100%; text-align: left; border: 0; background: transparent; padding: 5px 10px;
    border-radius: var(--radius-sm); font-size: 12.5px;
  }
  button:hover { background: color-mix(in srgb, var(--text) 7%, transparent); }
</style>

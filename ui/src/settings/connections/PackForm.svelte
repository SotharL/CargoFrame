<script lang="ts">
  // The settings of a downloaded connector's connection, as its pack describes them: each one a
  // box (or a list), and the way to sign in when the pack offers several. Its texts come
  // translated from the pack.
  import { t } from '../../lib/i18n/index.svelte';
  import Field from '../../lib/components/Field.svelte';
  import type { Connection, PackView } from '../../lib/types';

  type PackConnection = Extract<Connection, { kind: 'pack' }>;
  let {
    value = $bindable(),
    pack,
    connections = [],
  }: {
    value: PackConnection;
    /** `null` when the connector is not on this computer. */
    pack: PackView | null;
    /** The person's other connections, for a setting that borrows one's sign-in. */
    connections?: { id: string; name: string; kind: string }[];
  } = $props();

  const authId = $derived(value.values['auth'] ?? pack?.auth[0]?.id ?? '');
  const auth = $derived(pack?.auth.find((a) => a.id === authId) ?? pack?.auth[0]);
  const shown = $derived((pack?.settings ?? []).filter((s) => s.with_auth.length === 0 || s.with_auth.includes(authId)));

  // a new connection starts with the pack's defaults
  $effect(() => {
    if (!pack) return;
    for (const s of pack.settings) {
      if (value.values[s.key] === undefined && s.default) value.values[s.key] = s.default;
    }
    if (pack.auth.length > 1 && !value.values['auth']) value.values['auth'] = pack.auth[0]!.id;
  });
</script>

{#if !pack}
  <p class="quiet">{t('This connector is not on this computer. Download it again in New connection: the settings below are kept.')}</p>
{:else}
  {#if pack.auth.length > 1}
    <Field label={t('Sign in with')} tour="pack.auth">
      <select bind:value={value.values['auth']}>
        {#each pack.auth as a (a.id)}<option value={a.id}>{a.label}</option>{/each}
      </select>
    </Field>
  {/if}
  {#if auth?.hint}<p class="quiet">{auth.hint}</p>{/if}
  {#each shown as s (s.key)}
    <Field label={s.label + (s.required ? ' *' : '')} hint={s.hint} tour={`pack.${s.key}`}>
      {#if s.kind === 'choice'}
        <select bind:value={value.values[s.key]}>
          {#each s.options as o (o.value)}<option value={o.value}>{o.label}</option>{/each}
        </select>
      {:else if s.kind === 'connection'}
        {@const mine = connections.filter((c) => c.kind === s.of)}
        <select bind:value={value.values[s.key]}>
          <option value="">{t('Pick a connection')}</option>
          {#each mine as c (c.id)}<option value={c.id}>{c.name}</option>{/each}
        </select>
        {#if mine.length === 0}<span class="quiet">{t('Add that connection first.')}</span>{/if}
      {:else}
        <input
          type="text"
          inputmode={s.kind === 'number' ? 'numeric' : s.kind === 'url' ? 'url' : undefined}
          bind:value={value.values[s.key]}
          placeholder={s.placeholder || s.default}
        />
      {/if}
    </Field>
  {/each}
  {#if !pack.signed}
    <p class="warn" role="note">{t('Loaded by hand in debug mode: not signed by the CargoFrame project.')}</p>
  {/if}
{/if}

<style>
  .warn { color: var(--warn-text); font-size: 12.5px; }
</style>

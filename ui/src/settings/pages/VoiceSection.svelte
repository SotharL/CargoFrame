<script lang="ts">
  import { LANGUAGES, t } from '../../lib/i18n/index.svelte';
  // Typing by voice (0.9.5, #182), in Preferences: its switch on the title's line (#189); on, the
  // microphone (#188), the model that listens (downloaded here, like a connector; named by what it
  // is for, #191), the language spoken, and writing it in English. Off, nothing else shows and
  // the microphone and the model are let go.
  import { onDestroy, onMount } from 'svelte';
  import Section from '../../lib/components/Section.svelte';
  import Toggle from '../../lib/components/Toggle.svelte';
  import { getApi } from '../../lib/ipc';
  import type { General, Voice, VoiceModel } from '../../lib/types';

  let {
    general = $bindable(),
    save,
    languageName,
  }: {
    general: General;
    save: (action: () => Promise<void>) => Promise<void>;
    /** The language the windows are in now. */
    languageName: string;
  } = $props();

  const fallback: Voice = { enabled: false, model: 'base', language: 'ui', translate: false, microphone: '', denoise: true };
  let voice = $state<Voice>({ ...fallback, ...general.voice });
  let models = $state<VoiceModel[]>([]);
  let microphones = $state<string[]>([]);
  let failed = $state('');
  let stop: (() => void) | undefined;

  const mb = (bytes: number) => t('{n} MB', { n: Math.round(bytes / 1_000_000) });

  async function refresh() {
    models = await (await getApi()).voiceModels().catch(() => models);
  }

  async function listMicrophones() {
    microphones = await (await getApi()).voiceMicrophones().catch(() => []);
  }

  onMount(async () => {
    await refresh();
    if (voice.enabled) void listMicrophones();
    stop = await (await getApi()).onVoiceChanged(() => void refresh());
  });
  onDestroy(() => stop?.());

  function keep() {
    general.voice = { ...voice };
    return save(async () => (await getApi()).setGeneral({ ...general }));
  }

  function onSwitch(on: boolean) {
    if (on) void listMicrophones();
    return keep();
  }

  async function download(id: string) {
    failed = '';
    try {
      await (await getApi()).voiceDownload(id);
      await refresh();
    } catch (e) {
      failed = String(e);
    }
  }

  async function remove(id: string) {
    failed = '';
    try {
      await (await getApi()).voiceRemove(id);
      await refresh();
    } catch (e) {
      failed = String(e);
    }
  }

  function choose(id: string) {
    voice.model = id;
    return keep();
  }

  const chosen = $derived(models.find((m) => m.id === voice.model));
  /** A microphone picked before and not plugged in now is still offered, marked. */
  const missing = $derived(!!voice.microphone && microphones.length > 0 && !microphones.includes(voice.microphone));
</script>

<Section
  title={t('Typing by voice')}
  tour="prefs.voice"
  hint={t('Fill any field of the CargoFrame window by speaking: the words in a text, the closest choice in a dropdown or the tags. The microphone is heard on this computer only; nothing of it is sent or kept.')}
>
  {#snippet aside()}
    <span class="switch"><Toggle label={t('Typing by voice')} hideLabel bind:checked={voice.enabled} onchange={onSwitch} /></span>
  {/snippet}
  {#if voice.enabled}
    {#if chosen && !chosen.installed}
      <p class="warn" role="status">{t('Download the {name} model below: the microphone waits for it.', { name: chosen.name })}</p>
    {/if}

    <label class="row">
      <span>{t('Microphone')}</span>
      <select bind:value={voice.microphone} onchange={keep}>
        <option value="">{microphones[0] ? t("The computer's default ({name})", { name: microphones[0] }) : t("The computer's default")}</option>
        {#each microphones as m (m)}
          <option value={m}>{m}</option>
        {/each}
        {#if missing}<option value={voice.microphone}>{t('{name} (not plugged in)', { name: voice.microphone })}</option>{/if}
      </select>
    </label>
    <Toggle label={t('Reduce background noise')} bind:checked={voice.denoise} onchange={keep} />
    <p class="quiet hint">{t('Takes out a fan, a hum or a keyboard before listening, so they are not written as words.')}</p>

    <div class="models" role="radiogroup" aria-label={t('Voice model')}>
      {#each models as m (m.id)}
        <div class="model" class:on={m.id === voice.model}>
          <label class="pick">
            <input type="radio" name="voice-model" checked={m.id === voice.model} onchange={() => choose(m.id)} />
            <span class="name">{m.name}</span>
            <span class="quiet what">{m.label} · {mb(m.bytes)}</span>
          </label>
          <span class="act">
            {#if m.downloading}
              <progress max={m.downloading[1] || m.bytes} value={m.downloading[0]} aria-label={t('Downloading {name}', { name: m.name })}></progress>
            {:else if m.installed}
              <span class="quiet">{t('Downloaded')}</span>
              <button type="button" class="link" onclick={() => remove(m.id)}>{t('Remove')}</button>
            {:else}
              <button type="button" class="primary" onclick={() => download(m.id)}>{t('Download')}</button>
            {/if}
          </span>
          {#if m.problem}<p class="err selectable">{t('The download did not finish: {problem}', { problem: m.problem })}</p>{/if}
        </div>
      {/each}
    </div>
    {#if failed}<p class="err selectable" role="alert">{failed}</p>{/if}
    <p class="quiet hint">{t('Downloaded from Hugging Face (whisper.cpp models) when you press Download, and kept only if it is exactly the expected file.')}</p>

    <label class="row">
      <span>{t('Language spoken')}</span>
      <select bind:value={voice.language} onchange={keep}>
        <option value="ui">{t('The language of CargoFrame ({name})', { name: languageName })}</option>
        <option value="auto">{t('Guess it from what is said')}</option>
        {#each LANGUAGES as l (l.code)}
          <option value={l.code} lang={l.code}>{l.name}</option>
        {/each}
      </select>
    </label>
    <Toggle label={t('Write it in English, whatever the language spoken')} bind:checked={voice.translate} onchange={keep} />
    <p class="quiet hint">{t('The models can translate into English only.')}</p>
  {/if}
</Section>

<style>
  .switch { margin-left: auto; }
  .models { display: grid; gap: 6px; }
  .model {
    display: grid; grid-template-columns: minmax(0, 1fr) auto; align-items: center; gap: 4px 12px;
    padding: 8px 10px; border: 1px solid var(--border); border-radius: var(--radius-sm); background: var(--surface-2);
  }
  .model.on { border-color: var(--accent); background: color-mix(in srgb, var(--accent) 6%, var(--surface)); }
  .pick { display: flex; align-items: baseline; gap: 8px; flex-wrap: wrap; min-width: 0; cursor: pointer; }
  .name { font-weight: 600; }
  .what { font-size: 12.5px; }
  .act { display: flex; align-items: center; gap: 10px; }
  .act progress { width: 120px; accent-color: var(--accent); }
  .model .err { grid-column: 1 / -1; }
  .err { margin: 0; color: var(--err-text); font-size: 12.5px; }
  .warn { margin: 0; color: var(--warn-text, var(--quiet)); font-size: 12.5px; }
  .hint { margin: 0; font-size: 12.5px; }
  .row { display: flex; align-items: center; gap: 12px; flex-wrap: wrap; }
  .row select { max-width: 100%; min-width: 0; }
  .link { border: 0; background: none; padding: 0; color: var(--accent-text); font: inherit; cursor: pointer; }
</style>

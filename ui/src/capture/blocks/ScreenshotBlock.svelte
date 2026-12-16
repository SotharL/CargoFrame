<script lang="ts">
  import { t } from '../../lib/i18n/index.svelte';
  import Editor from '../editor/Editor.svelte';
  import { afterPaint } from '../../lib/paint';
  import type { EditTool, TextReading } from '../../lib/types';

  let {
    original,
    size,
    edited = $bindable(false),
    onpainted,
    reader,
    off = [],
  }: {
    original: Blob;
    size: { width: number; height: number };
    edited?: boolean;
    /** Called once the picture is on screen. */
    onpainted?: () => void;
    /** Reads the text in a part of the picture (the "Read text" tool). */
    reader?: (png: Blob, attempt: number) => Promise<TextReading>;
    /** The editing tools the layout turned off. */
    off?: EditTool[];
  } = $props();

  let bitmap = $state<ImageBitmap | null>(null);
  let failed = $state<string | null>(null);
  let editor = $state<ReturnType<typeof Editor>>();

  $effect(() => {
    let cancelled = false;
    bitmap = null;
    failed = null;
    let made: ImageBitmap | null = null;
    createImageBitmap(original).then(
      (b) => { if (!cancelled) bitmap = made = b; else b.close(); },
      (e) => { if (!cancelled) failed = String(e); },
    );
    // the decoded picture (tens of MB at 4K) is let go at once, not when memory is collected
    return () => { cancelled = true; made?.close(); };
  });

  $effect(() => {
    if (bitmap) afterPaint(() => onpainted?.());
  });

  /** The picture to send, with the person's edits. */
  export function exportImage(): Promise<Blob> {
    return editor ? editor.exportImage() : Promise.resolve(original);
  }
</script>

<div class="shot">
  {#if bitmap}
    <Editor bind:this={editor} image={bitmap} {original} {size} bind:edited {reader} {off} />
  {:else if failed}
    <p class="quiet">{t('The screenshot could not be shown: {failed}', { failed })}</p>
  {:else}
    <p class="quiet">{t('Loading the screenshot…')}</p>
  {/if}
</div>

<style>
  .shot { height: 100%; min-height: 0; }
</style>

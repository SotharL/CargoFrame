<script lang="ts">
  // Status chip: colour + mark + label, so colour is never the only signal. `info` is a plain
  // fact in the accent colour (a time with no target).
  import StatusMark, { type Status } from './StatusMark.svelte';
  let { kind, label }: { kind: Status; label: string } = $props();
</script>

<span class="chip {kind}">
  <StatusMark {kind} />
  {label}
</span>

<style>
  .chip {
    --c: var(--quiet);
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 2px 8px;
    border: 1px solid var(--c);
    border-radius: 999px;
    background: color-mix(in srgb, var(--c) 14%, transparent);
    font-size: 12px;
    line-height: 18px;
    white-space: nowrap;
  }
  .ok { --c: var(--ok); }
  .warn { --c: var(--warn); }
  .err { --c: var(--err); }
  .dbg { --c: var(--dbg); }
  .info { --c: var(--accent); }
</style>

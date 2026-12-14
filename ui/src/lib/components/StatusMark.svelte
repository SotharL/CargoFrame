<script lang="ts" module>
  /** What a mark says: went, needs a look, did not go, for the developer, a plain fact. */
  export type Status = 'ok' | 'warn' | 'err' | 'dbg' | 'info';
</script>

<script lang="ts">
  // A solid mark for a status (#148): a filled disc in the status's colour with a bold glyph cut
  // in it, drawn the same at every size, popping in once when it appears. It is decoration: the
  // text or button beside it says what it means, so colour is never the only signal.
  let { kind, size = 14 }: { kind: Status; size?: number } = $props();

  const glyph: Record<Status, string> = {
    ok: 'M7 12.5l3.2 3.2L17 9',
    warn: 'M12 7v6.5M12 17v.01',
    err: 'M8.5 8.5l7 7M15.5 8.5l-7 7',
    dbg: 'M9.5 9.5a2.5 2.5 0 114 2c-.9.6-1.5 1.1-1.5 2.2M12 17v.01',
    info: 'M12 11v6M12 7.5v.01',
  };
</script>

<svg class="mark {kind}" viewBox="0 0 24 24" width={size} height={size} aria-hidden="true">
  <circle cx="12" cy="12" r="11" />
  <path d={glyph[kind]} />
</svg>

<style>
  /* No fill mode: once it has played, the animation is over and the mark goes back to being painted
     with the page. Holding the last frame (`both`) kept every mark on a layer of its own, which
     pulled the buttons and the grid around it onto layers too and left copies of them on screen
     while scrolling in Windows' web view (0.9.3). */
  .mark { display: block; flex: none; animation: pop 0.18s cubic-bezier(0.2, 0.9, 0.3, 1.3); }
  circle { fill: var(--c); }
  path { fill: none; stroke: var(--on-c, #1f1e1d); stroke-width: 2.8; stroke-linecap: round; stroke-linejoin: round; }
  .ok { --c: var(--ok); }
  .warn { --c: var(--warn); }
  .err { --c: var(--err); }
  .dbg { --c: var(--dbg); }
  .info { --c: var(--accent); }
  @keyframes pop {
    from { transform: scale(0.4); opacity: 0; }
  }
  @media (prefers-reduced-motion: reduce) {
    .mark { animation: none; }
  }
</style>

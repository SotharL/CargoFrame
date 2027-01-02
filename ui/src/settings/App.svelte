<script lang="ts">
  import { t } from '../lib/i18n/index.svelte';
  import { onMount, tick } from 'svelte';
  import { GROUP_TITLES, PAGES, type PageGroup } from './nav';
  import { go, parseTarget, restore, route } from './route.svelte';
  import Preferences from './pages/Preferences.svelte';
  import Triggers from './pages/Triggers.svelte';
  import DataFields from './pages/DataFields.svelte';
  import Layouts from './pages/LayoutsArea.svelte';
  import Connections from './pages/Connections.svelte';
  import VideoPage from './pages/Video.svelte';
  import FilesPage from './pages/FilesPage.svelte';
  import System from './pages/System.svelte';
  import Icon from '../lib/components/Icon.svelte';
  import Guide from './guide/Guide.svelte';
  import GuideMenu from './guide/GuideMenu.svelte';
  import { guide, startTour } from './guide/tourState.svelte';
  import { setupState } from './setupState.svelte';
  import Placeholder from './pages/Placeholder.svelte';
  import Chip from '../lib/components/Chip.svelte';
  import Logo from '../lib/components/Logo.svelte';
  import { getApi } from '../lib/ipc';
  import { hasAll, pagesNamed, placeOf, search, wordsOf, type Finding } from './search';

  let trayAvailable = $state(true);
  const page = $derived(route.page);

  onMount(() => {
    restore(location.search);
    // after an install or an update, the program asks for its tour (it can be skipped)
    const tour = new URLSearchParams(location.search).get('tour');
    if (tour) startTour(tour);
    let stop: (() => void) | undefined;
    getApi().then(async (api) => {
      trayAvailable = (await api.appInfo()).tray_available;
      // the number on the System tab, before that page is ever opened
      api.getSetup().then((r) => (setupState.missing = r.missing)).catch(() => {});
      // "Edit layout" in the CargoFrame window asks an open Settings window to move.
      stop = await api.onNavigate((target) => {
        const [where, tour] = target.split('&tour=');
        const t = parseTarget(where);
        if (t) go(t.page, t.arg);
        if (tour) startTour(tour);
      });
    });
    return () => stop?.();
  });

  const current = $derived(PAGES.find((p) => p.id === page)!);
  const groups = (['start', 'capture', 'app'] as PageGroup[]).map((g) => ({ id: g, pages: PAGES.filter((p) => p.group === g) }));

  // Search: while there are words in the box, the sidebar lists only what has them, and the
  // sections of the page shown that do not are greyed out.
  let query = $state('');
  let searchBox = $state<HTMLInputElement>();
  const words = $derived(wordsOf(query));
  const found = $derived(search(query));
  const results = $derived.by(() => {
    const named = pagesNamed(query);
    return PAGES.map((p) => ({ page: p, findings: found.filter((f) => f.page === p.id) })).filter(
      (r) => r.findings.length > 0 || named.includes(r.page.id),
    );
  });
  let mainEl = $state<HTMLElement>();

  /** What a section says: its text, and the names its controls carry (a switch's label…). */
  function said(sec: HTMLElement): string {
    const names = [...sec.querySelectorAll('[aria-label], [title], [placeholder]')].map(
      (e) => `${e.getAttribute('aria-label') ?? ''} ${e.getAttribute('title') ?? ''} ${e.getAttribute('placeholder') ?? ''}`,
    );
    return `${sec.textContent ?? ''} ${names.join(' ')}`;
  }

  /** Grey out the sections of the page shown that do not have the words (in what they say, or
   *  in the words the search knows them by). */
  function dim() {
    if (!mainEl) return;
    const known = found.filter((f) => f.page === page && f.section).map((f) => t(f.section!));
    for (const sec of mainEl.querySelectorAll<HTMLElement>('section')) {
      const title = sec.querySelector('h2')?.textContent?.trim() ?? '';
      const keep = words.length === 0 || known.includes(title) || hasAll(said(sec), words);
      sec.classList.toggle('search-dim', !keep);
    }
  }
  $effect(() => {
    void found;
    void page;
    if (!mainEl) return;
    dim();
    if (words.length === 0) return;
    // the page fills in as it loads: look again when it changes, at most once a frame
    let queued = false;
    const watch = new MutationObserver(() => {
      if (queued) return;
      queued = true;
      requestAnimationFrame(() => {
        queued = false;
        dim();
      });
    });
    watch.observe(mainEl, { childList: true, subtree: true });
    return () => watch.disconnect();
  });

  // the window (or a test) can close while a finding is still being looked for
  let alive = true;
  $effect(() => () => {
    alive = false;
  });

  /** Go to a finding and show it: the page, scrolled to it, which lights up a moment. */
  async function show(f: Finding) {
    go(f.page, f.arg ?? null);
    for (let i = 0; i < 20; i++) {
      await tick();
      if (!alive) return;
      const el = placeOf(f);
      if (el) {
        el.scrollIntoView?.({ block: 'center', behavior: 'smooth' });
        el.classList.remove('search-found');
        void el.offsetWidth;
        el.classList.add('search-found');
        setTimeout(() => el.classList.remove('search-found'), 1800);
        return;
      }
      await new Promise((r) => setTimeout(r, 50));
      if (!alive) return;
    }
  }

  // The sidebar folded to its icons, for more room on a small screen; the names stay for screen
  // readers and as tooltips. Kept for the next time.
  const FOLDED = 'cargoframe.settings.folded';
  let foldedSaved = $state(readFolded());
  // a guide shows the sidebar's names while it runs
  const folded = $derived(foldedSaved && !guide.tour);
  function readFolded(): boolean {
    try { return localStorage.getItem(FOLDED) === '1'; } catch { return false; }
  }
  /** The guide list open: the book of the folded sidebar shows the names and opens it. */
  let guidesOpen = $state(false);
  async function fold(next: boolean, focusSearch = false) {
    foldedSaved = next;
    try { localStorage.setItem(FOLDED, next ? '1' : '0'); } catch { /* storage can be unavailable */ }
    if (focusSearch) {
      await tick();
      searchBox?.focus();
      searchBox?.select();
    }
  }

  function clearSearch() {
    query = '';
    searchBox?.focus();
  }

  function onWindowKey(e: KeyboardEvent) {
    if ((e.ctrlKey || e.metaKey) && !e.altKey && e.key.toLowerCase() === 'f') {
      e.preventDefault();
      if (folded) void fold(false, true);
      searchBox?.focus();
      searchBox?.select();
    }
  }

  function onNavKey(e: KeyboardEvent) {
    if (e.key !== 'ArrowDown' && e.key !== 'ArrowUp') return;
    e.preventDefault();
    const i = PAGES.findIndex((p) => p.id === page);
    const next = PAGES[(i + (e.key === 'ArrowDown' ? 1 : PAGES.length - 1)) % PAGES.length]!;
    go(next.id);
    queueMicrotask(() => document.getElementById(`nav-${next.id}`)?.focus());
  }
</script>

<svelte:window onkeydown={onWindowKey} />

<div class="shell" class:folded>
  <nav aria-label={t('Settings sections')}>
    <div class="brand">
      {#if folded}<Logo size={26} />{:else}<Logo variant="wordmark" size={26} />{/if}
    </div>
    {#if folded}
      <!-- folded, the search and the guides show the names again (#185) -->
      <button type="button" class="item find" data-tour="nav.search" aria-label={t('Search settings')} title={t('Search settings (Ctrl+F)')} onclick={() => fold(false, true)}
        ><Icon name="search" size={18} /></button>
    {:else}
    <div class="search" role="search" data-tour="nav.search">
      <input
        bind:this={searchBox}
        bind:value={query}
        type="text"
        placeholder={t('Search settings')}
        aria-label={t('Search settings')}
        title={t('Search settings (Ctrl+F)')}
        autocomplete="off"
        spellcheck="false"
        onkeydown={(e) => {
          if (e.key === 'Escape' && query) {
            e.preventDefault();
            clearSearch();
          } else if (e.key === 'Enter' && found[0]) {
            e.preventDefault();
            void show(found[0]);
          }
        }}
      />
      {#if query}
        <button type="button" class="clear" aria-label={t('Clear the search')} title={t('Clear the search')} onclick={clearSearch}>×</button>
      {/if}
    </div>
    {/if}
    {#if words.length > 0 && !folded}
      <div class="results" aria-live="polite">
        {#each results as r (r.page.id)}
          <button type="button" class="item" class:on={page === r.page.id} aria-current={page === r.page.id ? 'page' : undefined} onclick={() => go(r.page.id)}>{r.page.title}</button>
          {#each r.findings as f (f.title)}
            <button type="button" class="found" onclick={() => show(f)}>{f.title}</button>
          {/each}
        {:else}
          <p class="quiet none">{t('No setting has these words.')}</p>
        {/each}
      </div>
    {:else}
    {#each groups as g (g.id)}
      <!-- folded, its name is a faint line in the same place, so each icon keeps its height -->
      <p class="group" id="group-{g.id}">{GROUP_TITLES[g.id]}</p>
      <div role="group" aria-labelledby="group-{g.id}" class="pages">
        {#each g.pages as p (p.id)}
          <button
            id="nav-{p.id}"
            class="item"
            class:on={page === p.id}
            aria-current={page === p.id ? 'page' : undefined}
            tabindex={page === p.id ? 0 : -1}
            onkeydown={onNavKey}
            title={p.title}
            onclick={() => go(p.id)}
            ><Icon name={p.icon} size={18} /><span class="label" class:sr-only={folded}>{p.title}</span>{#if p.id === 'system' && setupState.missing > 0}<span class="count" aria-label={t('{missing} missing', { missing: setupState.missing })}>{setupState.missing}</span>{/if}</button
          >
        {/each}
      </div>
    {/each}
    {/if}
    <!-- the arrow that folds and unfolds the sidebar, on its own line above the guides, where
         it stays folded too (#200) -->
    <div class="foot">
      <button
        type="button"
        class="item fold"
        aria-expanded={!folded}
        aria-label={folded ? t('Unfold the sidebar') : t('Fold the sidebar to its icons')}
        title={folded ? t('Unfold the sidebar') : t('Fold the sidebar to its icons')}
        onclick={() => fold(!folded)}
        ><Icon name="fold" size={18} /><span class="label" class:sr-only={folded}>{t('Fold the sidebar')}</span></button
      >
      {#if folded}
        <button type="button" class="item" data-tour="nav.guides" aria-label={t('Guides')} title={t('Guides')} onclick={() => { guidesOpen = true; void fold(false); }}
          ><Icon name="book" size={18} /></button>
      {:else}
        <GuideMenu bind:open={guidesOpen} />
      {/if}
    </div>
  </nav>

  <main class:wide={page === 'layouts' || page === 'rules'} bind:this={mainEl}>
    {#if !trayAvailable}
      <div class="banner" role="status">
        <Chip kind="warn" label={t('No tray icon')} />
        <span>
          {t('This desktop shows no tray icons. On GNOME, install the AppIndicator extension. Until then, run CargoFrame again to open this window.')}
        </span>
      </div>
    {/if}
    <header>
      <h1>{current.title}</h1>
      <p class="quiet">{current.blurb}</p>
      {#if page === 'triggers'}<button class="primary add" data-tour="triggers.add" onclick={() => go('triggers', 'new')}>{t('Add a shortcut')}</button>{/if}
    </header>
    {#if page === 'connections'}
      <Connections />
    {:else if page === 'layouts'}
      <Layouts />
    {:else if page === 'triggers'}
      <Triggers />
    {:else if page === 'rules'}
      <DataFields />
    {:else if page === 'video'}
      <VideoPage />
    {:else if page === 'preferences'}
      <Preferences />
    {:else if page === 'files'}
      <FilesPage />
    {:else if page === 'system'}
      <System />
    {:else}
      <Placeholder title={current.title} />
    {/if}
  </main>
</div>
<Guide />

<style>
  /* the window never scrolls as a whole: the sidebar and the page each scroll on their own */
  .shell { display: grid; grid-template-columns: 224px minmax(0, 1fr); height: 100vh; overflow: hidden; }
  .shell.folded { grid-template-columns: 60px minmax(0, 1fr); }
  /* folded: the icons in the middle, no room kept for a scroll bar, each at the height it has unfolded */
  .folded nav { padding: 16px 8px; }
  .folded .brand { justify-content: center; padding: 4px 0 12px; }
  .folded .item { position: relative; justify-content: center; padding: 8px; }
  .folded .find { margin-bottom: 10px; }
  .folded .count { position: absolute; top: 0; right: -4px; padding: 0 5px; font-size: 10.5px; }
  .folded .group { position: relative; color: transparent; user-select: none; overflow: hidden; white-space: nowrap; margin-left: 6px; margin-right: 6px; }
  /* each group's name, folded: a line that reads on every background, softest to deepest (#185) */
  .folded .group::after { content: ''; position: absolute; left: 4px; right: 4px; top: 50%; border-top: 1px solid color-mix(in srgb, var(--text) 30%, transparent); }
  .foot { margin-top: auto; padding-top: 8px; border-top: 1px solid var(--border); display: flex; flex-direction: column; align-items: stretch; gap: 2px; }
  .foot > :global(.menu) { min-width: 0; }
  /* the arrow points the way the sidebar goes: left to fold it, right to unfold it (#200) */
  .item.fold :global(.icon) { color: var(--accent-text); }
  .folded .fold :global(.icon) { transform: scaleX(-1); }
  .fold .label { color: var(--quiet); }
  nav {
    border-right: 1px solid var(--border);
    background: var(--surface-2);
    padding: 16px 12px;
    display: flex; flex-direction: column; gap: 2px;
    /* no room kept for a scroll bar that is not there (#199): a thin one comes over the edge
       when the window is too short for the sections */
    min-height: 0; overflow-y: auto; scrollbar-width: thin;
  }
  .brand { display: flex; align-items: center; gap: 6px; padding: 4px 4px 12px 10px; min-height: 42px; }
  .search { position: relative; margin: 0 0 10px; }
  .search input { width: 100%; padding: 6px 28px 6px 10px; font-size: 13px; }
  .search .clear {
    position: absolute; right: 4px; top: 50%; transform: translateY(-50%); width: 22px; height: 22px; padding: 0;
    border: 0; border-radius: 999px; background: transparent; color: var(--quiet); font-size: 16px; line-height: 1; cursor: pointer;
  }
  .search .clear:hover { background: color-mix(in srgb, var(--text) 10%, transparent); color: var(--text); }
  .results { display: flex; flex-direction: column; gap: 2px; }
  .found {
    text-align: left; border: 0; background: transparent; padding: 5px 10px 5px 22px; border-radius: var(--radius-sm);
    font-size: 13px; color: var(--quiet);
  }
  .found:hover { background: color-mix(in srgb, var(--text) 7%, transparent); color: var(--text); }
  .none { margin: 6px 10px; font-size: 13px; }
  /* the parts of the page shown without the words looked for */
  main :global(section.search-dim) { opacity: 0.35; filter: grayscale(1); transition: opacity 120ms; }
  main :global(.search-found) { animation: found 1.8s ease-out; }
  @keyframes found {
    0%, 30% { box-shadow: 0 0 0 3px var(--accent); }
    100% { box-shadow: 0 0 0 3px transparent; }
  }
  .group {
    margin: 14px 10px 4px; font-size: 11.5px; font-weight: 600; letter-spacing: 0.04em;
    text-transform: uppercase; color: var(--quiet);
  }
  .group:first-of-type { margin-top: 0; }
  .pages { display: flex; flex-direction: column; gap: 2px; }
  /* a page: its icon, then its name (alone, the icon is enough: the name is its tooltip) */
  .item {
    display: flex; align-items: center; gap: 10px;
    text-align: left; border: 0; background: transparent;
    padding: 8px 10px; border-radius: var(--radius-sm);
  }
  .item :global(.icon) { color: var(--quiet); }
  .item.on :global(.icon) { color: var(--accent-text); }
  .label { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .count {
    margin-left: auto; padding: 0 7px; border-radius: 999px; font-size: 12px; font-weight: 600;
    background: var(--warn); color: var(--on-warn, #1b1b1b);
  }
  .item:hover { background: color-mix(in srgb, var(--text) 7%, transparent); }
  .item.on { background: var(--surface); box-shadow: inset 3px 0 0 var(--accent); font-weight: 600; }
  main { overflow: hidden auto; min-height: 0; min-width: 0; padding: 24px 32px 40px; display: grid; grid-template-columns: minmax(0, 1fr); align-content: start; gap: 20px; }
  header { display: grid; grid-template-columns: minmax(0, 1fr) auto; gap: 4px 16px; }
  header > :not(.add) { grid-column: 1; }
  .add { grid-column: 2; grid-row: 1 / span 2; align-self: center; }
  main > :global(*) { max-width: 720px; }
  main.wide > :global(*) { max-width: none; }
  .banner {
    display: flex; gap: 10px; align-items: center; flex-wrap: wrap;
    padding: 10px 12px; border: 1px solid var(--warn); border-radius: var(--radius);
    background: color-mix(in srgb, var(--warn) 12%, transparent);
  }
</style>

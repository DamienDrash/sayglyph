<script lang="ts">
  // Sidebar, "Tropfen & Raster": a quiet panel with line icons at rest. The
  // selection is one liquid shape that flows to the new item – the leading
  // edge first, then a neck, then a snap – and the selected item's icon
  // re-forms from dots. Frame values go straight to the SVG through the shared
  // scheduler (lib/anim.ts); under reduced motion the selection jumps and
  // fades in CSS, with no frame job.
  import { onMount, tick, untrack } from "svelte";
  import { ChevronLeft, Search } from "../lib/icons";
  import { api } from "../lib/api";
  import { app, attempt, type Screen } from "../lib/app.svelte";
  import { t } from "../lib/i18n.svelte";
  import { clamp, reducedMotion, setA, type Run } from "../lib/anim";
  import { Dots, NAV_DOTS } from "../lib/dots";
  import { blobRect, boxOf, cssFade, flow, type Box } from "../lib/liquid";
  import { ARIA_MOD, MOD } from "../lib/platform";
  import ProgressRing from "./ProgressRing.svelte";
  import EnginePill from "./EnginePill.svelte";

  interface NavItem {
    route: Screen;
    key: string;
    /** Line icon at rest: own drawing on an 18×18 grid centred on 0,0. */
    line: string;
  }

  const NAV: NavItem[] = [
    { route: "home", key: "1", line: "M-6.5,-.5L0,-6.5L6.5,-.5M-4.5,-2.3V6.2H4.5V-2.3M-1.6,6.2V2.2H1.6V6.2" },
    { route: "history", key: "2", line: "M0,-6.6A6.6,6.6 0 1 1 0,6.6A6.6,6.6 0 1 1 0,-6.6ZM0,-3.6V0L2.6,2" },
    { route: "dictionary", key: "3", line: "M0,-4.6C-2,-6.3 -5,-6.3 -7,-5.4V5.6C-5,4.7 -2,4.7 0,6.2C2,4.7 5,4.7 7,5.6V-5.4C5,-6.3 2,-6.3 0,-4.6ZM0,-4.6V6" },
    { route: "snippets", key: "4", line: "M-6.2,-5H-5.6M-2.6,-5H6.2M-6.2,0H-5.6M-2.6,0H6.2M-6.2,5H-5.6M-2.6,5H3.6" },
    { route: "styles", key: "5", line: "M0,-7C3,-3.2 5.6,-.6 5.6,2.2A5.6,5.6 0 0 1 -5.6,2.2C-5.6,-.6 -3,-3.2 0,-7Z" },
    {
      route: "models",
      key: "6",
      line: "M-3,-4.6H3A1.6,1.6 0 0 1 4.6,-3V3A1.6,1.6 0 0 1 3,4.6H-3A1.6,1.6 0 0 1 -4.6,3V-3A1.6,1.6 0 0 1 -3,-4.6ZM-2,-7V-4.6M2,-7V-4.6M-2,4.6V7M2,4.6V7M-7,-2H-4.6M-7,2H-4.6M4.6,-2H7M4.6,2H7",
    },
    {
      route: "settings",
      key: "7",
      line: "M-6.5,-4H-3.9M-.3,-4H6.5M-6.5,4H.7M4.3,4H6.5M-2.1,-5.8A1.8,1.8 0 1 1 -2.1,-2.2A1.8,1.8 0 1 1 -2.1,-5.8ZM2.5,2.2A1.8,1.8 0 1 1 2.5,5.8A1.8,1.8 0 1 1 2.5,2.2Z",
    },
    { route: "help", key: "8", line: "M0,-6.6A6.6,6.6 0 1 1 0,6.6A6.6,6.6 0 1 1 0,-6.6ZM-2.1,-1.9A2.2,2.2 0 1 1 1,0C.2,.5 0,1 0,1.9M0,4.3V4.35" },
  ];

  const STORE = "sayglyph.sidebarCollapsed";
  let stored = $state(localStorage.getItem(STORE) === "1");
  $effect(() => localStorage.setItem(STORE, stored ? "1" : "0"));
  // A narrow window (also the default window at 200 % zoom) shows the
  // collapsed sidebar, so the content keeps its width; expanding it there
  // lasts until the window is wide again. The stored choice is kept.
  const narrowQuery = matchMedia("(max-width: 720px)");
  let narrow = $state(narrowQuery.matches);
  let narrowOpen = $state(false);
  $effect(() => {
    const on = () => {
      narrow = narrowQuery.matches;
      narrowOpen = false;
    };
    narrowQuery.addEventListener("change", on);
    return () => narrowQuery.removeEventListener("change", on);
  });
  const collapsed = $derived(narrow ? !narrowOpen : stored);
  function setCollapsed(v: boolean) {
    if (narrow) narrowOpen = !v;
    else stored = v;
  }

  const active = $derived(app.route);

  let searchInput: HTMLInputElement | undefined = $state();
  let search = $state("");

  // ------------------------------------------------------------ liquid selection
  // Plain variables: nothing here is reactive state.
  let nav: HTMLElement;
  let hl: SVGSVGElement;
  let hlPath: SVGPathElement;
  const dots: Dots[] = [];
  /** The item buttons, in NAV order (read from the DOM, not bound). */
  const items = () => [...nav.querySelectorAll<HTMLButtonElement>("button.item[data-route]")];
  let cur: Box | null = null;
  let shown: Screen | null = null;
  let job: Run | null = null;

  const RADIUS = 8;
  const drawSel = (b: Box, pinch = 0) => setA(hlPath, "d", blobRect(b.x0, b.y0, b.x1, b.y1, RADIUS, pinch, 0));

  function snap() {
    job?.stop();
    job = null;
    setA(hl, "width", nav.clientWidth);
    setA(hl, "height", nav.clientHeight);
    const i = NAV.findIndex((n) => n.route === app.route);
    if (i < 0) return;
    cur = boxOf(items()[i]);
    drawSel(cur);
    dots[i].snap(NAV_DOTS[NAV[i].route], 0, 0);
    shown = NAV[i].route;
  }

  function pick(route: Screen) {
    if (!dots.length || route === shown) return;
    const j = NAV.findIndex((n) => n.route === route);
    if (j < 0) return;
    shown = route;
    const to = boxOf(items()[j]);
    job?.stop();
    if (!cur || reducedMotion()) {
      // Reduced motion: the selection jumps and fades in; icons cross-fade in CSS.
      cur = to;
      drawSel(to);
      dots[j].snap(NAV_DOTS[route], 0, 0);
      cssFade(hlPath);
      return;
    }
    const from = cur;
    cur = to;
    const d = dots[j];
    d.reset();
    d.begin(NAV_DOTS[route]);
    // The dots of the new icon swarm out of its centre once the liquid has arrived.
    job = flow(from, to, "y", 700, (b, p) => drawSel(b, p), (t) => d.frame(clamp((t - 90) / 560), 0, 0, 6, 5));
  }

  $effect(() => {
    const r = active;
    untrack(() => pick(r));
  });

  onMount(() => {
    const icons = [...nav.querySelectorAll<SVGGElement>("g.dt")];
    NAV.forEach((n, i) => dots.push(new Dots(icons[i], NAV_DOTS[n.route].length, 0.95, 31 + i, "nd")));
    snap();
    const ro = new ResizeObserver(() => snap());
    ro.observe(nav);
    return () => {
      ro.disconnect();
      job?.stop();
    };
  });

  // ------------------------------------------------------------ keyboard
  function onKey(e: KeyboardEvent) {
    if (!(e.metaKey || e.ctrlKey) || e.altKey || e.shiftKey) return;
    const k = e.key.toLowerCase();
    if (k === "b") {
      e.preventDefault();
      setCollapsed(!collapsed);
    } else if (k === "k") {
      e.preventDefault();
      // A screen's own search wins (history); otherwise the sidebar search.
      const own = document.querySelector<HTMLInputElement>("main [data-search]");
      if (own) {
        own.focus();
        own.select();
        return;
      }
      setCollapsed(false);
      tick().then(() => searchInput?.focus());
    } else {
      const item = NAV.find((n) => n.key === e.key);
      if (item) {
        e.preventDefault();
        app.go(item.route);
      }
    }
  }

  /**
   * Up and down arrows move between the items, like a macOS source list;
   * Home and End go to the first and the last. Enter or Space opens the item.
   */
  function onNavKey(e: KeyboardEvent) {
    if (e.altKey || e.ctrlKey || e.metaKey) return;
    const btns = items();
    const i = btns.indexOf(document.activeElement as HTMLButtonElement);
    if (i < 0) return;
    const n = btns.length;
    const to = e.key === "ArrowDown" ? (i + 1) % n : e.key === "ArrowUp" ? (i - 1 + n) % n : e.key === "Home" ? 0 : e.key === "End" ? n - 1 : -1;
    if (to < 0) return;
    e.preventDefault();
    btns[to].focus();
  }

  function submitSearch(e: SubmitEvent) {
    e.preventDefault();
    app.historyQuery = search.trim();
    search = "";
    app.go("history");
  }

  const today = $derived(app.stats?.words_today ?? 0);
  const avg = $derived(app.dailyAverage);
  const need = $derived(app.needs[0] ?? null);
</script>

<svelte:window onkeydown={onKey} />

<aside class="side" class:collapsed>
  <header class="head">
    <button class="brand" type="button" aria-label="Sayglyph – {t('nav.home')}" onclick={() => app.go("home")}>
      <img src="/logo.svg" alt="" width="22" height="22" />
      {#if !collapsed}<span class="name">Sayglyph</span>{/if}
    </button>
    <button
      class="collapse"
      type="button"
      aria-label={collapsed ? t("nav.expand") : t("nav.collapse")}
      aria-expanded={!collapsed}
      aria-keyshortcuts="{ARIA_MOD}+B"
      onclick={() => setCollapsed(!collapsed)}
    >
      <ChevronLeft size={15} aria-hidden="true" />
      <span class="tip" aria-hidden="true">{collapsed ? t("nav.expand") : t("nav.collapse")} <kbd dir="ltr">{MOD}B</kbd></span>
    </button>
  </header>

  {#if collapsed}
    <button class="item search-btn" type="button" aria-label={t("nav.search")} onclick={() => { setCollapsed(false); tick().then(() => searchInput?.focus()); }}>
      <Search size={16} aria-hidden="true" />
      <span class="tip" aria-hidden="true">{t("nav.search")} <kbd dir="ltr">{MOD}K</kbd></span>
    </button>
  {:else}
    <form class="search" role="search" aria-label={t("nav.search")} onsubmit={submitSearch}>
      <Search size={14} aria-hidden="true" />
      <label class="sr-only" for="nav-search">{t("nav.search")}</label>
      <input id="nav-search" bind:this={searchInput} bind:value={search} type="text" placeholder={t("nav.searchPlaceholder")} autocomplete="off" />
      <kbd dir="ltr" aria-hidden="true">{MOD}K</kbd>
    </form>
  {/if}

  <nav class="nav" aria-label={t("nav.label")} bind:this={nav}>
    <svg class="hl" bind:this={hl} aria-hidden="true"><path class="hlp" bind:this={hlPath} /></svg>
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
    <ul onkeydown={onNavKey}>
      {#each NAV as item (item.route)}
        <li>
          <button
            class="item"
            data-route={item.route}
            aria-current={active === item.route ? "page" : undefined}
            aria-label={collapsed ? t(`nav.${item.route}`) : undefined}
            aria-keyshortcuts={`${ARIA_MOD}+${item.key}`}
            type="button"
            onclick={() => app.go(item.route)}
          >
            <svg class="ico" viewBox="-9 -9 18 18" aria-hidden="true">
              <path class="ln" d={item.line} />
              <g class="dt"></g>
            </svg>
            {#if !collapsed}<span class="text">{t(`nav.${item.route}`)}</span>{/if}
            {#if item.route === need?.screen && active !== item.route}
              <span class="need" role="img" aria-label={t("nav.needsYou")}></span>
            {/if}
            {#if collapsed}<span class="tip" aria-hidden="true">{t(`nav.${item.route}`)} <kbd dir="ltr">{MOD}{item.key}</kbd></span>{/if}
          </button>
        </li>
      {/each}
    </ul>
  </nav>

  <footer class="foot">
    {#if collapsed}
      <div class="ring-only" role="img" aria-label={t("nav.todayAria", { count: today })}>
        <ProgressRing value={avg ? today / avg : 0} size={22} stroke={2.5} />
      </div>
    {:else}
      <div class="today">
        <ProgressRing value={avg ? today / avg : 0} size={18} stroke={2.5} />
        <span class="ttext"
          ><span class="tt">{t("nav.today")} · {t("nav.todayWords", { count: today })}</span>{#if avg}<span class="ta">{Math.round((today / avg) * 100)} % {t("nav.ofAverage")}</span>{/if}</span
        >
      </div>
      <div class="status"><EnginePill compact /></div>
      {#if need}
        <button class="needbtn" type="button" onclick={() => app.go(need.screen, need.anchor ?? null)}>{t(`needs.${need.id}.action`)}</button>
      {:else}
        <button class="paste" type="button" onclick={() => attempt(() => api.pasteLast())} disabled={!app.lastDone && !app.stats?.total_dictations}>
          {t("nav.pasteLast")}
        </button>
      {/if}
      <p class="local">{t("nav.localOnly")}</p>
      <p class="ver">v{app.info?.version ?? "–"}{app.view?.organization ? ` · ${app.view.organization}` : ""}</p>
    {/if}
  </footer>
</aside>

<style>
  .side {
    width: 228px;
    height: calc(100vh - 16px);
    margin: 8px;
    margin-inline-end: 0;
    border-radius: var(--r-l);
    background: var(--panel);
    display: flex;
    flex-direction: column;
    padding: 12px 10px 14px;
    overflow-y: auto;
    overflow-x: hidden;
    scrollbar-width: none;
    transition: width var(--t-slow) var(--ease-out);
  }
  .side.collapsed {
    width: 60px;
    padding-inline: 8px;
  }

  /* ---------------------------------------------------------- head */
  .head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
    margin-bottom: 14px;
    min-height: 30px;
    /* Never squeezed in a low window (200 % zoom): the collapse button stays whole. */
    flex: none;
  }
  .collapsed .head {
    flex-direction: column;
  }
  .brand {
    box-shadow: none;
    padding: 0 6px;
    gap: 8px;
    min-height: 30px;
    border-radius: 8px;
    font-weight: 600;
    min-width: 0;
  }
  .brand img {
    display: block;
    border-radius: 6px;
  }
  .name {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .collapse {
    position: relative;
    width: 26px;
    min-height: 26px;
    padding: 0;
    box-shadow: none;
    color: var(--text-3);
    flex: none;
  }
  .collapse :global(svg) {
    transition: transform var(--t-slow) var(--ease-out);
  }
  .collapsed .collapse :global(svg) {
    transform: scaleX(-1);
  }
  :global([dir="rtl"]) .collapse :global(svg) {
    transform: scaleX(-1);
  }
  :global([dir="rtl"]) .collapsed .collapse :global(svg) {
    transform: none;
  }

  /* ---------------------------------------------------------- search */
  .search {
    display: flex;
    align-items: center;
    gap: 7px;
    height: 28px;
    padding-inline: 10px 6px;
    margin-bottom: 14px;
    border-radius: 7px;
    background: var(--seg-bg);
    color: var(--text-3);
  }
  .search input {
    background: transparent;
    box-shadow: none;
    padding: 0;
    min-height: 0;
    font-size: 12.5px;
  }
  .search input:focus-visible {
    outline: none;
  }
  .search:focus-within {
    outline: 2px solid var(--focus);
    outline-offset: 1px;
  }
  /* --text-2: --text-3 falls below 4.5:1 on the field and the cap's tint. */
  .search kbd {
    color: var(--text-2);
    flex: none;
  }

  /* ---------------------------------------------------------- items */
  .nav {
    position: relative;
  }
  .hl {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    overflow: visible;
    pointer-events: none;
  }
  .hlp {
    fill: var(--sel);
  }
  ul {
    position: relative;
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .item {
    position: relative;
    width: 100%;
    height: 32px;
    min-height: 32px;
    justify-content: flex-start;
    gap: 10px;
    padding-inline: 10px;
    border-radius: 8px;
    box-shadow: none;
    background: transparent;
    color: var(--text-2);
    font-weight: 400;
  }
  .item:hover:not(:disabled) {
    background: transparent;
    color: var(--text);
  }
  .item[aria-current="page"] {
    color: var(--text);
    font-weight: 500;
  }
  .item:focus-visible {
    outline-offset: -2px;
  }
  .collapsed .item {
    width: 44px;
    justify-content: center;
    padding: 0;
  }
  .search-btn {
    margin: 0 auto 14px;
  }
  .ico {
    width: 18px;
    height: 18px;
    flex: none;
    overflow: visible;
  }
  .ln {
    fill: none;
    stroke: var(--text-2);
    stroke-width: 1.35;
    stroke-linecap: round;
    stroke-linejoin: round;
    transition: opacity 0.2s ease;
  }
  .dt {
    fill: var(--accent);
    opacity: 0;
    transition: opacity 0.2s ease;
  }
  [aria-current="page"] .ln {
    opacity: 0;
  }
  [aria-current="page"] .dt {
    opacity: 1;
  }
  .text {
    flex: 1;
    min-width: 0;
    text-align: start;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .need {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--accent);
    flex: none;
  }
  .collapsed .need {
    position: absolute;
    top: 6px;
    inset-inline-end: 8px;
  }

  /* ---------------------------------------------------------- tooltips */
  .tip {
    position: absolute;
    inset-inline-start: calc(100% + 12px);
    top: 50%;
    transform: translateY(-50%);
    display: inline-flex;
    align-items: center;
    gap: 8px;
    padding: 5px 7px 5px 10px;
    border-radius: var(--r-s);
    background: var(--pop);
    box-shadow: var(--pop-shadow);
    color: var(--text);
    font-size: 12px;
    font-weight: 500;
    white-space: nowrap;
    opacity: 0;
    pointer-events: none;
    transition: opacity var(--t-fast) ease;
    z-index: 20;
  }
  :is(.item, .collapse):is(:hover, :focus-visible) > .tip {
    opacity: 1;
  }
  .side:not(.collapsed) .collapse > .tip {
    inset-inline-start: auto;
    inset-inline-end: 0;
    top: calc(100% + 6px);
    transform: none;
  }

  /* ---------------------------------------------------------- footer */
  .foot {
    margin-top: auto;
    padding: 18px 10px 0;
    display: grid;
    gap: 8px;
    font-size: 12px;
    color: var(--text-3);
  }
  .collapsed .foot {
    padding-inline: 0;
  }
  .today {
    display: flex;
    align-items: flex-start;
    gap: 8px;
    color: var(--text-2);
  }
  .ttext {
    display: grid;
    min-width: 0;
  }
  .tt {
    color: var(--text);
  }
  .ta {
    color: var(--text-3);
  }
  .paste,
  .needbtn {
    justify-self: start;
    min-height: 26px;
    padding: 0 10px;
    margin-inline-start: -10px;
    font-size: 12px;
    box-shadow: none;
    color: var(--text-2);
  }
  .needbtn {
    color: var(--accent-ink);
    margin-inline-start: 0;
    box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--accent) 60%, transparent);
  }
  .local,
  .ver {
    margin: 0;
    line-height: 1.4;
  }
  .ver {
    font-variant-numeric: tabular-nums;
  }
  .ring-only {
    display: flex;
    justify-content: center;
  }

  @media (forced-colors: active) {
    .hlp {
      fill: Highlight;
    }
    .item[aria-current="page"] {
      color: HighlightText;
      forced-color-adjust: none;
    }
    .side {
      border: 1px solid CanvasText;
    }
  }
</style>

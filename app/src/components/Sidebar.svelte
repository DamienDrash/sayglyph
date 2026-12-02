<script lang="ts">
  // Glass sidebar with liquid active tab and white context rail
  // (DESIGN-LANGUAGE §6.1, ported from 404ME). The liquid tab is one absolutely
  // positioned shape whose top and bottom edges move at different speeds, so
  // it stretches towards the new item and settles – it never fades.
  import { onMount, tick } from "svelte";
  import type { Component } from "svelte";
  import { BookA, ChevronLeft, ChevronRight, Cpu, History, House, LifeBuoy, Palette, Search, Settings, TextQuote } from "../lib/icons";
  import { api } from "../lib/api";
  import { app, attempt, type Screen } from "../lib/app.svelte";
  import { t } from "../lib/i18n.svelte";
  import ProgressRing from "./ProgressRing.svelte";
  import EnginePill from "./EnginePill.svelte";

  interface NavItem {
    route: Screen;
    key: string;
    icon: Component;
  }

  const NAV: NavItem[] = [
    { route: "home", key: "1", icon: House },
    { route: "history", key: "2", icon: History },
    { route: "dictionary", key: "3", icon: BookA },
    { route: "snippets", key: "4", icon: TextQuote },
    { route: "styles", key: "5", icon: Palette },
    { route: "models", key: "6", icon: Cpu },
    { route: "settings", key: "7", icon: Settings },
    { route: "help", key: "8", icon: LifeBuoy },
  ];

  const STORE = "sayglyph.sidebarCollapsed";
  let collapsed = $state(localStorage.getItem(STORE) === "1");
  $effect(() => localStorage.setItem(STORE, collapsed ? "1" : "0"));

  const active = $derived(app.route);
  const activeItem = $derived(NAV.find((n) => n.route === active));

  let root: HTMLDivElement | undefined = $state();
  let searchInput: HTMLInputElement | undefined = $state();
  let search = $state("");

  const reduced = typeof matchMedia === "function" && matchMedia("(prefers-reduced-motion: reduce)").matches;

  // ------------------------------------------------------------ liquid tab
  let tabTop = $state(0);
  let tabBottom = $state(0);
  let tabLeft = $state(0);
  let tabReady = $state(false);
  let leadTop = $state(true);

  async function measure() {
    await tick();
    if (!root) return;
    const btn = root.querySelector<HTMLElement>(`[data-route="${active}"]`);
    if (!btn) return;
    const r = root.getBoundingClientRect();
    const b = btn.getBoundingClientRect();
    const top = b.top - r.top;
    leadTop = top < tabTop;
    tabTop = top;
    tabBottom = r.bottom - b.bottom;
    // Distance from the start edge: left, or right in right-to-left languages.
    tabLeft = getComputedStyle(root).direction === "rtl" ? r.right - b.right : b.left - r.left;
    if (!tabReady) requestAnimationFrame(() => (tabReady = true));
  }

  $effect(() => {
    void active;
    void collapsed;
    measure();
  });

  onMount(() => {
    const ro = new ResizeObserver(() => measure());
    if (root) ro.observe(root);
    return () => ro.disconnect();
  });

  // ------------------------------------------------------------ hover light + dock
  let pointerY = $state<number | null>(null);
  function onItemsMove(e: PointerEvent) {
    const item = (e.target as HTMLElement).closest<HTMLElement>(".item");
    if (item) {
      const b = item.getBoundingClientRect();
      item.style.setProperty("--mx", `${e.clientX - b.left}px`);
      item.style.setProperty("--my", `${e.clientY - b.top}px`);
    }
    pointerY = e.clientY;
  }
  function magnify(el: HTMLElement | undefined, y: number | null): number {
    if (!collapsed || reduced || y === null || !el) return 1;
    const b = el.getBoundingClientRect();
    const d = Math.abs(y - (b.top + b.height / 2));
    return 1 + 0.25 * Math.max(0, 1 - d / 96);
  }
  let itemEls: HTMLElement[] = $state([]);

  // ------------------------------------------------------------ keyboard
  function onKey(e: KeyboardEvent) {
    if (!(e.metaKey || e.ctrlKey) || e.altKey || e.shiftKey) return;
    const k = e.key.toLowerCase();
    if (k === "b") {
      e.preventDefault();
      collapsed = !collapsed;
    } else if (k === "k") {
      e.preventDefault();
      // A screen's own search wins (history); otherwise the sidebar search.
      const own = document.querySelector<HTMLInputElement>("main [data-search]");
      if (own) {
        own.focus();
        own.select();
        return;
      }
      collapsed = false;
      tick().then(() => searchInput?.focus());
    } else {
      const item = NAV.find((n) => n.key === e.key);
      if (item) {
        e.preventDefault();
        app.go(item.route);
      }
    }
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

<div class="sidebar glass" class:collapsed bind:this={root}>
  <!-- Liquid active tab: one shape that flows into the rail. -->
  {#if activeItem}
    <div
      class="liquid"
      class:ready={tabReady}
      class:lead-top={leadTop}
      aria-hidden="true"
      style:top={`${tabTop}px`}
      style:bottom={`${tabBottom}px`}
      style:inset-inline-start={`${tabLeft}px`}
    ></div>
  {/if}

  <div class="col">
    <header class="head">
      <button class="logo" type="button" aria-label="Sayglyph – {t('nav.home')}" onclick={() => app.go("home")}>
        <img src="/logo.svg" alt="" width="40" height="40" />
      </button>
      {#if !collapsed}
        <div class="name">
          <strong>Sayglyph</strong>
          <span class="tagline">{t("brand.tagline")}<span class="cursor"></span></span>
        </div>
      {/if}
      <button
        class="collapse"
        type="button"
        aria-label={collapsed ? t("nav.expand") : t("nav.collapse")}
        aria-expanded={!collapsed}
        onclick={() => (collapsed = !collapsed)}
      >
        {#if collapsed}<ChevronRight size={16} />{:else}<ChevronLeft size={16} />{/if}
        <span class="tip" aria-hidden="true">{collapsed ? t("nav.expand") : t("nav.collapse")} <kbd>⌘B</kbd></span>
      </button>
    </header>

    {#if collapsed}
      <button class="item round search-btn" type="button" aria-label={t("nav.search")} onclick={() => { collapsed = false; tick().then(() => searchInput?.focus()); }}>
        <Search size={18} />
        <span class="tip" aria-hidden="true">{t("nav.search")} <kbd>⌘K</kbd></span>
      </button>
    {:else}
      <form class="search" role="search" aria-label={t("nav.search")} onsubmit={submitSearch}>
        <Search size={16} aria-hidden="true" />
        <label class="sr-only" for="nav-search">{t("nav.search")}</label>
        <input id="nav-search" bind:this={searchInput} bind:value={search} type="text" placeholder={t("nav.searchPlaceholder")} autocomplete="off" />
        <kbd aria-hidden="true">⌘K</kbd>
      </form>
    {/if}

    <nav aria-label={t("nav.label")}>
      <ul class="items" onpointermove={onItemsMove} onpointerleave={() => (pointerY = null)}>
        {#each NAV as item, i (item.route)}
          {@const Icon = item.icon}
          <li>
            <button
              bind:this={itemEls[i]}
              class="item"
              class:round={collapsed}
              class:active={active === item.route}
              data-route={item.route}
              aria-current={active === item.route ? "page" : undefined}
              aria-label={collapsed ? t(`nav.${item.route}`) : undefined}
              aria-keyshortcuts={`Meta+${item.key}`}
              onclick={() => app.go(item.route)}
              style:transform={collapsed ? `scale(${magnify(itemEls[i], pointerY)})` : undefined}
            >
              <span class="ico"><Icon size={collapsed ? 20 : 18} aria-hidden="true" /></span>
              {#if !collapsed}<span class="text">{t(`nav.${item.route}`)}</span>{/if}
              {#if item.route === need?.screen && active !== item.route}
                <span class="count" class:dotonly={collapsed} aria-label={t("nav.needsYou")}>{collapsed ? "" : "!"}</span>
              {/if}
              {#if collapsed}<span class="tip" aria-hidden="true">{t(`nav.${item.route}`)} <kbd>⌘{item.key}</kbd></span>{/if}
            </button>
          </li>
        {/each}
      </ul>
    </nav>

    <footer class="foot">
      {#if collapsed}
        <div class="ring-only" role="img" aria-label={t("nav.todayAria", { count: today })}>
          <ProgressRing value={avg ? today / avg : 0} size={40} />
        </div>
      {:else}
        <div class="progress-card">
          <div class="pc-top">
            <ProgressRing value={avg ? today / avg : 0} size={40} />
            <div class="pc-text">
              <div class="pc-title">{t("nav.today")}</div>
              <div class="pc-sub mono">{t("nav.todayWords", { count: today })}{avg ? ` · ${Math.round((today / avg) * 100)} % ${t("nav.ofAverage")}` : ""}</div>
            </div>
          </div>
          <div class="pc-status"><EnginePill compact /></div>
          {#if need}
            <button class="lime" type="button" onclick={() => app.go(need.screen, need.anchor ?? null)}>{t(`needs.${need.id}.action`)}</button>
          {:else}
            <button class="glassbtn" type="button" onclick={() => attempt(() => api.pasteLast())} disabled={!app.lastDone && !app.stats?.total_dictations}>
              {t("nav.pasteLast")}
            </button>
          {/if}
        </div>
        <p class="local">{t("nav.localOnly")}</p>
        <p class="ver mono">v{app.info?.version ?? "–"}{app.view?.organization ? ` · ${app.view.organization}` : ""}</p>
      {/if}
    </footer>
  </div>

  {#if !collapsed}
    <aside class="rail" aria-label={t("nav.railLabel")}>
      <div class="rail-actions">
        {#each app.rail as a, i (a.id)}
          {@const Icon = a.icon}
          <button
            class="rbtn"
            class:primary={a.primary}
            type="button"
            aria-label={a.label}
            disabled={a.disabled}
            onclick={a.run}
            style:animation-delay={`${i * 40}ms`}
          >
            <Icon size={18} aria-hidden="true" />
            <span class="tip" aria-hidden="true">{a.label}</span>
          </button>
        {/each}
      </div>
      {#if activeItem}
        {#key active}
          <span class="vlabel" aria-hidden="true">{t(`nav.${activeItem.route}`)}</span>
        {/key}
      {/if}
    </aside>
  {/if}
</div>

<style>
  .sidebar {
    position: relative;
    display: flex;
    height: calc(100vh - 24px);
    margin: 12px 0 12px 12px;
    width: 300px;
    padding: 6px;
    transition: width var(--t-slow) var(--ease-out);
    isolation: isolate;
  }
  .sidebar.collapsed {
    width: 76px;
  }

  /* ---------------------------------------------------------- liquid tab */
  .liquid {
    position: absolute;
    inset-inline-end: 6px;
    background: var(--pill);
    border-radius: 999px 0 0 999px;
    z-index: 0;
    pointer-events: none;
  }
  .liquid.ready {
    /* The leading edge moves faster than the trailing one: a liquid stretch. */
    transition:
      top var(--t-base) var(--ease-out),
      bottom calc(var(--t-base) + 90ms) var(--ease-out),
      inset-inline-start var(--t-slow) var(--ease-out);
  }
  .liquid.ready.lead-top {
    transition:
      top calc(var(--t-base) - 40ms) var(--ease-out),
      bottom calc(var(--t-base) + 90ms) var(--ease-out),
      inset-inline-start var(--t-slow) var(--ease-out);
  }
  .liquid.ready:not(.lead-top) {
    transition:
      top calc(var(--t-base) + 90ms) var(--ease-out),
      bottom calc(var(--t-base) - 40ms) var(--ease-out),
      inset-inline-start var(--t-slow) var(--ease-out);
  }
  /* Concave inverted corners where the pill joins the rail. */
  .liquid::before,
  .liquid::after {
    content: "";
    position: absolute;
    inset-inline-end: 56px;
    width: 20px;
    height: 20px;
  }
  .liquid::before {
    top: -20px;
    background: radial-gradient(circle at 0 0, transparent 19.5px, var(--pill) 20px);
  }
  .liquid::after {
    bottom: -20px;
    background: radial-gradient(circle at 0 100%, transparent 19.5px, var(--pill) 20px);
  }
  /* Right to left: the rail is on the left, so the pill opens the other way. */
  :global([dir="rtl"]) .liquid {
    border-radius: 0 999px 999px 0;
  }
  :global([dir="rtl"]) .liquid::before {
    background: radial-gradient(circle at 100% 0, transparent 19.5px, var(--pill) 20px);
  }
  :global([dir="rtl"]) .liquid::after {
    background: radial-gradient(circle at 100% 100%, transparent 19.5px, var(--pill) 20px);
  }
  .collapsed .liquid {
    inset-inline-end: auto;
    width: 44px;
    border-radius: 50%;
  }
  .collapsed .liquid::after {
    display: none;
  }
  /* Collapsed: white circle with a small dot to its left. */
  .collapsed .liquid::before {
    top: 50%;
    inset-inline-end: auto;
    inset-inline-start: -9px;
    width: 5px;
    height: 5px;
    border-radius: 50%;
    background: var(--pill);
    transform: translateY(-50%);
  }

  /* ---------------------------------------------------------- column */
  .col {
    position: relative;
    z-index: 1;
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    padding: 8px 4px 8px 8px;
    overflow-y: auto;
    overflow-x: hidden;
    scrollbar-width: none;
  }
  .collapsed .col {
    padding: 8px 6px;
    align-items: center;
  }
  .head {
    display: flex;
    align-items: center;
    gap: 10px;
    margin-bottom: 14px;
    position: relative;
  }
  .collapsed .head {
    flex-direction: column;
  }
  .logo {
    width: 44px;
    height: 44px;
    min-height: 44px;
    padding: 0;
    border-radius: 12px;
    background: transparent;
    border: none;
    box-shadow: none;
    flex: none;
  }

  .name {
    display: flex;
    flex-direction: column;
    min-width: 0;
    flex: 1;
    line-height: 1.25;
  }
  .name strong {
    font-size: 15px;
    font-weight: 700;
    letter-spacing: -0.01em;
    color: var(--glass-text);
  }
  .tagline {
    font-family: var(--mono);
    font-size: 11px;
    color: var(--glass-muted);
  }
  .collapse {
    width: 28px;
    height: 28px;
    min-height: 28px;
    padding: 0;
    border-radius: 50%;
    background: var(--glass-item);
    border: 1px solid var(--glass-item-border);
    color: var(--glass-text);
    box-shadow: none;
    flex: none;
    position: relative;
  }

  /* ---------------------------------------------------------- search */
  .search {
    display: flex;
    align-items: center;
    gap: 8px;
    height: 40px;
    padding: 0 8px 0 14px;
    margin: 0 6px 14px 0;
    border-radius: 999px;
    background: var(--glass-item);
    border: 1px solid var(--glass-item-border);
    color: var(--glass-muted);
  }
  .search input {
    background: transparent;
    border: none;
    padding: 0;
    min-height: 0;
    color: var(--glass-text);
    font-size: 13px;
  }
  .search input::placeholder {
    color: var(--glass-muted);
  }
  .search input:focus-visible {
    outline: none;
  }
  .search:focus-within {
    outline: 2px solid #fff;
    outline-offset: 2px;
    box-shadow: 0 0 0 4px rgba(16, 20, 20, 0.6);
  }
  .search kbd {
    color: var(--glass-muted);
  }

  /* ---------------------------------------------------------- items */
  nav {
    width: 100%;
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .collapsed ul {
    align-items: center;
  }
  .item {
    position: relative;
    width: calc(100% - 6px);
    min-height: 40px;
    justify-content: flex-start;
    gap: 12px;
    padding: 0 14px;
    border-radius: 999px;
    background: var(--glass-item);
    border: 1px solid var(--glass-item-border);
    box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.06);
    color: var(--glass-text);
    font-size: 14px;
    font-weight: 500;
    transition:
      color var(--t-base) var(--ease-out),
      background var(--t-base) var(--ease-out),
      transform var(--t-fast) var(--ease-out);
    transform-origin: center;
  }
  /* Hover: a soft radial light follows the pointer. */
  .item::before {
    content: "";
    position: absolute;
    inset: 0;
    border-radius: inherit;
    background: radial-gradient(64px circle at var(--mx, 50%) var(--my, 50%), rgba(255, 255, 255, 0.12), transparent 70%);
    opacity: 0;
    transition: opacity var(--t-fast) var(--ease-out);
    pointer-events: none;
  }
  .item:hover::before {
    opacity: 1;
  }
  .item:hover:not(:disabled) {
    border-color: rgba(255, 255, 255, 0.16);
  }
  .item.active {
    background: transparent;
    border-color: transparent;
    box-shadow: none;
    color: var(--pill-ink);
    font-weight: 600;
  }
  .item.active::before {
    display: none;
  }
  .item.round {
    width: 44px;
    height: 44px;
    min-height: 44px;
    padding: 0;
    justify-content: center;
    border-radius: 50%;
  }
  .search-btn {
    margin-bottom: 14px;
  }
  .ico {
    display: inline-flex;
    flex: none;
  }
  .text {
    flex: 1;
    min-width: 0;
    text-align: start;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .count {
    font-family: var(--mono);
    font-size: 11px;
    font-weight: 600;
    min-width: 22px;
    height: 20px;
    padding: 0 6px;
    border-radius: 999px;
    background: var(--badge);
    color: var(--pill-ink);
    display: inline-flex;
    align-items: center;
    justify-content: center;
  }
  .count.dotonly {
    position: absolute;
    top: 8px;
    inset-inline-end: 8px;
    min-width: 8px;
    width: 8px;
    height: 8px;
    padding: 0;
  }

  /* ---------------------------------------------------------- tooltips */
  .tip {
    position: absolute;
    inset-inline-start: calc(100% + 14px);
    top: 50%;
    transform: translate(-4px, -50%);
    display: inline-flex;
    align-items: center;
    gap: 8px;
    padding: 6px 8px 6px 12px;
    border-radius: 999px;
    background: rgba(21, 30, 45, 0.94);
    border: 1px solid var(--glass-rim);
    color: var(--glass-text);
    font-size: 12px;
    font-weight: 500;
    white-space: nowrap;
    opacity: 0;
    pointer-events: none;
    transition:
      opacity var(--t-fast) var(--ease-out),
      transform var(--t-fast) var(--ease-out);
    z-index: 20;
  }
  .tip kbd {
    color: var(--glass-muted);
  }
  :is(.item, .collapse, .rbtn):is(:hover, :focus-visible) > .tip {
    opacity: 1;
    transform: translate(0, -50%);
  }
  .sidebar:not(.collapsed) .collapse > .tip {
    inset-inline-start: auto;
    inset-inline-end: 0;
    top: calc(100% + 8px);
    transform: translateY(-4px);
  }
  .sidebar:not(.collapsed) .collapse:is(:hover, :focus-visible) > .tip {
    transform: translateY(0);
  }

  /* ---------------------------------------------------------- profiles */

  /* ---------------------------------------------------------- footer */
  .foot {
    margin-top: auto;
    padding-top: 18px;
    width: 100%;
  }
  .progress-card {
    padding: 14px;
    margin-inline-end: 6px;
    border-radius: 20px;
    background: var(--glass-item);
    border: 1px solid var(--glass-item-border);
    box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.06);
  }
  .pc-top {
    display: flex;
    gap: 12px;
    align-items: center;
    margin-bottom: 12px;
  }
  .pc-title {
    font-weight: 600;
    font-size: 14px;
  }
  .pc-sub {
    font-size: 11px;
    color: var(--glass-text);
  }
  .lime {
    width: 100%;
    min-height: 34px;
    background: var(--lime);
    border-color: var(--lime);
    color: var(--lime-ink);
    font-weight: 600;
  }
  .local,
  .ver {
    font-size: 11px;
    color: var(--glass-text);
    margin: 10px 6px 0;
    line-height: 1.4;
  }
  .ver {
    margin-top: 4px;
    color: var(--glass-muted);
  }
  .ring-only {
    display: flex;
    justify-content: center;
  }

  /* ---------------------------------------------------------- context rail */
  .rail {
    position: relative;
    z-index: 1;
    width: 56px;
    flex: none;
    background: var(--pill);
    border-radius: 22px;
    display: flex;
    flex-direction: column;
    align-items: center;
    padding: 10px 0 16px;
  }
  .rail-actions {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .rbtn {
    position: relative;
    width: 40px;
    height: 40px;
    min-height: 40px;
    padding: 0;
    border-radius: 12px;
    background: var(--rail-btn);
    border: none;
    box-shadow: none;
    color: var(--pill-ink);
    animation: rail-in 180ms var(--ease-out) both;
  }
  .rbtn.primary {
    background: var(--action-blue);
    color: #fff;
  }
  .rbtn:focus-visible {
    outline: 2px solid var(--pill-ink);
    outline-offset: 2px;
  }
  @keyframes rail-in {
  from {
      opacity: 0;
      filter: blur(4px);
      transform: translateY(4px);
    }
  }
  .vlabel {
    margin-top: auto;
    writing-mode: vertical-rl;
    transform: rotate(180deg);
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.3em;
    text-transform: uppercase;
    color: var(--rail-label);
    white-space: nowrap;
    animation: rail-in 220ms var(--ease-out) both;
  }

  /* Focus on glass: white ring with an ink halo. */
  .sidebar :focus-visible {
    outline: 2px solid #fff;
    outline-offset: 2px;
    box-shadow: 0 0 0 5px rgba(16, 20, 20, 0.7);
  }
  .sidebar .item.active:focus-visible {
    outline-color: var(--pill-ink);
    box-shadow: 0 0 0 5px rgba(255, 255, 255, 0.8);
  }

  @media (prefers-reduced-motion: reduce) {
  .liquid.ready,
  .liquid.ready.lead-top,
  .liquid.ready:not(.lead-top) {
      transition: none;
    }
  }
  @media (forced-colors: active) {
  .liquid {
      background: Highlight;
      forced-color-adjust: none;
    }
  .item.active {
      color: HighlightText;
      forced-color-adjust: none;
    }
  .rail {
      border: 1px solid CanvasText;
    }
  }

  .logo img {
    width: 40px;
    height: 40px;
  }
  .pc-text {
    min-width: 0;
  }
  .pc-status {
    margin-bottom: 10px;
  }
  .pc-status :global(.badge) {
    color: var(--glass-text);
    border-color: var(--glass-rim);
  }
  .pc-status :global(.badge.attention) {
    color: var(--lime-ink);
    border-color: var(--lime);
  }
  .glassbtn {
    width: 100%;
    min-height: 34px;
    background: var(--glass-item);
    border-color: var(--glass-rim);
    color: var(--glass-text);
    box-shadow: none;
  }
  /* Rail tooltips open to the left (the rail is the right edge of the sidebar). */
  .rbtn > .tip {
    inset-inline-start: calc(100% + 12px);
  }
</style>

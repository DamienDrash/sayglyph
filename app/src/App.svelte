<script lang="ts">
  import { onMount, tick } from "svelte";
  import { listen } from "@tauri-apps/api/event";
  import { app } from "./lib/app.svelte";
  import { t } from "./lib/i18n.svelte";
  import { isScreen } from "./lib/app.svelte";
  import { noticeText } from "./lib/keys";
  import type { Done, Notice, Phase, SettingsView } from "./lib/types";
  import Toasts from "./components/Toasts.svelte";
  import Sidebar from "./components/Sidebar.svelte";
  import ContextBar from "./components/ContextBar.svelte";
  import Onboarding from "./screens/Onboarding.svelte";
  import Home from "./screens/Home.svelte";
  import History from "./screens/History.svelte";
  import Dictionary from "./screens/Dictionary.svelte";
  import Snippets from "./screens/Snippets.svelte";
  import Styles from "./screens/Styles.svelte";
  import Models from "./screens/Models.svelte";
  import Settings from "./screens/Settings.svelte";
  import Help from "./screens/Help.svelte";

  onMount(() => {
    app.load().then(() => app.refreshStats());
    const subs = [
      listen<Phase>("phase", (e) => (app.phase = e.payload)),
      listen<{ level: number; seconds: number }>("level", (e) => {
        app.level = e.payload.level;
        app.levelSeconds = e.payload.seconds;
      }),
      listen<Done>("done", (e) => {
        app.lastDone = e.payload;
        app.doneTick++;
        app.refreshStats();
      }),
      listen<Notice>("notice", (e) => app.toast(noticeText(e.payload), e.payload.level)),
      listen<{ id: string; done: number; total: number }>("model-progress", (e) => {
        app.progress = { ...app.progress, [e.payload.id]: { done: e.payload.done, total: e.payload.total } };
      }),
      listen<{ id: string; ok: boolean; error?: string }>("model-done", (e) => {
        const { [e.payload.id]: _gone, ...rest } = app.progress;
        void _gone;
        app.progress = rest;
        const name = app.models.find((m) => m.id === e.payload.id)?.name ?? e.payload.id;
        if (e.payload.ok) app.toast(t("models.downloaded", { name }));
        else if (e.payload.error && e.payload.error !== "cancelled") app.toast(t("models.downloadFailed", { name, error: e.payload.error }), "error");
        app.refreshModels();
      }),
      listen<SettingsView>("settings-changed", (e) => app.setView(e.payload)),
      listen<string>("navigate", (e) => {
        // "settings#updates": a screen and the section to show.
        const [screen, anchor] = e.payload.split("#");
        if (isScreen(screen)) app.go(screen, anchor ?? null);
        else if (e.payload === "onboarding") app.forceOnboarding = true;
      }),
    ];
    const onHash = () => app.syncFromHash();
    window.addEventListener("hashchange", onHash);
    return () => {
      window.removeEventListener("hashchange", onHash);
      for (const s of subs) s.then((f) => f());
    };
  });

  // On a screen change, move focus to the new screen's heading so screen
  // readers announce it and keyboard users start at the top.
  let firstRoute = true;
  $effect(() => {
    void app.route;
    if (firstRoute) {
      firstRoute = false;
      return;
    }
    tick().then(() => {
      const main = document.getElementById("main");
      main?.scrollTo({ top: 0 });
      const h = document.querySelector<HTMLElement>("main h1");
      if (!h) return;
      if (!h.hasAttribute("tabindex")) h.setAttribute("tabindex", "-1");
      h.focus({ preventScroll: true });
    });
  });

  const showOnboarding = $derived(app.settings !== null && (!app.settings.onboarding_done || app.forceOnboarding));
</script>

{#if app.loadError}
  <main class="center">
    <h1>{t("app.startFailed")}</h1>
    <div class="error">{app.loadError}</div>
  </main>
{:else if app.settings === null}
  <main class="center" aria-busy="true">
    <p class="muted">{t("app.starting")}</p>
  </main>
{:else if showOnboarding}
  <Onboarding />
{:else}
  <a class="skip" href="#main">{t("app.skipToContent")}</a>
  <div class="layout">
    <Sidebar />
    <div class="content">
    <ContextBar />
    <main id="main">
      {#if app.route === "home"}
        <Home />
      {:else if app.route === "history"}
        <History />
      {:else if app.route === "dictionary"}
        <Dictionary />
      {:else if app.route === "snippets"}
        <Snippets />
      {:else if app.route === "styles"}
        <Styles />
      {:else if app.route === "models"}
        <Models />
      {:else if app.route === "settings"}
        <Settings />
      {:else if app.route === "help"}
        <Help />
      {/if}
    </main>
    </div>
  </div>
{/if}
<Toasts />

<style>
  .layout {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    height: 100vh;
  }
  .content {
    position: relative;
    min-width: 0;
    height: 100vh;
  }
  main {
    container: main / inline-size;
    height: 100%;
    overflow-y: auto;
    padding: 56px clamp(32px, 6vw, 72px) 80px;
  }
  main#main > :global(*) {
    max-width: 700px;
  }
  main.center {
    max-width: 640px;
    height: auto;
    margin: 12vh auto 0;
    padding: 24px;
  }
  .skip {
    position: absolute;
    inset-inline-start: -9999px;
    top: 8px;
    z-index: 100;
    background: var(--btn-bg);
    color: var(--btn-fg);
    padding: 6px 14px;
    border-radius: 999px;
  }
  .skip:focus {
    inset-inline-start: 8px;
  }
</style>

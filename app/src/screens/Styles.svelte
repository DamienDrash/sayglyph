<script lang="ts">
  import { liquidSelect } from "../lib/liquid";
  import { radioGroup } from "../lib/radios";
  import type { Component } from "svelte";
  import Locked from "../components/Locked.svelte";
  import PageHeader from "../components/PageHeader.svelte";
  import { api, type CleanResult } from "../lib/api";
  import { app, attempt, useRail } from "../lib/app.svelte";
  import { fmtMs } from "../lib/format";
  import { t } from "../lib/i18n.svelte";
  import { Briefcase, Code, Mail, RefreshCw, Shapes, Sparkles, User } from "../lib/icons";
  import type { Category, CleanupLevel, RunningApp, Style } from "../lib/types";

  const CATEGORIES: { id: Category; icon: Component }[] = [
    { id: "personal", icon: User },
    { id: "work", icon: Briefcase },
    { id: "email", icon: Mail },
    { id: "code", icon: Code },
    { id: "other", icon: Shapes },
  ];
  const STYLES: Style[] = ["formal", "casual", "very_casual", "excited", "verbatim"];
  const LEVELS: CleanupLevel[] = ["none", "light", "full"];

  let apps = $state<RunningApp[]>([]);
  let appsLoaded = $state(false);
  let sample = $state("");
  let tryStyle = $state<Style>("casual");
  let result = $state<CleanResult | null>(null);
  let cleaning = $state(false);

  const s = $derived(app.settings!);
  const stylesLocked = $derived(app.isLocked("styles"));
  const catsLocked = $derived(app.isLocked("app_categories"));
  const cleanupLocked = $derived(app.isLocked("cleanup"));

  async function loadApps() {
    const r = await attempt(() => api.listRunningApps());
    if (r) apps = r.sort((a, b) => a.name.localeCompare(b.name));
    appsLoaded = true;
  }
  loadApps();

  function setStyle(c: Category, st: Style) {
    app.patch({ styles: { ...s.styles, [c]: st } });
  }

  function setCategory(a: RunningApp, c: Category) {
    const next = { ...s.app_categories, [a.bundle_id]: c };
    app.patch({ app_categories: next });
    apps = apps.map((x) => (x.bundle_id === a.bundle_id ? { ...x, category: c, overridden: true } : x));
  }

  function resetCategory(a: RunningApp) {
    const { [a.bundle_id]: _drop, ...rest } = s.app_categories;
    void _drop;
    app.patch({ app_categories: rest });
    // The built-in category comes back with the next list.
    setTimeout(loadApps, 500);
  }

  const appsIn = (c: Category) => apps.filter((a) => (s.app_categories[a.bundle_id] ?? a.category) === c).map((a) => a.name);

  async function tryIt(e: SubmitEvent) {
    e.preventDefault();
    if (!sample.trim()) return;
    cleaning = true;
    result = (await attempt(() => api.cleanText(sample, tryStyle))) ?? null;
    cleaning = false;
  }

  useRail(() => [{ id: "refresh", label: t("styles.refreshApps"), icon: RefreshCw, run: loadApps }]);
</script>

<PageHeader title={t("styles.title")}>
  {#snippet sub()}
    <p>{t("styles.lead")}</p>
  {/snippet}
</PageHeader>

<section class="card" aria-labelledby="st-cats">
  <div class="card-head">
    <h2 id="st-cats">{t("styles.byCategory")}</h2>
    {#if stylesLocked}<Locked />{/if}
  </div>
  {#each CATEGORIES as c (c.id)}
    {@const Icon = c.icon}
    {@const current = s.styles[c.id]}
    <div class="cat">
      <div class="cname">
        <span class="cicon" aria-hidden="true"><Icon size={18} /></span>
        <div class="ctext">
          <p class="rtitle" id="cat-{c.id}">{t(`category.${c.id}`)}</p>
          <p class="mono small muted apps-in">{appsIn(c.id).slice(0, 4).join(" · ") || t(`category.${c.id}Hint`)}</p>
        </div>
      </div>
      <div class="segmented" use:liquidSelect use:radioGroup role="radiogroup" aria-labelledby="cat-{c.id}">
        {#each STYLES as st (st)}
          <button type="button" role="radio" aria-checked={current === st} disabled={stylesLocked} onclick={() => setStyle(c.id, st)}>
            {t(`style.${st}.name`)}
          </button>
        {/each}
      </div>
      <p class="example"><span class="label">{t("styles.example")}</span> {t(`style.${current}.example`)}</p>
    </div>
  {/each}
</section>

<div class="grid-two">
  <section class="card" aria-labelledby="st-cleanup">
    <div class="card-head">
      <h2 id="st-cleanup">{t("styles.cleanupTitle")}</h2>
      {#if cleanupLocked}<Locked />{/if}
    </div>
    <div class="segmented" use:liquidSelect use:radioGroup role="radiogroup" aria-labelledby="st-cleanup">
      {#each LEVELS as l (l)}
        <button type="button" role="radio" aria-checked={s.cleanup === l} disabled={cleanupLocked} onclick={() => app.patch({ cleanup: l })}>
          {t(`cleanup.${l}.name`)}
        </button>
      {/each}
    </div>
    <p class="small muted cdesc">{t(`cleanup.${s.cleanup}.text`)}</p>
    {#if s.cleanup === "full"}
      <p class="small">
        {t("styles.usesModel", { model: s.llm.kind === "builtin" ? (app.models.find((m) => m.id === (s.llm.kind === "builtin" ? s.llm.model : ""))?.name ?? s.llm.model) : s.llm.model })} ·
        <button class="link" type="button" onclick={() => app.go("models")}>{t("styles.changeModel")}</button>
      </p>
    {/if}
  </section>

  <section class="card" aria-labelledby="st-try">
    <div class="card-head">
      <h2 id="st-try">{t("styles.tryTitle")}</h2>
      <span class="label">{t("styles.tryLabel")}</span>
    </div>
    <form onsubmit={tryIt}>
      <label class="sr-only" for="st-sample">{t("styles.trySample")}</label>
      <textarea id="st-sample" rows="3" bind:value={sample} placeholder={t("styles.tryPlaceholder")}></textarea>
      <div class="tryrow">
        <label class="sr-only" for="st-style">{t("styles.tryStyle")}</label>
        <select id="st-style" bind:value={tryStyle}>
          {#each STYLES as st (st)}<option value={st}>{t(`style.${st}.name`)}</option>{/each}
        </select>
        <button type="submit" class="primary" disabled={!sample.trim() || cleaning}>
          {#if cleaning}<span class="spin" aria-hidden="true"></span>{t("styles.cleaning")}{:else}<Sparkles size={16} aria-hidden="true" />{t("styles.tryButton")}{/if}
        </button>
      </div>
    </form>
    {#if result}
      <div class="result" aria-live="polite">
        <p class="prose-box">{result.text}</p>
        <p class="mono small muted">{result.usedModel} · {fmtMs(result.llmMs)}</p>
      </div>
    {/if}
  </section>
</div>

<section class="card" aria-labelledby="st-apps">
  <div class="card-head">
    <h2 id="st-apps">{t("styles.perApp")}</h2>
    {#if catsLocked}<Locked />{:else}<span class="label">{t("styles.perAppLabel")}</span>{/if}
  </div>
  <p class="small muted">{t("styles.perAppText")}</p>
  {#if appsLoaded && apps.length === 0}
    <p class="small muted">{t("styles.noApps")}</p>
  {:else}
    <table>
      <thead>
        <tr>
          <th scope="col">{t("styles.colApp")}</th>
          <th scope="col">{t("styles.colCategory")}</th>
          <th scope="col">{t("styles.colStyle")}</th>
          <th scope="col"><span class="sr-only">{t("common.actions")}</span></th>
        </tr>
      </thead>
      <tbody>
        {#each apps as a (a.bundle_id)}
          {@const cat = s.app_categories[a.bundle_id] ?? a.category}
          <tr>
            <th scope="row">
              <span class="aname">{a.name}</span>
              <span class="code small muted bundle">{a.bundle_id}</span>
            </th>
            <td>
              <label class="sr-only" for="cat-{a.bundle_id}">{t("styles.categoryFor", { app: a.name })}</label>
              <select id="cat-{a.bundle_id}" value={cat} disabled={catsLocked} onchange={(e) => setCategory(a, (e.currentTarget as HTMLSelectElement).value as Category)}>
                {#each CATEGORIES as c (c.id)}<option value={c.id}>{t(`category.${c.id}`)}</option>{/each}
              </select>
            </td>
            <td class="small">{t(`style.${s.styles[cat]}.name`)}</td>
            <td class="act">
              {#if s.app_categories[a.bundle_id] && !catsLocked}
                <button type="button" class="ghost" onclick={() => resetCategory(a)}>{t("styles.reset")}</button>
              {:else if a.overridden || s.app_categories[a.bundle_id]}
                <span class="badge plain">{t("styles.custom")}</span>
              {/if}
            </td>
          </tr>
        {/each}
      </tbody>
    </table>
  {/if}
</section>

<style>
  .cat {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    gap: 6px 20px;
    align-items: center;
    padding: 14px 0;
    border-bottom: 1px solid var(--line);
  }
  .cat:last-child {
    border-bottom: none;
    padding-bottom: 4px;
  }
  .cname {
    display: flex;
    gap: 12px;
    align-items: center;
    min-width: 0;
  }
  .ctext {
    min-width: 0;
  }
  .cicon {
    display: grid;
    place-items: center;
    width: 24px;
    height: 24px;
    color: var(--text-2);
    flex: none;
  }
  .rtitle {
    margin: 0;
    font-weight: 500;
  }
  .apps-in {
    margin: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .example {
    grid-column: 1 / -1;
    margin-block: 2px 0;
    margin-inline-start: 36px;
    font-size: 12.5px;
    color: var(--text-2);
  }
  .example .label {
    margin-inline-end: 6px;
  }
  .grid-two {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
    gap: 0 48px;
  }
  @media (max-width: 1080px) {
    .grid-two {
      grid-template-columns: 1fr;
    }
    .cat {
      grid-template-columns: 1fr;
    }
    .example {
      margin-inline-start: 0;
    }
  }
  .cdesc {
    margin-top: 12px;
  }
  .tryrow {
    display: flex;
    gap: 8px;
    margin-top: 10px;
  }
  .tryrow select {
    width: auto;
    flex: 1;
  }
  .result {
    margin-top: 14px;
  }
  .result .mono {
    margin: 6px 0 0;
  }
  .aname {
    display: block;
  }
  .bundle {
    font-weight: 400;
  }
  td select {
    width: auto;
    min-width: 160px;
  }
  .act {
    text-align: end;
  }
</style>

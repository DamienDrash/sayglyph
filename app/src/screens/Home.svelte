<script lang="ts">
  import Keys from "../components/Keys.svelte";
  import PageHeader from "../components/PageHeader.svelte";
  import EnginePill from "../components/EnginePill.svelte";
  import Heatmap from "../components/Heatmap.svelte";
  import WordsChart from "../components/WordsChart.svelte";
  import { api } from "../lib/api";
  import { app, attempt, useRail } from "../lib/app.svelte";
  import { fmtDay, fmtMinutes, fmtMs, fmtWhen, parseDay } from "../lib/format";
  import { fmtNumber, t } from "../lib/i18n.svelte";
  import { Check, ClipboardPaste, Copy, Mic, WandSparkles } from "../lib/icons";
  import { dailySeries } from "../lib/series";
  import type { HistoryEntry } from "../lib/types";

  let recent = $state<HistoryEntry[]>([]);
  let copied = $state<number | null>(null);

  $effect(() => {
    void app.doneTick;
    if (app.settings?.history) {
      api.getHistory(null, 5, 0).then((r) => (recent = r.entries)).catch((e) => app.error(e));
    } else recent = [];
  });

  const sc = $derived(app.view?.shortcut);
  const stats = $derived(app.stats);
  const avg = $derived(app.dailyAverage);
  const delta = $derived(avg > 0 && stats ? Math.round(((stats.words_today - avg) / avg) * 100) : null);
  const series = $derived(dailySeries(stats, 84));
  const heat = $derived(dailySeries(stats, 7 * 13));
  const total84 = $derived(series.reduce((a, d) => a + d.words, 0));
  const active84 = $derived(series.filter((d) => d.words > 0));
  const best = $derived(series.reduce((b, d) => (d.words > b.words ? d : b), series[0] ?? { day: "", words: 0, dictations: 0 }));
  const appMax = $derived(Math.max(1, ...(stats?.apps ?? []).map((a) => a.words)));
  const recording = $derived(app.phase.phase === "recording");

  function toggle(mode: "dictate" | "command") {
    attempt(() => api.toggleDictation(mode));
  }

  async function copy(e: HistoryEntry) {
    const ok = await attempt(() => api.copyText(e.final_text));
    if (ok !== undefined) {
      copied = e.id;
      setTimeout(() => (copied = copied === e.id ? null : copied), 1400);
    }
  }

  useRail(() => [
    {
      id: "handsfree",
      label: recording ? t("home.stop") : t("home.handsFree"),
      icon: Mic,
      primary: true,
      run: () => toggle("dictate"),
    },
    { id: "command", label: t("home.commandNow"), icon: WandSparkles, run: () => toggle("command"), disabled: !app.settings?.command_mode },
    { id: "paste", label: t("nav.pasteLast"), icon: ClipboardPaste, run: () => attempt(() => api.pasteLast()) },
  ]);
</script>

<PageHeader crumb={t("nav.home")} title={t("home.title")}>
  {#snippet sub()}
    {#if stats}
      <p class="mono small">{t("home.subToday", { words: stats.words_today, dictations: series[series.length - 1]?.dictations ?? 0 })} · {t("home.subStreak", { count: stats.current_streak })}</p>
    {/if}
  {/snippet}
  {#snippet actions()}
    <EnginePill />
    <button class="primary" type="button" onclick={() => toggle("dictate")} disabled={app.phase.phase === "processing" || app.phase.phase === "unavailable"}>
      <Mic size={16} aria-hidden="true" />{recording ? t("home.stop") : t("home.handsFree")}
    </button>
  {/snippet}
</PageHeader>

{#if app.phase.phase === "unavailable"}
  <div class="notice warn" role="alert">
    <p><strong>{t("home.unavailable")}</strong> {app.phase.message}</p>
  </div>
{/if}

{#if app.needs.length}
  <section class="notice attention needs" aria-labelledby="home-needs">
    <h2 id="home-needs">{t("home.needsTitle")}</h2>
    <ul>
      {#each app.needs as n (n.id)}
        <li>
          <span><strong>{t(`needs.${n.id}.title`)}</strong> <span class="muted">{t(`needs.${n.id}.text`)}</span></span>
          <button type="button" class="primary" onclick={() => app.go(n.screen, n.anchor ?? null)}>{t(`needs.${n.id}.action`)}</button>
        </li>
      {/each}
    </ul>
  </section>
{/if}

<div class="grid-top">
  <section class="card kpi" aria-labelledby="home-today">
    <div class="card-head">
      <h2 id="home-today">{t("home.wordsToday")}</h2>
      <span class="label">{fmtDay(new Date())}</span>
    </div>
    {#if stats}
      <div class="hero-row">
        <p class="hero-num">{fmtNumber(stats.words_today)}</p>
        {#if delta !== null}
          <span class="chip" class:lime={delta > 0}>{delta > 0 ? "↑" : delta < 0 ? "↓" : "·"} {delta > 0 ? "+" : ""}{delta} %</span>
        {/if}
      </div>
      <p class="small muted">{t("home.vsAverage", { avg: Math.round(avg) })}</p>
      <dl class="kv">
        <dt>{t("home.kpi.week")}</dt>
        <dd>{fmtNumber(stats.words_week)}</dd>
        <dt>{t("home.kpi.total")}</dt>
        <dd>{fmtNumber(stats.total_words)}</dd>
        <dt>{t("home.kpi.wpm")}</dt>
        <dd>{fmtNumber(stats.wpm)}</dd>
        <dt>{t("home.kpi.saved")}</dt>
        <dd>{fmtMinutes(stats.minutes_saved)}</dd>
        <dt>{t("home.kpi.streak")}</dt>
        <dd>{t("home.days", { count: stats.current_streak })} · {t("home.best", { count: stats.longest_streak })}</dd>
        <dt>{t("home.kpi.latency")}</dt>
        <dd>{fmtMs(stats.median_latency_ms)}</dd>
      </dl>
    {:else}
      <p class="small muted">{t("common.loading")}</p>
    {/if}
  </section>

  <section class="card howto" aria-labelledby="home-howto">
    <div class="card-head">
      <h2 id="home-howto">{t("home.howTitle")}</h2>
      <span class="label">{t("home.howLabel")}</span>
    </div>
    <ul class="keys">
      <li>
        <span class="ktext"><strong>{t("home.how.dictate.title")}</strong><span class="small muted">{t("home.how.dictate.text")}</span></span>
        <span class="combo"><span class="hold">{t("home.hold")}</span>{#if sc}<Keys caps={sc.caps} />{/if}</span>
      </li>
      <li>
        <span class="ktext"><strong>{t("home.how.handsFree.title")}</strong><span class="small muted">{t("home.how.handsFree.text")}</span></span>
        <span class="combo">{#if sc}<Keys caps={sc.caps} twice />{#if sc.space_hands_free}<span class="or">{t("home.or")}</span><Keys caps={[...sc.caps, "space"]} />{/if}{/if}</span>
      </li>
      <li class:off={!app.settings?.command_mode}>
        <span class="ktext"><strong>{t("home.how.command.title")}</strong><span class="small muted">{t("home.how.command.text")}{#if !app.settings?.command_mode} · {t("home.off")}{/if}</span></span>
        <span class="combo">{#if sc}<Keys caps={sc.command_caps} />{/if}</span>
      </li>
      <li>
        <span class="ktext"><strong>{t("home.how.cancel.title")}</strong><span class="small muted">{t("home.how.cancel.text")}</span></span>
        <span class="combo"><kbd class="key">esc</kbd></span>
      </li>
    </ul>
    <p class="small muted tip">{t("home.howTip")}</p>
  </section>
</div>

{#if stats}
  <section class="instrument" aria-labelledby="home-line">
    <p class="i-eyebrow">{t("home.lineEyebrow")}</p>
    <h2 id="home-line">{t("home.lineTitle")}</h2>
    <p class="i-desc">{t("home.lineDesc")}</p>
    <WordsChart days={series} />
    <div class="i-stats">
      <div>
        <p class="s-label">{t("home.stat.total")}</p>
        <p class="s-num">{fmtNumber(total84)}</p>
        <p class="s-sub">{t("home.stat.totalSub", { count: active84.length })}</p>
      </div>
      <div>
        <p class="s-label">{t("home.stat.best")}</p>
        <p class="s-num">{fmtNumber(best.words)}</p>
        <p class="s-sub">{best.day ? fmtDay(parseDay(best.day)) : "–"}</p>
      </div>
      <div>
        <p class="s-label">{t("home.stat.perActive")}</p>
        <p class="s-num">{fmtNumber(active84.length ? Math.round(total84 / active84.length) : 0)}</p>
        <p class="s-sub">{t("home.stat.perActiveSub")}</p>
      </div>
    </div>
  </section>

  <div class="grid-two">
    <section class="instrument" aria-labelledby="home-heat">
      <p class="i-eyebrow">{t("home.heatEyebrow")}</p>
      <h2 id="home-heat">{t("home.heatTitle")}</h2>
      <p class="i-desc">{t("home.heatDesc")}</p>
      <Heatmap days={heat} weeks={12} />
    </section>

    <section class="card" aria-labelledby="home-apps">
      <div class="card-head">
        <h2 id="home-apps">{t("home.appsTitle")}</h2>
        <span class="label">{t("home.appsLabel")}</span>
      </div>
      {#if stats.apps.length === 0}
        <p class="small muted">{t("home.appsEmpty")}</p>
      {:else}
        <ol class="apps">
          {#each stats.apps.slice(0, 6) as a, i (a.name)}
            <li class="enter" style:--i={i}>
              <span class="aname">{a.name}</span>
              <span class="bar" aria-hidden="true"><span style:width={`${(a.words / appMax) * 100}%`}></span></span>
              <span class="mono aval">{fmtNumber(a.words)}</span>
            </li>
          {/each}
        </ol>
      {/if}
    </section>
  </div>
{/if}

<section class="card" aria-labelledby="home-recent">
  <div class="card-head">
    <h2 id="home-recent">{t("home.recentTitle")}</h2>
    {#if app.settings?.history}<button class="ghost" type="button" onclick={() => app.go("history")}>{t("home.allHistory")} →</button>{/if}
  </div>
  {#if !app.settings?.history}
    <p class="small muted">{t("home.historyOff")}</p>
  {:else if recent.length === 0}
    <p class="small muted">{t("home.recentEmpty")}</p>
  {:else}
    <ul class="recent">
      {#each recent as e, i (e.id)}
        <li class="enter" style:--i={i}>
          <span class="mono small muted when">{fmtWhen(e.created_at)}</span>
          <span class="rtext">
            <span class="rmeta mono small muted">{e.app_name ?? t("history.unknownApp")}{e.mode === "command" ? ` · ${t("mode.command")}` : ""} · {t("home.wordsCount", { count: e.words })}</span>
            <span class="rbody">{e.final_text}</span>
          </span>
          <button class="ghost icon" type="button" aria-label={t("common.copy")} title={t("common.copy")} onclick={() => copy(e)}>
            {#if copied === e.id}<Check size={16} aria-hidden="true" />{:else}<Copy size={16} aria-hidden="true" />{/if}
          </button>
        </li>
      {/each}
    </ul>
  {/if}
</section>

<style>
  .grid-top,
  .grid-two {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
    gap: 16px;
    align-items: stretch;
  }
  .grid-two {
    grid-template-columns: minmax(0, 1.25fr) minmax(0, 1fr);
  }
  .grid-top > .card,
  .grid-two > .card,
  .grid-two > .instrument {
    margin-bottom: 16px;
  }
  @media (max-width: 1080px) {
    .grid-top,
    .grid-two {
      grid-template-columns: 1fr;
    }
  }
  .needs h2 {
    margin: 0 0 8px;
  }
  .needs ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .needs li {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    padding: 8px 0;
    border-top: 1px solid var(--line);
  }
  .needs li:first-child {
    border-top: none;
  }
  .hero-row {
    display: flex;
    align-items: flex-start;
    gap: 12px;
  }
  .hero-num {
    margin: 4px 0 8px;
  }
  .hero-row .chip {
    margin-top: 12px;
  }
  .kv {
    margin-top: 10px;
  }
  .keys {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .keys li {
    display: grid;
    grid-template-columns: minmax(0, 1fr) max-content;
    align-items: center;
    gap: 16px;
    padding: 11px 0;
    border-bottom: 1px dotted var(--line-strong);
  }
  .keys li:last-child {
    border-bottom: none;
  }
  .keys li.off {
    opacity: 0.6;
  }
  .combo {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    color: var(--muted);
    font-family: var(--mono);
    font-size: 12px;
  }
  .ktext {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  .ktext strong {
    font-weight: 600;
    font-size: 14px;
  }
  .hold,
  .or {
    font-size: 11px;
    text-transform: uppercase;
    letter-spacing: 0.08em;
  }
  .or {
    margin: 0 4px;
  }
  .howto .tip {
    margin: 12px 0 0;
  }
  .apps {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .apps li {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    grid-template-areas: "name val" "bar bar";
    align-items: center;
    gap: 6px 12px;
    padding: 9px 0 11px;
    border-bottom: 1px dotted var(--line-strong);
  }
  .apps li:last-child {
    border-bottom: none;
  }
  .aname {
    grid-area: name;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 13px;
  }
  .bar {
    grid-area: bar;
    height: 6px;
    border-radius: 999px;
    background-image: repeating-linear-gradient(45deg, var(--line-strong) 0 1px, transparent 1px 6px);
    overflow: hidden;
  }
  .bar span {
    display: block;
    height: 100%;
    border-radius: inherit;
    background: var(--ink);
  }
  .aval {
    grid-area: val;
    font-size: 13px;
    min-width: 64px;
    text-align: end;
  }
  .recent {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .recent li {
    display: grid;
    grid-template-columns: 110px minmax(0, 1fr) auto;
    gap: 12px;
    align-items: start;
    padding: 10px 0;
    border-bottom: 1px solid var(--line);
  }
  .recent li:last-child {
    border-bottom: none;
  }
  .when {
    padding-top: 2px;
  }
  .rtext {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  .rbody {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>

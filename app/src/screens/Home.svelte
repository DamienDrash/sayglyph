<script lang="ts">
  import Keys from "../components/Keys.svelte";
  import PageHeader from "../components/PageHeader.svelte";
  import EnginePill from "../components/EnginePill.svelte";
  import Heatmap from "../components/Heatmap.svelte";
  import WordsChart from "../components/WordsChart.svelte";
  import { api } from "../lib/api";
  import { app, attempt, useRail } from "../lib/app.svelte";
  import { fmtDay, fmtLongDate, fmtMinutes, fmtMs, fmtWhen, parseDay } from "../lib/format";
  import { fmtNumber, t } from "../lib/i18n.svelte";
  import { Check, ClipboardPaste, Copy, Mic, TextQuote, WandSparkles } from "../lib/icons";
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
    { id: "raw", label: t("nav.insertRaw"), icon: TextQuote, run: () => attempt(() => api.insertRaw()) },
  ]);
</script>

<PageHeader title={t("home.title")}>
  {#snippet sub()}
    <p>{fmtLongDate(new Date())}</p>
  {/snippet}
</PageHeader>

{#if app.info?.policy_error}
  {@const pe = app.info.policy_error}
  <div class="notice warn" role="alert">
    <p><strong>{t("home.policyInvalidTitle")}</strong> {t("home.policyInvalid", { file: pe.source })}</p>
    <p class="small muted">{pe.reason}</p>
  </div>
{:else if app.phase.phase === "unavailable"}
  <div class="notice warn" role="alert">
    <p><strong>{t("home.unavailable")}</strong> {app.phase.message}</p>
  </div>
{/if}
{#if app.info?.store_error}
  <div class="notice warn" role="alert">
    <p>{t("notice.store_unavailable", { detail: app.info.store_error })}</p>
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

<section class="today" aria-labelledby="home-today">
  {#if stats}
    <p class="big"><span class="hero-num">{fmtNumber(stats.words_today)}</span> <span class="u" id="home-today">{t("home.wordsToday")}</span></p>
    <p class="meta">
      {t("home.dictationsCount", { count: series[series.length - 1]?.dictations ?? 0 })} · {t("home.subStreak", { count: stats.current_streak })}{#if delta !== null}{" · "}<b>{delta > 0 ? "+" : ""}{delta} %</b>{/if}
    </p>
    <p class="vs">{t("home.vsAverage", { avg: Math.round(avg) })}</p>
  {:else}
    <h2 id="home-today">{t("home.wordsToday")}</h2>
    <p class="muted">{t("common.loading")}</p>
  {/if}
  <div class="actions">
    <button type="button" onclick={() => toggle("dictate")} disabled={app.phase.phase === "processing" || app.phase.phase === "unavailable"}>
      <Mic size={15} aria-hidden="true" />{recording ? t("home.stop") : t("home.handsFree")}
    </button>
    <EnginePill />
  </div>
  {#if stats}
    <dl class="kpis">
      <div><dt>{t("home.kpi.week")}</dt><dd>{fmtNumber(stats.words_week)}</dd></div>
      <div><dt>{t("home.kpi.total")}</dt><dd>{fmtNumber(stats.total_words)}</dd></div>
      <div><dt>{t("home.kpi.wpm")}</dt><dd>{fmtNumber(stats.wpm)}</dd></div>
      <div><dt>{t("home.kpi.saved")}</dt><dd>{fmtMinutes(stats.minutes_saved)}</dd></div>
      <div><dt>{t("home.kpi.streak")}</dt><dd>{t("home.days", { count: stats.current_streak })} · {t("home.best", { count: stats.longest_streak })}</dd></div>
      <div><dt>{t("home.kpi.latency")}</dt><dd>{fmtMs(stats.median_latency_ms)}</dd></div>
    </dl>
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
  <p class="small tip">{t("home.howTip")}</p>
</section>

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
              <span class="aval">{fmtNumber(a.words)}</span>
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
          <span class="small muted when">{fmtWhen(e.created_at)}</span>
          <span class="rtext">
            <span class="rmeta small muted">{e.app_name ?? t("history.unknownApp")}{e.mode === "command" ? ` · ${t("mode.command")}` : ""} · {t("home.wordsCount", { count: e.words })}</span>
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
  /* Today: one large number, a quiet line of facts, then air. */
  .today {
    margin-bottom: var(--sp-12);
  }
  .big {
    display: flex;
    align-items: baseline;
    flex-wrap: wrap;
    gap: 12px;
    margin: 0;
  }
  .u {
    font-size: 15px;
    color: var(--text-2);
  }
  .meta {
    color: var(--text-2);
    margin: 10px 0 0;
  }
  .meta b {
    font-weight: 500;
    color: var(--accent-ink);
  }
  .vs {
    color: var(--text-3);
    font-size: 12.5px;
    margin: 2px 0 0;
  }
  .today .actions {
    margin-top: 24px;
  }
  .kpis {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 18px 24px;
    margin: 36px 0 0;
    padding-top: 16px;
    border-top: 1px solid var(--line);
  }
  .kpis dt {
    font-size: 12px;
    color: var(--text-2);
  }
  .kpis dd {
    margin: 3px 0 0;
    font-size: 17px;
    font-weight: 300;
    font-variant-numeric: tabular-nums;
  }
  .grid-two {
    display: grid;
    grid-template-columns: minmax(0, 1.25fr) minmax(0, 1fr);
    gap: 0 48px;
    align-items: start;
  }
  @media (max-width: 1080px) {
    .grid-two {
      grid-template-columns: 1fr;
    }
  }
  .needs h2 {
    margin: 0 0 6px;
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
  .keys {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .keys li {
    display: grid;
    grid-template-columns: minmax(0, 1fr) max-content;
    align-items: center;
    gap: 24px;
    padding: 14px 0;
    border-bottom: 1px solid var(--line);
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
    gap: 6px;
    color: var(--text-3);
    font-size: 12px;
  }
  .ktext {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }
  .ktext strong {
    font-weight: 500;
  }
  .or {
    margin: 0 4px;
  }
  .howto .tip {
    margin: 16px 0 0;
    color: var(--text-3);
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
    border-bottom: 1px solid var(--line);
  }
  .apps li:last-child {
    border-bottom: none;
  }
  .aname {
    grid-area: name;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .bar {
    grid-area: bar;
    height: 3px;
    border-radius: 999px;
    background: var(--seg-bg);
    overflow: hidden;
  }
  .bar span {
    display: block;
    height: 100%;
    border-radius: inherit;
    background: var(--text-3);
  }
  .aval {
    grid-area: val;
    min-width: 64px;
    text-align: end;
    font-variant-numeric: tabular-nums;
    color: var(--text-2);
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
    font-variant-numeric: tabular-nums;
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

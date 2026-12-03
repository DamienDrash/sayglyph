<script lang="ts">
  import { liquidSelect } from "../lib/liquid";
  import { save } from "@tauri-apps/plugin-dialog";
  import Modal from "../components/Modal.svelte";
  import PageHeader from "../components/PageHeader.svelte";
  import { api } from "../lib/api";
  import { app, attempt, useRail } from "../lib/app.svelte";
  import { fmtDateTime, fmtMs, fmtWhen } from "../lib/format";
  import { fmtNumber, t } from "../lib/i18n.svelte";
  import { BookA, Check, Copy, FileDown, History, Search, Trash2 } from "../lib/icons";
  import { MOD } from "../lib/platform";
  import type { HistoryEntry } from "../lib/types";

  const PAGE = 50;
  // svelte-ignore state_referenced_locally
  let query = $state(app.historyQuery);
  let entries = $state<HistoryEntry[]>([]);
  let total = $state(0);
  // Entries the search finds (all without a search): what "Show more" pages through.
  let matches = $state(0);
  let loading = $state(true);
  let selected = $state<HistoryEntry | null>(null);
  let detailOpen = $state(false);
  let showRaw = $state(false);
  let confirmClear = $state(false);
  let clearing = $state(false);
  let copied = $state(false);
  let term = $state("");
  let heardAs = $state("");

  const historyOn = $derived(app.settings?.history ?? true);
  const retention = $derived(app.settings?.history_retention_days ?? 30);

  async function load(reset = true) {
    loading = true;
    const r = await attempt(() => api.getHistory(query.trim() || null, PAGE, reset ? 0 : entries.length));
    loading = false;
    if (!r) return;
    entries = reset ? r.entries : [...entries, ...r.entries];
    total = r.total;
    matches = r.matches;
  }

  // Reload on search (debounced) and after each finished dictation.
  let timer: ReturnType<typeof setTimeout> | undefined;
  $effect(() => {
    void query;
    void app.doneTick;
    void historyOn;
    clearTimeout(timer);
    timer = setTimeout(() => load(true), 180);
    return () => clearTimeout(timer);
  });
  $effect(() => () => (app.historyQuery = ""));

  function open(e: HistoryEntry) {
    selected = e;
    showRaw = false;
    copied = false;
    term = "";
    heardAs = "";
    detailOpen = true;
  }

  async function copySelected() {
    if (!selected) return;
    const r = await attempt(() => api.copyText(showRaw ? selected!.raw_text : selected!.final_text));
    if (r !== undefined) {
      copied = true;
      setTimeout(() => (copied = false), 1400);
    }
  }

  async function remove() {
    if (!selected) return;
    const id = selected.id;
    const r = await attempt(() => api.deleteHistory(id), t("history.deleted"));
    if (r !== undefined) {
      detailOpen = false;
      entries = entries.filter((e) => e.id !== id);
      total = Math.max(0, total - 1);
      matches = Math.max(0, matches - 1);
    }
  }

  async function exportJson() {
    const path = await attempt(() => save({ defaultPath: "sayglyph-history.json", filters: [{ name: "JSON", extensions: ["json"] }] }));
    if (!path) return;
    const n = await attempt(() => api.exportHistory(path));
    if (n !== undefined) app.toast(t("history.exported", { count: n }));
  }

  async function clearAll() {
    clearing = true;
    const n = await attempt(() => api.clearHistory());
    clearing = false;
    confirmClear = false;
    if (n !== undefined) {
      app.toast(t("history.cleared", { count: n }));
      load(true);
    }
  }

  async function addWord(e: SubmitEvent) {
    e.preventDefault();
    if (!term.trim()) return;
    const r = await attempt(() => api.addDictionary(term.trim(), heardAs.trim() || null), t("dictionary.added", { term: term.trim() }));
    if (r !== undefined) {
      term = "";
      heardAs = "";
    }
  }

  /** Prefill the dictionary form from text selected in the detail view. */
  function takeSelection() {
    const s = window.getSelection()?.toString().trim();
    if (s && s.length < 60) term = s;
  }

  useRail(() => [
    { id: "export", label: t("history.export"), icon: FileDown, run: exportJson, disabled: !total },
    { id: "clear", label: t("history.clear"), icon: Trash2, run: () => (confirmClear = true), disabled: !total },
  ]);
</script>

<PageHeader title={t("history.title")}>
  {#snippet sub()}
    <p>
      <span class="mono">{t("history.count", { count: total })}</span> ·
      {#if historyOn}
        {retention > 0 ? t("history.kept", { count: retention }) : t("history.keptForever")} ·
        <button class="link" type="button" onclick={() => app.go("settings", "privacy")}>{t("history.change")}</button>
      {:else}
        {t("history.offShort")}
      {/if}
    </p>
  {/snippet}
  {#snippet actions()}
    <button type="button" onclick={exportJson} disabled={!total}><FileDown size={16} aria-hidden="true" />{t("history.export")}</button>
    <button type="button" class="danger" onclick={() => (confirmClear = true)} disabled={!total}><Trash2 size={16} aria-hidden="true" />{t("history.clear")}</button>
  {/snippet}
</PageHeader>

{#if !historyOn}
  <section class="card empty-state">
    <span class="eicon" aria-hidden="true"><History size={26} /></span>
    <h2>{t("history.offTitle")}</h2>
    <p class="muted">{t("history.offText")}</p>
    <button type="button" class="primary" onclick={() => app.patch({ history: true })} disabled={app.isLocked("history")}>{t("history.turnOn")}</button>
  </section>
{:else}
  <div class="toolbar">
    <div class="search">
      <Search size={16} aria-hidden="true" />
      <label class="sr-only" for="history-search">{t("history.search")}</label>
      <input id="history-search" data-search type="search" bind:value={query} placeholder={t("history.searchPlaceholder")} autocomplete="off" />
      <kbd dir="ltr" aria-hidden="true">{MOD}K</kbd>
    </div>
  </div>

  {#if !loading && entries.length === 0}
    <section class="card empty-state">
      <span class="eicon" aria-hidden="true"><History size={26} /></span>
      {#if query.trim()}
        <h2>{t("history.noMatchTitle")}</h2>
        <p class="muted">{t("history.noMatchText", { query: query.trim() })}</p>
      {:else}
        <h2>{t("history.emptyTitle")}</h2>
        <p class="muted">{t("history.emptyText")}</p>
      {/if}
    </section>
  {:else}
    <div class="table-card">
      <table class="htable">
        <colgroup><col class="c-time" /><col class="c-app" /><col class="c-mode" /><col class="c-words" /><col /></colgroup>
        <thead>
          <tr>
            <th scope="col">{t("history.colTime")}</th>
            <th scope="col">{t("history.colApp")}</th>
            <th scope="col">{t("history.colMode")}</th>
            <th scope="col" class="num-col">{t("history.colWords")}</th>
            <th scope="col">{t("history.colText")}</th>
          </tr>
        </thead>
        <tbody>
          {#each entries as e, i (e.id)}
            <tr class="enter" style:--i={i}>
              <td class="mono small nowrap">{fmtWhen(e.created_at)}</td>
              <td class="nowrap app">{e.app_name ?? t("history.unknownApp")}</td>
              <td>{#if e.mode === "command"}<span class="badge cmd">{t("mode.command")}</span>{:else}<span class="small muted">{t("mode.dictate")}</span>{/if}</td>
              <td class="mono num-col">{fmtNumber(e.words)}</td>
              <td class="textcell">
                <button type="button" class="rowbtn" aria-haspopup="dialog" onclick={() => open(e)}>
                  {e.final_text}
                </button>
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
    {#if entries.length < matches}
      <div class="more"><button type="button" onclick={() => load(false)} disabled={loading}>{t("history.loadMore", { count: matches - entries.length })}</button></div>
    {/if}
  {/if}
{/if}

<Modal bind:open={detailOpen} title={t("history.detailTitle")} wide>
  {#if selected}
    {@const e = selected}
    <div class="dtop">
      <span class="chip">#{e.id}</span>
      <span class="badge" class:cmd={e.mode === "command"}>{t(`mode.${e.mode}`)}</span>
      <span class="mono small dtime">{fmtDateTime(e.created_at)}</span>
    </div>
    <div class="dhead">
      <div class="segmented" use:liquidSelect role="group" aria-label={t("history.textVersion")}>
        <button type="button" aria-pressed={!showRaw} onclick={() => (showRaw = false)}>{t("history.final")}</button>
        <button type="button" aria-pressed={showRaw} onclick={() => (showRaw = true)}>{t("history.showOriginal")}</button>
      </div>
      <button type="button" onclick={copySelected}>
        {#if copied}<Check size={16} aria-hidden="true" />{t("common.copied")}{:else}<Copy size={16} aria-hidden="true" />{t("common.copy")}{/if}
      </button>
    </div>
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
    <p class="prose-box" onmouseup={takeSelection}>{showRaw ? e.raw_text : e.final_text}</p>
    <dl class="kv detail-kv">
      <dt>{t("history.colApp")}</dt>
      <dd>{e.app_name ?? t("history.unknownApp")}{e.app_bundle ? ` · ${e.app_bundle}` : ""}</dd>
      <dt>{t("history.styleUsed")}</dt>
      <dd>{t(`category.${e.category}`)} · {t(`style.${e.style}.name`)}</dd>
      <dt>{t("history.language")}</dt>
      <dd>{e.language ?? "–"}</dd>
      <dt>{t("history.audio")}</dt>
      <dd>{fmtMs(e.audio_ms)}</dd>
      <dt>{t("history.stt")}</dt>
      <dd>{fmtMs(e.stt_ms)}</dd>
      <dt>{t("history.llm")}</dt>
      <dd>{e.llm_ms ? fmtMs(e.llm_ms) : t("history.noLlm")}</dd>
      <dt>{t("history.inserted")}</dt>
      <dd>{e.inserted ? t("common.yes") : t("common.no")}</dd>
    </dl>
    <form class="addword" onsubmit={addWord}>
      <p class="label">{t("history.addWordTitle")}</p>
      <p class="small muted">{t("history.addWordHint")}</p>
      <div class="addrow">
        <label class="sr-only" for="hw-term">{t("dictionary.term")}</label>
        <input id="hw-term" type="text" bind:value={term} placeholder={t("dictionary.termPlaceholder")} />
        <label class="sr-only" for="hw-heard">{t("dictionary.heardAs")}</label>
        <input id="hw-heard" type="text" bind:value={heardAs} placeholder={t("dictionary.heardAsPlaceholder")} />
        <button type="submit" disabled={!term.trim()}><BookA size={16} aria-hidden="true" />{t("dictionary.add")}</button>
      </div>
    </form>
  {/if}
  {#snippet footer()}
    <button type="button" class="danger" onclick={remove}><Trash2 size={16} aria-hidden="true" />{t("common.delete")}</button>
    <button type="button" class="primary" onclick={() => (detailOpen = false)}>{t("common.done")}</button>
  {/snippet}
</Modal>

<Modal bind:open={confirmClear} title={t("history.clearTitle")}>
  <p>{t("history.clearText", { count: total })}</p>
  {#snippet footer()}
    <button type="button" onclick={() => (confirmClear = false)}>{t("common.cancel")} <kbd>esc</kbd></button>
    <button type="button" class="primary" onclick={clearAll} disabled={clearing}>{clearing ? t("common.working") : t("history.clearConfirm")}</button>
  {/snippet}
</Modal>

<style>
  .toolbar {
    margin-bottom: 14px;
  }
  .search {
    display: flex;
    align-items: center;
    gap: 8px;
    max-width: 420px;
    height: 30px;
    padding: 0 6px 0 12px;
    border-radius: 999px;
    background: var(--seg-bg);
    color: var(--text-3);
  }
  .search kbd {
    color: var(--text-2);
  }
  .search:focus-within {
    outline: 2px solid var(--focus);
    outline-offset: 1px;
  }
  .search input {
    box-shadow: none;
    background: transparent;
    padding: 0;
    min-height: 0;
    outline: none;
  }
  .search input:focus-visible {
    outline: none;
  }
  .nowrap {
    white-space: nowrap;
  }
  .app {
    font-weight: 500;
  }
  .num-col {
    text-align: end;
  }
  .badge.cmd {
    color: var(--command-ink);
  }
  .badge.cmd::before {
    background: currentColor;
    box-shadow: none;
  }
  .htable {
    table-layout: fixed;
  }
  .c-time {
    width: 170px;
  }
  .c-app {
    width: 160px;
  }
  .c-mode {
    width: 110px;
  }
  .c-words {
    width: 76px;
  }
  .app {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .rowbtn {
    display: block;
    width: 100%;
    min-height: 0;
    padding: 0;
    background: none;
    border: none;
    box-shadow: none;
    border-radius: 4px;
    text-align: start;
    font-weight: 400;
    font-size: 14px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .rowbtn:hover {
    text-decoration: underline;
    text-decoration-color: var(--line-strong);
  }
  .more {
    display: flex;
    justify-content: center;
    margin-top: 16px;
  }
  .dtop {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-bottom: 14px;
  }
  .dtime {
    margin-inline-start: auto;
    color: var(--muted);
  }
  .dhead {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 12px;
    margin-bottom: 10px;
  }
  .detail-kv {
    margin: 16px 0 6px;
  }
  .addword {
    margin-top: 16px;
    padding-top: 14px;
    border-top: 1px solid var(--line);
  }
  .addword .label {
    margin: 0 0 2px;
  }
  .addrow {
    display: grid;
    grid-template-columns: 1fr 1fr auto;
    gap: 8px;
  }
</style>

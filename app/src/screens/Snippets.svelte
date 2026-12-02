<script lang="ts">
  import { open, save } from "@tauri-apps/plugin-dialog";
  import PageHeader from "../components/PageHeader.svelte";
  import { api } from "../lib/api";
  import { app, attempt, useRail } from "../lib/app.svelte";
  import { fmtDay } from "../lib/format";
  import { t } from "../lib/i18n.svelte";
  import { FileDown, FileUp, Pencil, Plus, TextQuote, Trash2 } from "../lib/icons";
  import type { SnippetEntry } from "../lib/types";

  let entries = $state<SnippetEntry[]>([]);
  let loaded = $state(false);
  let cue = $state("");
  let text = $state("");
  let editing = $state<number | null>(null);
  let cueInput: HTMLInputElement | undefined = $state();

  async function load() {
    const r = await attempt(() => api.getSnippets());
    if (r) entries = r.sort((a, b) => b.uses - a.uses || a.trigger.localeCompare(b.trigger));
    loaded = true;
  }
  load();

  const replaces = $derived(
    editing === null && entries.some((s) => s.trigger.toLowerCase() === cue.trim().toLowerCase()),
  );

  async function submit(e: SubmitEvent) {
    e.preventDefault();
    const c = cue.trim();
    if (!c || !text.trim()) return;
    const r = await attempt(() => api.saveSnippet(c, text), t("snippets.saved", { cue: c }));
    if (r !== undefined) {
      cue = "";
      text = "";
      editing = null;
      load();
    }
  }

  function edit(s: SnippetEntry) {
    editing = s.id;
    cue = s.trigger;
    text = s.expansion;
    cueInput?.focus();
    document.getElementById("main")?.scrollTo({ top: 0, behavior: "smooth" });
  }

  function cancelEdit() {
    editing = null;
    cue = "";
    text = "";
  }

  async function remove(s: SnippetEntry) {
    const r = await attempt(() => api.deleteSnippet(s.id), t("snippets.removed", { cue: s.trigger }));
    if (r !== undefined) {
      entries = entries.filter((x) => x.id !== s.id);
      if (editing === s.id) cancelEdit();
    }
  }

  async function importFile() {
    const path = await attempt(() => open({ multiple: false, directory: false, filters: [{ name: "JSON", extensions: ["json"] }] }));
    if (!path || typeof path !== "string") return;
    const n = await attempt(() => api.importSnippets(path));
    if (n !== undefined) {
      app.toast(t("snippets.imported", { count: n }));
      load();
    }
  }

  async function exportFile() {
    const path = await attempt(() => save({ defaultPath: "sayglyph-snippets.json", filters: [{ name: "JSON", extensions: ["json"] }] }));
    if (!path) return;
    const n = await attempt(() => api.exportSnippets(path));
    if (n !== undefined) app.toast(t("snippets.exported", { count: n }));
  }

  useRail(() => [
    { id: "add", label: t("snippets.add"), icon: Plus, primary: true, run: () => { cancelEdit(); cueInput?.focus(); } },
    { id: "import", label: t("common.import"), icon: FileUp, run: importFile },
    { id: "export", label: t("common.export"), icon: FileDown, run: exportFile, disabled: !entries.length },
  ]);
</script>

<PageHeader crumb={t("nav.snippets")} title={t("snippets.title")}>
  {#snippet sub()}
    <p>{t("snippets.lead")}</p>
  {/snippet}
  {#snippet actions()}
    <button type="button" onclick={importFile}><FileUp size={16} aria-hidden="true" />{t("common.import")}</button>
    <button type="button" onclick={exportFile} disabled={!entries.length}><FileDown size={16} aria-hidden="true" />{t("common.export")}</button>
  {/snippet}
</PageHeader>

<section class="card" aria-labelledby="sn-form">
  <div class="card-head">
    <h2 id="sn-form">{editing === null ? t("snippets.addTitle") : t("snippets.editTitle")}</h2>
    <span class="label">{t("snippets.example")}</span>
  </div>
  <form onsubmit={submit}>
    <div class="field">
      <label for="sn-cue">{t("snippets.cue")}</label>
      <input id="sn-cue" bind:this={cueInput} type="text" bind:value={cue} placeholder={t("snippets.cuePlaceholder")} autocomplete="off" />
      <p class="hint">{replaces ? t("snippets.replaces") : t("snippets.cueHint")}</p>
    </div>
    <div class="field">
      <label for="sn-text">{t("snippets.text")}</label>
      <textarea id="sn-text" bind:value={text} rows="4" placeholder={t("snippets.textPlaceholder")}></textarea>
    </div>
    <div class="actions">
      <button type="submit" class="primary" disabled={!cue.trim() || !text.trim()}>
        {editing === null ? (replaces ? t("snippets.replace") : t("snippets.add")) : t("snippets.saveChanges")}
      </button>
      {#if editing !== null}<button type="button" class="ghost" onclick={cancelEdit}>{t("common.cancel")}</button>{/if}
    </div>
  </form>
</section>

{#if loaded && entries.length === 0}
  <section class="card empty-state">
    <span class="eicon" aria-hidden="true"><TextQuote size={26} /></span>
    <h2>{t("snippets.emptyTitle")}</h2>
    <p class="muted">{t("snippets.emptyText")}</p>
  </section>
{:else if entries.length}
  <h2 class="lh">{t("snippets.listTitle")} <span class="mono muted small">{entries.length}</span></h2>
  <ul class="list">
    {#each entries as s, i (s.id)}
      <li class="snip enter" class:editing={editing === s.id} style:--i={i}>
        <div class="stop">
          <span class="chip">{s.trigger}</span>
          <span class="mono small muted meta" title={fmtDay(s.created_at)}>{t("snippets.uses", { count: s.uses })}</span>
          <button type="button" class="ghost icon" aria-label={t("snippets.editAria", { cue: s.trigger })} title={t("common.edit")} onclick={() => edit(s)}><Pencil size={16} aria-hidden="true" /></button>
          <button type="button" class="ghost icon" aria-label={t("snippets.removeAria", { cue: s.trigger })} title={t("common.delete")} onclick={() => remove(s)}><Trash2 size={16} aria-hidden="true" /></button>
        </div>
        <p class="expansion">{s.expansion}</p>
      </li>
    {/each}
  </ul>
  <p class="small muted">{t("snippets.totalUses", { count: entries.reduce((a, s) => a + s.uses, 0) })}</p>
{/if}

<style>
  .lh {
    margin: 24px 0 12px;
  }
  .list {
    list-style: none;
    margin: 0 0 12px;
    padding: 0;
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(320px, 1fr));
    gap: 12px;
  }
  .snip {
    background: var(--card);
    border-radius: 16px;
    padding: 12px 14px 14px 16px;
    box-shadow: var(--shadow-card);
    border: 1px solid transparent;
  }
  .snip.editing {
    background: var(--card-raised);
    border-color: var(--ink);
  }
  .stop {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .meta {
    flex: 1;
    min-width: 0;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .stop .chip {
    max-width: 50%;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .stop button {
    width: 30px;
    min-height: 30px;
  }
  .expansion {
    white-space: pre-wrap;
    margin: 8px 0 0;
    font-size: 13px;
    line-height: 1.55;
    color: var(--ink);
    max-height: 7.8em;
    overflow: hidden;
  }
</style>

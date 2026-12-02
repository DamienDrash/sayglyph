<script lang="ts">
  import { open, save } from "@tauri-apps/plugin-dialog";
  import PageHeader from "../components/PageHeader.svelte";
  import { api } from "../lib/api";
  import { app, attempt, useRail } from "../lib/app.svelte";
  import { fmtDay } from "../lib/format";
  import { t } from "../lib/i18n.svelte";
  import { BookA, FileDown, FileUp, Plus, Trash2 } from "../lib/icons";
  import type { DictionaryEntry } from "../lib/types";

  let entries = $state<DictionaryEntry[]>([]);
  let loaded = $state(false);
  let term = $state("");
  let heardAs = $state("");
  let filter = $state("");
  let termInput: HTMLInputElement | undefined = $state();

  async function load() {
    const r = await attempt(() => api.getDictionary());
    if (r) entries = r.sort((a, b) => a.term.localeCompare(b.term));
    loaded = true;
  }
  load();

  const shown = $derived(
    filter.trim()
      ? entries.filter((e) => `${e.term} ${e.heard_as ?? ""}`.toLowerCase().includes(filter.trim().toLowerCase()))
      : entries,
  );

  async function add(e: SubmitEvent) {
    e.preventDefault();
    const tm = term.trim();
    if (!tm) return;
    const r = await attempt(() => api.addDictionary(tm, heardAs.trim() || null), t("dictionary.added", { term: tm }));
    if (r !== undefined) {
      term = "";
      heardAs = "";
      await load();
      termInput?.focus();
    }
  }

  async function remove(d: DictionaryEntry) {
    const r = await attempt(() => api.deleteDictionary(d.id), t("dictionary.removed", { term: d.term }));
    if (r !== undefined) entries = entries.filter((x) => x.id !== d.id);
  }

  async function importFile() {
    const path = await attempt(() => open({ multiple: false, directory: false, filters: [{ name: "JSON", extensions: ["json", "txt", "csv"] }] }));
    if (!path || typeof path !== "string") return;
    const n = await attempt(() => api.importDictionary(path));
    if (n !== undefined) {
      app.toast(t("dictionary.imported", { count: n }));
      load();
    }
  }

  async function exportFile() {
    const path = await attempt(() => save({ defaultPath: "sayglyph-dictionary.json", filters: [{ name: "JSON", extensions: ["json"] }] }));
    if (!path) return;
    const n = await attempt(() => api.exportDictionary(path));
    if (n !== undefined) app.toast(t("dictionary.exported", { count: n }));
  }

  useRail(() => [
    { id: "add", label: t("dictionary.add"), icon: Plus, primary: true, run: () => termInput?.focus() },
    { id: "import", label: t("common.import"), icon: FileUp, run: importFile },
    { id: "export", label: t("common.export"), icon: FileDown, run: exportFile, disabled: !entries.length },
  ]);
</script>

<PageHeader crumb={t("nav.dictionary")} title={t("dictionary.title")}>
  {#snippet sub()}
    <p>{t("dictionary.lead")}</p>
  {/snippet}
  {#snippet actions()}
    <button type="button" onclick={importFile}><FileUp size={16} aria-hidden="true" />{t("common.import")}</button>
    <button type="button" onclick={exportFile} disabled={!entries.length}><FileDown size={16} aria-hidden="true" />{t("common.export")}</button>
  {/snippet}
</PageHeader>

<section class="card" aria-labelledby="dict-add">
  <div class="card-head">
    <h2 id="dict-add">{t("dictionary.addTitle")}</h2>
    <span class="label">{t("dictionary.example")}</span>
  </div>
  <form class="addform" onsubmit={add}>
    <div>
      <label for="d-term">{t("dictionary.term")}</label>
      <input id="d-term" bind:this={termInput} type="text" bind:value={term} placeholder={t("dictionary.termPlaceholder")} autocomplete="off" />
    </div>
    <div>
      <label for="d-heard">{t("dictionary.heardAs")} <span class="opt">({t("common.optional")})</span></label>
      <input id="d-heard" type="text" bind:value={heardAs} placeholder={t("dictionary.heardAsPlaceholder")} autocomplete="off" />
    </div>
    <button type="submit" class="primary" disabled={!term.trim()}><Plus size={16} aria-hidden="true" />{t("dictionary.add")} <kbd>⏎</kbd></button>
  </form>
  <p class="hint">{t("dictionary.how")}</p>
</section>

{#if loaded && entries.length === 0}
  <section class="card empty-state">
    <span class="eicon" aria-hidden="true"><BookA size={26} /></span>
    <h2>{t("dictionary.emptyTitle")}</h2>
    <p class="muted">{t("dictionary.emptyText")}</p>
  </section>
{:else if entries.length}
  <div class="listhead">
    <h2>{t("dictionary.listTitle")} <span class="mono muted small">{entries.length}</span></h2>
    <label class="sr-only" for="d-filter">{t("dictionary.filter")}</label>
    <input id="d-filter" data-search type="search" bind:value={filter} placeholder={t("dictionary.filter")} />
  </div>
  <div class="table-card">
    <table>
      <thead>
        <tr>
          <th scope="col">{t("dictionary.term")}</th>
          <th scope="col">{t("dictionary.heardAs")}</th>
          <th scope="col">{t("dictionary.added_on")}</th>
          <th scope="col"><span class="sr-only">{t("common.actions")}</span></th>
        </tr>
      </thead>
      <tbody>
        {#each shown as d, i (d.id)}
          <tr class="enter" style:--i={i}>
            <th scope="row">{d.term}</th>
            <td class="mono small">{#if d.heard_as}{d.heard_as} → {d.term}{:else}<span class="muted">{t("dictionary.spellingOnly")}</span>{/if}</td>
            <td class="mono small muted">{fmtDay(d.created_at)}</td>
            <td class="act">
              <button type="button" class="ghost icon" aria-label={t("dictionary.removeAria", { term: d.term })} title={t("common.delete")} onclick={() => remove(d)}>
                <Trash2 size={16} aria-hidden="true" />
              </button>
            </td>
          </tr>
        {/each}
      </tbody>
    </table>
  </div>
{/if}

<style>
  .addform {
    display: grid;
    grid-template-columns: 1fr 1fr auto;
    gap: 12px;
    align-items: end;
  }
  .opt {
    font-weight: 400;
    color: var(--muted);
  }
  .listhead {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    margin: 24px 0 12px;
  }
  .listhead h2 {
    margin: 0;
  }
  .listhead input {
    max-width: 280px;
  }
  .act {
    text-align: right;
    width: 56px;
  }
</style>

<script lang="ts">
  import { liquidSelect } from "../lib/liquid";
  import { radioGroup } from "../lib/radios";
  import Locked from "../components/Locked.svelte";
  import Modal from "../components/Modal.svelte";
  import PageHeader from "../components/PageHeader.svelte";
  import { api, type Language } from "../lib/api";
  import { app, attempt, useRail } from "../lib/app.svelte";
  import { fmtBytes, shortRev } from "../lib/format";
  import { t } from "../lib/i18n.svelte";
  import { Check, Download, Lock, RefreshCw, Server, Trash2, X } from "../lib/icons";
  import type { ModelKind, ModelSource, ModelView } from "../lib/types";

  const KINDS: ModelKind[] = ["speech", "language", "vad"];
  const SOURCES: ModelSource[] = ["huggingface", "modelscope", "custom"];

  const s = $derived(app.settings!);
  const llmLocked = $derived(app.isLocked("llm"));
  const speechLocked = $derived(app.isLocked("speech_model"));

  let removing = $state<ModelView | null>(null);
  let removeOpen = $state(false);
  // svelte-ignore state_referenced_locally
  let url = $state(app.settings?.llm.kind === "local_endpoint" ? app.settings.llm.url : "http://127.0.0.1:11434");
  // svelte-ignore state_referenced_locally
  let serverModel = $state(app.settings?.llm.kind === "local_endpoint" ? app.settings.llm.model : "");
  let serverError = $state<string | null>(null);
  let savingServer = $state(false);

  // Download source. "custom" is only saved together with a mirror address.
  const sourceLocked = $derived(app.isLocked("model_source"));
  // svelte-ignore state_referenced_locally
  let sourceChoice = $state<ModelSource>(app.settings?.model_source ?? "huggingface");
  // svelte-ignore state_referenced_locally
  let mirrorUrl = $state(app.settings?.model_mirror_url ?? "");
  let mirrorError = $state<string | null>(null);
  let savingMirror = $state(false);
  $effect(() => {
    if (sourceLocked) sourceChoice = s.model_source;
  });

  async function chooseSource(src: ModelSource) {
    sourceChoice = src;
    mirrorError = null;
    if (src === "custom" && !s.model_mirror_url) return;
    app.patch({ model_source: src });
    const e = await app.flush();
    if (!e) app.refreshModels();
  }

  async function saveMirror(e: SubmitEvent) {
    e.preventDefault();
    savingMirror = true;
    app.patch({ model_source: "custom", model_mirror_url: mirrorUrl.trim() });
    mirrorError = await app.flush();
    savingMirror = false;
    if (!mirrorError) {
      app.refreshModels();
      let host = mirrorUrl.trim();
      try {
        host = new URL(host).host;
      } catch {
        // shown as typed
      }
      app.toast(t("models.downloadSource.saved", { host }));
    }
  }

  /** Where this model's files come from with the chosen source. */
  function origin(m: ModelView): string {
    if (s.model_source === "modelscope" && m.modelscope) return `${m.modelscope.repo}@${shortRev(m.modelscope.revision)}`;
    return `${m.repo}@${shortRev(m.revision)}`;
  }

  app.refreshModels();

  let languages = $state<Language[]>([]);
  api.listLanguages().then((l) => (languages = l)).catch(() => {});
  const langName = (code: string) => languages.find((l) => l.code === code)?.name ?? code;

  /** What a speech model with a language list (Parakeet) does with the dictation language. */
  function coverage(m: ModelView): string | null {
    if (!m.languages.length || !inUse(m) || !m.available) return null;
    const language = langName(s.language);
    if (!m.language_ok) return m.stand_in ? t("models.parakeet.instead", { language, model: m.stand_in }) : t("models.parakeet.insteadNone", { language });
    if (s.language === "auto") return m.stand_in ? t("models.parakeet.auto", { model: m.stand_in }) : t("models.parakeet.autoNone");
    return null;
  }

  const byKind = (k: ModelKind) => app.models.filter((m) => m.kind === k);
  const totalInstalled = $derived(app.models.filter((m) => m.installed).reduce((a, m) => a + m.size, 0));

  function inUse(m: ModelView): boolean {
    if (m.kind === "speech") return s.speech_model === m.id;
    if (m.kind === "language") return s.llm.kind === "builtin" && s.llm.model === m.id;
    return m.installed;
  }

  function use(m: ModelView) {
    if (m.kind === "speech") app.patch({ speech_model: m.id });
    else if (m.kind === "language") app.patch({ llm: { kind: "builtin", model: m.id } });
  }

  async function download(m: ModelView) {
    app.progress = { ...app.progress, [m.id]: { done: 0, total: m.size } };
    const r = await attempt(() => api.downloadModel(m.id));
    if (r === undefined) {
      const { [m.id]: _x, ...rest } = app.progress;
      void _x;
      app.progress = rest;
    }
  }

  async function cancel(m: ModelView) {
    await attempt(() => api.cancelDownload(m.id));
  }

  function askRemove(m: ModelView) {
    removing = m;
    removeOpen = true;
  }

  async function remove() {
    if (!removing) return;
    const m = removing;
    const r = await attempt(() => api.removeModel(m.id), t("models.removed", { name: m.name }));
    removeOpen = false;
    if (r !== undefined) app.refreshModels();
  }

  function setProvider(kind: "builtin" | "local_endpoint") {
    serverError = null;
    if (kind === "builtin") {
      const lang = app.models.find((m) => m.kind === "language" && m.installed && m.recommended) ?? app.models.find((m) => m.kind === "language" && m.installed);
      app.patch({ llm: { kind: "builtin", model: lang?.id ?? "qwen3-4b" } });
    } else {
      providerLocal = true;
    }
  }
  // svelte-ignore state_referenced_locally
  let providerLocal = $state(app.settings?.llm.kind === "local_endpoint");
  $effect(() => {
    if (s.llm.kind === "local_endpoint") providerLocal = true;
  });

  async function saveServer(e: SubmitEvent) {
    e.preventDefault();
    savingServer = true;
    app.patch({ llm: { kind: "local_endpoint", url: url.trim(), model: serverModel.trim() } });
    serverError = await app.flush();
    savingServer = false;
    if (!serverError) app.toast(t("models.serverSaved"));
  }

  const pct = (id: string) => {
    const p = app.progress[id];
    return p && p.total ? Math.round((p.done / p.total) * 100) : 0;
  };

  useRail(() => [{ id: "refresh", label: t("models.refresh"), icon: RefreshCw, run: () => app.refreshModels() }]);
</script>

<PageHeader title={t("models.title")}>
  {#snippet sub()}
    <p>{t("models.lead")} · <span class="mono">{t("models.onDisk", { size: fmtBytes(totalInstalled) })}</span></p>
  {/snippet}
</PageHeader>

<section class="kind source" aria-labelledby="mk-source">
  <div class="card-head">
    <h2 id="mk-source">{t("models.downloadSource.title")}</h2>
    {#if sourceLocked}<Locked />{/if}
  </div>
  <p class="small muted">{t("models.downloadSource.text")}</p>
  <div class="segmented" use:liquidSelect use:radioGroup role="radiogroup" aria-labelledby="mk-source">
    {#each SOURCES as src (src)}
      <button type="button" role="radio" aria-checked={sourceChoice === src} disabled={sourceLocked} onclick={() => chooseSource(src)}>
        {t(`models.downloadSource.${src}`)}
      </button>
    {/each}
  </div>
  <p class="small muted" id="mk-source-text">{t(`models.downloadSource.${sourceChoice}Text`)}</p>
  {#if sourceChoice === "custom"}
    <form class="server mirror" onsubmit={saveMirror}>
      <div class="mrow">
        <div>
          <label for="mirror-url">{t("models.downloadSource.url")}</label>
          <input id="mirror-url" type="url" bind:value={mirrorUrl} placeholder="https://models.example.com/hf" disabled={sourceLocked} aria-invalid={mirrorError ? "true" : undefined} aria-describedby={mirrorError ? "mirror-err" : "mk-source-text"} />
        </div>
        <button type="submit" class="primary" disabled={sourceLocked || savingMirror || !mirrorUrl.trim()}>{t("common.save")}</button>
      </div>
      {#if mirrorError}<p class="error small" id="mirror-err" role="alert">{mirrorError}</p>{/if}
    </form>
  {/if}
</section>

{#each KINDS as k (k)}
  <section class="kind" aria-labelledby="mk-{k}">
    <div class="khead">
      <h2 id="mk-{k}">{t(`models.kind.${k}.title`)}</h2>
      <p class="small muted">{t(`models.kind.${k}.text`)}</p>
    </div>
    <div class="grid">
      {#each byKind(k) as m (m.id)}
        {@const active = inUse(m) && m.installed}
        {@const busy = m.downloading || app.progress[m.id] !== undefined}
        <article class="model card" class:active class:blocked={!m.allowed}>
          <header class="mtop">
            <span class="tags">
              {#if active}<span class="badge done">{t("models.inUse")}</span>{:else if m.installed}<span class="badge done">{t("models.installed")}</span>{:else}<span class="badge">{t("models.notInstalled")}</span>{/if}
              {#if m.recommended}<span class="chip">{t("models.recommended")}</span>{/if}
            </span>
            <h3>{m.name}</h3>
          </header>
          <p class="small desc">{m.description}</p>
          <dl class="kv">
            <dt>{t("models.size")}</dt>
            <dd>{fmtBytes(m.size)}</dd>
            <dt>{t("models.licence")}</dt>
            <dd>{m.license}</dd>
            <dt>{t("models.source")}</dt>
            <dd title="{origin(m)} · sha256 {m.sha256}">{origin(m)}</dd>
            {#if m.languages.length}
              <dt>{t("models.languages")}</dt>
              <dd title={m.languages.join(", ")}>{t("models.languagesCount", { count: m.languages.length })}</dd>
            {/if}
          </dl>
          {#if m.languages.length}
            {@const note = coverage(m)}
            {#if note}<p class="small note" class:warn={!m.language_ok} role={m.language_ok ? undefined : "status"}>{note}</p>{/if}
            <p class="small muted note">{t("models.parakeet.dictionary")}</p>
          {/if}
          {#if !m.available}<p class="small note warn">{t("models.unavailable")}</p>{/if}
          {#if busy}
            <div class="dl" aria-live="polite">
              <div class="meter" role="progressbar" aria-label={t("models.downloading", { name: m.name })} aria-valuemin={0} aria-valuemax={100} aria-valuenow={pct(m.id)}>
                <span style:width={`${pct(m.id)}%`}></span>
              </div>
              <div class="dlrow">
                <span class="mono small">{pct(m.id)} % · {fmtBytes(app.progress[m.id]?.done ?? 0)} / {fmtBytes(m.size)}</span>
                <button type="button" class="ghost" onclick={() => cancel(m)}><X size={14} aria-hidden="true" />{t("common.cancel")}</button>
              </div>
            </div>
          {:else if !m.allowed}
            <p class="locked notallowed"><Lock size={13} aria-hidden="true" />{t("models.notAllowed")}</p>
          {:else}
            <div class="actions mact">
              {#if m.installed}
                {#if m.kind !== "vad" && !active}
                  <button type="button" class="primary" onclick={() => use(m)} disabled={!m.available || (m.kind === "speech" && speechLocked) || (m.kind === "language" && llmLocked)}>
                    <Check size={16} aria-hidden="true" />{t("models.use")}
                  </button>
                {/if}
                <button type="button" class="ghost" onclick={() => askRemove(m)} disabled={active && m.kind !== "vad"} title={active && m.kind !== "vad" ? t("models.inUseCannotRemove") : undefined}>
                  <Trash2 size={16} aria-hidden="true" />{t("models.remove")}
                </button>
              {:else if !m.on_source}
                <p class="small note warn">{t("models.downloadSource.notOnSource", { source: t(`models.downloadSource.${s.model_source}`) })}</p>
              {:else}
                <button type="button" onclick={() => download(m)}><Download size={16} aria-hidden="true" />{t("models.download")} <span class="mono small muted">{fmtBytes(m.size)}</span></button>
              {/if}
            </div>
          {/if}
        </article>
      {/each}
    </div>

    {#if k === "language"}
      <div class="card provider">
        <div class="card-head">
          <h3 id="mk-provider">{t("models.provider.title")}</h3>
          {#if llmLocked}<Locked />{/if}
        </div>
        <div class="segmented" use:liquidSelect use:radioGroup role="radiogroup" aria-labelledby="mk-provider">
          <button type="button" role="radio" aria-checked={!providerLocal} disabled={llmLocked} onclick={() => { providerLocal = false; setProvider("builtin"); }}>
            {t("models.provider.builtin")}
          </button>
          <button type="button" role="radio" aria-checked={providerLocal} disabled={llmLocked} onclick={() => setProvider("local_endpoint")}>
            <Server size={14} aria-hidden="true" />{t("models.provider.local")}
          </button>
        </div>
        {#if providerLocal}
          <form class="server" onsubmit={saveServer}>
            <p class="small muted">{t("models.provider.localText")}</p>
            <div class="srow">
              <div>
                <label for="srv-url">{t("models.provider.url")}</label>
                <input id="srv-url" type="url" bind:value={url} placeholder="http://127.0.0.1:11434" disabled={llmLocked} aria-invalid={serverError ? "true" : undefined} aria-describedby={serverError ? "srv-err" : undefined} />
              </div>
              <div>
                <label for="srv-model">{t("models.provider.model")}</label>
                <input id="srv-model" type="text" bind:value={serverModel} placeholder="qwen3:4b" disabled={llmLocked} />
              </div>
              <button type="submit" class="primary" disabled={llmLocked || savingServer || !url.trim() || !serverModel.trim()}>{t("common.save")}</button>
            </div>
            {#if serverError}<p class="error small" id="srv-err" role="alert">{serverError}</p>{/if}
          </form>
        {:else}
          <p class="small muted">{t("models.provider.builtinText")}</p>
        {/if}
      </div>
    {/if}
  </section>
{/each}

<p class="small muted foot">{t("models.footer")}</p>

<Modal bind:open={removeOpen} title={t("models.removeTitle")}>
  {#if removing}<p>{t("models.removeText", { name: removing.name, size: fmtBytes(removing.size) })}</p>{/if}
  {#snippet footer()}
    <button type="button" onclick={() => (removeOpen = false)}>{t("common.cancel")} <kbd>esc</kbd></button>
    <button type="button" class="primary" onclick={remove}>{t("models.remove")}</button>
  {/snippet}
</Modal>

<style>
  .kind {
    margin-bottom: var(--sp-12);
  }
  .khead h2 {
    margin: 0;
  }
  .khead p {
    margin: 2px 0 8px;
  }
  /* Models are rows of a list, separated by hairlines; the one in use is
     marked by a short accent line at its start. */
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(300px, 1fr));
    gap: 0 32px;
  }
  .model {
    margin: 0;
    padding: 16px 0 18px;
    display: flex;
    flex-direction: column;
    border-top: 1px solid var(--line);
  }
  .model.active {
    border-top-color: var(--accent);
    box-shadow: inset 0 1px 0 var(--accent);
  }
  .model.blocked {
    background-image: repeating-linear-gradient(45deg, var(--line) 0 1px, transparent 1px 7px);
  }
  .mtop {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .mtop h3 {
    margin: 0;
    font-size: 15px;
    font-weight: 500;
  }
  .tags {
    display: flex;
    align-items: center;
    gap: 10px;
    flex-wrap: wrap;
  }
  .desc {
    color: var(--text-2);
    margin: 4px 0 8px;
  }
  .kv {
    margin-bottom: 14px;
    font-size: 12.5px;
  }
  .model :global(dl.kv dt),
  .model :global(dl.kv dd) {
    padding-block: 3px;
    border: 0;
  }
  .model :global(dl.kv dt) {
    color: var(--text-3);
  }
  .kv dd {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--text-2);
  }
  .note {
    margin: 0 0 10px;
    color: var(--text-2);
  }
  .note.warn {
    color: var(--accent-ink);
  }
  .mact,
  .dl,
  .notallowed {
    margin-top: auto;
  }
  .notallowed {
    margin-bottom: 0;
  }
  .dlrow {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-top: 8px;
  }
  .provider {
    margin: 24px 0 0;
    padding-top: 16px;
    border-top: 1px solid var(--line);
  }
  .provider h3 {
    margin: 0 0 10px;
  }
  .server {
    margin-top: 14px;
  }
  .source .card-head {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .source .card-head h2 {
    margin: 0;
  }
  .source .segmented {
    margin: 10px 0 0;
  }
  #mk-source-text {
    margin: 8px 0 0;
  }
  .mrow {
    display: grid;
    grid-template-columns: 1fr auto;
    gap: 12px;
    align-items: end;
    max-width: 640px;
  }
  .mirror .error {
    margin: 12px 0 0;
  }
  .srow {
    display: grid;
    grid-template-columns: 1.4fr 1fr auto;
    gap: 12px;
    align-items: end;
  }
  .server .error {
    margin: 12px 0 0;
  }
  .foot {
    max-width: 72ch;
    color: var(--text-3);
  }
</style>

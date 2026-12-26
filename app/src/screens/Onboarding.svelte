<script lang="ts">
  import { onMount, tick } from "svelte";
  import { listen } from "@tauri-apps/api/event";
  import Keys from "../components/Keys.svelte";
  import Success from "../components/Success.svelte";
  import { api, type PermissionKind } from "../lib/api";
  import { app, attempt } from "../lib/app.svelte";
  import { fmtBytes, fmtMs } from "../lib/format";
  import { LOCALES, t } from "../lib/i18n.svelte";
  import { Check, Download, Mic } from "../lib/icons";
  import { liquidSelect } from "../lib/liquid";
  import { radioGroup } from "../lib/radios";
  import { PERMISSION_ORDER, type Done, type ModelKind, type ModelSource, type ModelView } from "../lib/types";

  type Step = "welcome" | "permissions" | "models" | "try" | "done";
  // Only what this platform asks for; Linux with X11 asks for nothing, so
  // the step is left out there.
  const PERMS: PermissionKind[] = $derived(PERMISSION_ORDER.filter((k) => app.info?.permissions[k] !== undefined));
  const STEPS: Step[] = $derived(
    app.info && PERMS.length === 0 ? ["welcome", "models", "try", "done"] : ["welcome", "permissions", "models", "try", "done"],
  );
  const NEEDED: ModelKind[] = ["speech", "language", "vad"];

  let step = $state<Step>("welcome");
  let tried = $state<Done | null>(null);
  let skipCleanup = $state(false);
  let finishing = $state(false);
  let sheet: HTMLElement | undefined = $state();

  const idx = $derived(STEPS.indexOf(step));
  const sc = $derived(app.view?.shortcut);
  const perms = $derived(app.info?.permissions);
  const allGranted = $derived(!!perms && PERMS.every((k) => perms[k] === "granted"));

  /** The recommended model per kind (the selected one, if it is of that kind). */
  const recommended = $derived(
    NEEDED.map((k) => {
      const list = app.models.filter((m) => m.kind === k && m.allowed);
      return list.find((m) => m.recommended) ?? list[0];
    }).filter((m): m is ModelView => !!m),
  );
  const ready = (k: ModelKind) => app.models.some((m) => m.kind === k && m.installed);
  const modelsDone = $derived(ready("speech") && ready("vad") && (skipCleanup || ready("language")));
  const anyDownloading = $derived(Object.keys(app.progress).length > 0);

  onMount(() => {
    app.refreshInfo();
    app.refreshModels();
    // Permissions are granted in System Settings: poll every 1.5 s.
    const poll = setInterval(() => app.refreshInfo(), 1500);
    const un = listen<Done>("done", (e) => {
      if (step === "try") tried = e.payload;
    });
    return () => {
      clearInterval(poll);
      un.then((f) => f());
    };
  });

  async function go(next: Step) {
    step = next;
    await tick();
    sheet?.querySelector<HTMLElement>("h1")?.focus();
  }

  // Hugging Face is usually not reachable from mainland China: the source
  // can be switched here (the organisation's mirror only in Models).
  const QUICK_SOURCES: ModelSource[] = ["huggingface", "modelscope"];
  const source = $derived(app.settings?.model_source ?? "huggingface");
  const sourceLocked = $derived(app.isLocked("model_source"));
  const sourceHost = $derived.by(() => {
    if (source === "modelscope") return "modelscope.cn";
    if (source === "custom") {
      try {
        return new URL(app.settings?.model_mirror_url ?? "").host;
      } catch {
        return "";
      }
    }
    return "huggingface.co";
  });

  async function chooseSource(src: ModelSource) {
    app.patch({ model_source: src });
    if (!(await app.flush())) app.refreshModels();
  }

  // The recommended speech model depends on the languages in use.
  async function chooseLanguage(code: string) {
    app.patch({ ui_language: code });
    if (!(await app.flush())) app.refreshModels();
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

  async function downloadAll() {
    for (const m of recommended) {
      if (m.installed || app.progress[m.id] || !m.on_source) continue;
      if (m.kind === "language" && skipCleanup) continue;
      await download(m);
    }
  }

  function modelsNext() {
    const s = app.settings;
    if (!s) return;
    const speech = recommended.find((m) => m.kind === "speech");
    const lang = recommended.find((m) => m.kind === "language");
    const patch: Partial<typeof s> = {};
    if (speech?.installed && !app.models.find((m) => m.id === s.speech_model)?.installed) patch.speech_model = speech.id;
    if (skipCleanup && !ready("language")) patch.cleanup = "light";
    else if (lang?.installed && s.llm.kind === "builtin" && !app.models.find((m) => m.id === (s.llm.kind === "builtin" ? s.llm.model : ""))?.installed)
      patch.llm = { kind: "builtin", model: lang.id };
    if (Object.keys(patch).length) app.patch(patch);
    go("try");
  }

  async function finish() {
    finishing = true;
    app.patch({ onboarding_done: true });
    const err = await app.flush();
    finishing = false;
    if (!err) {
      app.go("home");
    }
  }

  const pct = (id: string) => {
    const p = app.progress[id];
    return p && p.total ? Math.round((p.done / p.total) * 100) : 0;
  };
</script>

<svelte:window
  onkeydown={(e) => {
    if (e.key === "Enter" && step === "welcome" && !(e.target instanceof HTMLInputElement || e.target instanceof HTMLTextAreaElement || e.target instanceof HTMLButtonElement)) {
      e.preventDefault();
      go(STEPS[1]);
    }
  }}
/>

<main class="onboarding">
  <div class="sheet" bind:this={sheet}>
    <div class="head">
      <img src="/logo.svg" alt="Sayglyph" width="28" height="28" />
      <!-- Step indicator: a dot per step; the current one stretches into an accent bar. -->
      <ol class="steps" aria-label={t("onboarding.stepsLabel")} style:--active={idx}>
        {#each STEPS as s, i (s)}
          <li class:current={s === step} class:past={i < idx} aria-current={s === step ? "step" : undefined}>
            <span class="sl">{t(`onboarding.steps.${s}`)}</span>
          </li>
        {/each}
      </ol>
    </div>

    {#key step}
      <div class="stage">
        {#if step === "welcome"}
          <h1 tabindex="-1">{t("onboarding.welcome.title")}</h1>
          <p class="lead">{t("onboarding.welcome.lead")}</p>
          <ul class="promise">
            {#each ["local", "fast", "yours"] as k (k)}
              <li><strong>{t(`onboarding.welcome.${k}.title`)}</strong> {t(`onboarding.welcome.${k}.text`)}</li>
            {/each}
          </ul>
          <div class="langrow">
            <span class="label" id="ob-lang">{t("settings.language.ui")}</span>
            <select aria-labelledby="ob-lang" value={app.settings?.ui_language ?? "system"} onchange={(e) => chooseLanguage((e.currentTarget as HTMLSelectElement).value)}>
              <option value="system">{t("settings.language.system")}</option>
              {#each LOCALES as l (l.code)}<option value={l.code} lang={l.code} dir={l.dir}>{l.name}</option>{/each}
            </select>
          </div>
          <div class="actions spaced">
            <button class="primary" type="button" onclick={() => go(STEPS[1])}>{t("onboarding.start")} <kbd>⏎</kbd></button>
          </div>
        {:else if step === "permissions"}
          <h1 tabindex="-1">{t("onboarding.permissions.title")}</h1>
          <p class="lead">{t("onboarding.permissions.lead")}</p>
          <ul class="rows">
            {#each PERMS as k (k)}
              {@const st = perms?.[k] ?? "undetermined"}
              <li class="prow" class:ok={st === "granted"}>
                <span class="pstate" aria-hidden="true">{#if st === "granted"}<Check size={16} />{:else}<span class="pd"></span>{/if}</span>
                <span class="ptext">
                  <strong>{t(`permission.${k}.name`)}</strong>
                  <span class="small">{t(`permission.${k}.why`)}</span>
                </span>
                {#if st === "granted"}
                  <span class="badge done">{t("permissionState.granted")}</span>
                {:else}
                  <button type="button" class:primary={st === "undetermined"} onclick={() => attempt(() => api.openPermission(k))}>
                    {st === "undetermined" ? t("settings.permissions.grant") : t("settings.permissions.openSettings")}
                  </button>
                {/if}
              </li>
            {/each}
          </ul>
          <p class="small hint-g">{t("onboarding.permissions.hint")}</p>
          <div class="actions spaced">
            <button class="primary" type="button" onclick={() => go("models")} disabled={!allGranted}>{t("onboarding.next")}</button>
            <button class="ghost" type="button" onclick={() => go("models")}>{t("onboarding.later")}</button>
            <span class="small live" role="status">{allGranted ? t("onboarding.permissions.allSet") : t("onboarding.permissions.waiting")}</span>
          </div>
        {:else if step === "models"}
          <h1 tabindex="-1">{t("onboarding.models.title")}</h1>
          <p class="lead">{t("onboarding.models.lead")}</p>
          <ul class="rows">
            {#each recommended as m (m.id)}
              {@const busy = app.progress[m.id] !== undefined}
              {@const skipped = m.kind === "language" && skipCleanup && !m.installed}
              <li class="prow" class:ok={m.installed} class:skipped>
                <span class="pstate" aria-hidden="true">{#if m.installed}<Check size={16} />{:else if busy}<span class="spin"></span>{:else}<span class="pd"></span>{/if}</span>
                <span class="ptext">
                  <strong>{t(`models.kind.${m.kind}.short`)} · {m.name}</strong>
                  <span class="small muted">{fmtBytes(m.size)} · {m.license}</span>
                  {#if busy}
                    <span class="meter ob-meter" role="progressbar" aria-label={t("models.downloading", { name: m.name })} aria-valuemin={0} aria-valuemax={100} aria-valuenow={pct(m.id)}><span style:width={`${pct(m.id)}%`}></span></span>
                  {/if}
                </span>
                {#if m.installed}
                  <span class="badge done">{t("models.installed")}</span>
                {:else if busy}
                  <span class="small num">{pct(m.id)} %</span>
                {:else if !skipped && m.on_source}
                  <button type="button" onclick={() => download(m)}><Download size={14} aria-hidden="true" />{t("models.download")}</button>
                {/if}
              </li>
            {/each}
          </ul>
          {#if source !== "custom"}
            <div class="obsource">
              <span class="small" id="ob-source">{t("onboarding.models.source")}</span>
              <div class="segmented" use:liquidSelect use:radioGroup role="radiogroup" aria-labelledby="ob-source">
                {#each QUICK_SOURCES as src (src)}
                  <button type="button" role="radio" aria-checked={source === src} disabled={sourceLocked || anyDownloading} onclick={() => chooseSource(src)}>
                    {t(`models.downloadSource.${src}`)}
                  </button>
                {/each}
              </div>
            </div>
            <p class="small muted obsource-text">{t(`models.downloadSource.${source}Text`)}</p>
          {/if}
          <label class="check skip">
            <input type="checkbox" bind:checked={skipCleanup} />
            <span>{t("onboarding.models.skipCleanup")}</span>
          </label>
          <div class="actions spaced">
            {#if modelsDone}
              <button class="primary" type="button" onclick={modelsNext}>{t("onboarding.next")}</button>
            {:else}
              <button class="primary" type="button" onclick={downloadAll} disabled={anyDownloading}>
                {#if anyDownloading}<span class="spin" aria-hidden="true"></span>{t("onboarding.models.downloading")}{:else}<Download size={16} aria-hidden="true" />{t("onboarding.models.downloadAll")}{/if}
              </button>
            {/if}
            <span class="small hint-g">{t("onboarding.models.note", { host: sourceHost })}</span>
          </div>
        {:else if step === "try"}
          <h1 tabindex="-1">{t("onboarding.try.title")}</h1>
          <p class="lead">{t("onboarding.try.lead")}</p>
          <label class="sr-only" for="ob-try">{t("onboarding.try.field")}</label>
          <textarea id="ob-try" rows="4" placeholder={t("onboarding.try.placeholder")}></textarea>
          <div class="tryhint">
            <span>{#if sc}<Keys caps={sc.caps} />{/if} <span class="small">{t("onboarding.try.hold")}</span></span>
            <span class="small">{t("home.or")}</span>
            <button type="button" onclick={() => attempt(() => api.toggleDictation("dictate"))}>
              <Mic size={16} aria-hidden="true" />{app.phase.phase === "recording" ? t("home.stop") : t("home.handsFree")}
            </button>
            {#if app.phase.phase === "recording"}<span class="small live">{t("phase.listening")}…</span>{:else if app.phase.phase === "processing"}<span class="small live"><span class="spin" aria-hidden="true"></span> {t("phase.transcribing")}</span>{/if}
          </div>
          {#if tried}
            <div class="result" aria-live="polite">
              <p class="label">{t("onboarding.try.heard")}</p>
              <p class="prose-box">{tried.text}</p>
              <p class="small muted">{t("home.wordsCount", { count: tried.words })} · {t("history.stt")} {fmtMs(tried.stt_ms)} · {t("history.llm")} {tried.llm_ms ? fmtMs(tried.llm_ms) : t("history.noLlm")}</p>
            </div>
          {/if}
          <div class="actions spaced">
            <button class="primary" type="button" onclick={() => go("done")}>{tried ? t("onboarding.next") : t("onboarding.try.skip")}</button>
          </div>
        {:else}
          <h1 tabindex="-1" class="sr-only">{t("onboarding.done.title")}</h1>
          <Success title={t("onboarding.done.title")} text={t("onboarding.done.text")} />
          <ul class="summary">
            {#if sc}
              <li><Keys caps={sc.caps} /> <span>{t("home.howDictate")}</span></li>
              <li><Keys caps={sc.caps} twice /> <span>{t("home.howHandsFree")}</span></li>
              <li><Keys caps={sc.command_caps} /> <span>{t("home.howCommand")}</span></li>
            {/if}
          </ul>
          <div class="actions spaced center">
            <button class="primary wide" type="button" onclick={finish} disabled={finishing}>{t("onboarding.done.open")}</button>
          </div>
        {/if}
      </div>
    {/key}
  </div>
</main>

<style>
  /* Plain window, content centred: no glass, no card. */
  .onboarding {
    height: 100vh;
    overflow-y: auto;
    padding: 40px clamp(24px, 6vw, 72px);
    display: grid;
    align-content: center;
    background: var(--bg);
  }
  .sheet {
    width: 100%;
    max-width: 640px;
    margin: 0 auto;
  }
  .stage {
    animation: stage-in 220ms ease both;
  }
  @keyframes stage-in {
    from {
      opacity: 0;
      transform: translateY(4px);
    }
  }
  .head {
    display: flex;
    align-items: center;
    gap: 18px;
    margin-bottom: 40px;
  }
  .head img {
    display: block;
    flex: none;
    border-radius: 7px;
  }
  .steps {
    display: flex;
    flex-wrap: wrap;
    gap: 8px 18px;
    list-style: none;
    padding: 0;
    margin: 0;
    font-size: 12px;
    color: var(--text-3);
  }
  .steps li {
    display: flex;
    align-items: center;
    gap: 7px;
    white-space: nowrap;
  }
  .steps li::before {
    content: "";
    width: 5px;
    height: 5px;
    border-radius: 3px;
    background: currentColor;
    opacity: 0.6;
    transition:
      width var(--t-slow) var(--ease-out),
      background-color var(--t-base) ease;
  }
  .steps li.past {
    color: var(--text-2);
  }
  .steps li.past::before {
    background: var(--ok);
    opacity: 1;
  }
  .steps li.current {
    color: var(--text);
    font-weight: 500;
  }
  .steps li.current::before {
    width: 14px;
    background: var(--accent);
    opacity: 1;
  }
  .lead {
    color: var(--text-2);
    margin: 6px 0 24px;
    max-width: 60ch;
  }
  .promise {
    margin: 0 0 24px;
    padding: 0;
    list-style: none;
  }
  .promise li {
    padding: 12px 0;
    border-bottom: 1px solid var(--line);
    color: var(--text-2);
  }
  .promise li:last-child {
    border-bottom: none;
  }
  .promise strong {
    color: var(--text);
    font-weight: 500;
  }
  .langrow {
    display: flex;
    align-items: center;
    gap: 14px;
  }
  .langrow .label {
    flex: none;
  }
  .langrow select {
    max-width: 280px;
  }
  .rows {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .prow {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 14px 0;
    border-bottom: 1px solid var(--line);
  }
  .prow:last-child {
    border-bottom: none;
  }
  .prow.skipped {
    opacity: 0.55;
  }
  .pstate {
    display: grid;
    place-items: center;
    width: 22px;
    height: 22px;
    flex: none;
    color: var(--ok-ink);
  }
  .pd {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    box-shadow: inset 0 0 0 1.25px var(--text-3);
  }
  .ptext {
    display: flex;
    flex-direction: column;
    flex: 1;
    min-width: 0;
    gap: 2px;
  }
  .ptext strong {
    font-weight: 500;
  }
  .ptext .small {
    color: var(--text-2);
  }
  .ob-meter {
    margin-top: 6px;
  }
  .obsource {
    display: flex;
    align-items: center;
    gap: 12px;
    flex-wrap: wrap;
    margin-top: 14px;
  }
  .obsource-text {
    margin: 6px 0 0;
  }
  .hint-g {
    color: var(--text-2);
  }
  .spaced {
    margin-top: 28px;
  }
  .live {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    color: var(--text-2);
  }
  .skip {
    margin-top: 14px;
  }
  .tryhint {
    display: flex;
    align-items: center;
    gap: 12px;
    margin-top: 14px;
    flex-wrap: wrap;
    color: var(--text-2);
  }
  .result {
    margin-top: 24px;
    padding-top: 16px;
    border-top: 1px solid var(--line);
  }
  .result .label {
    margin: 0 0 6px;
  }
  .summary {
    list-style: none;
    margin: 18px auto 0;
    padding: 0;
    max-width: 420px;
  }
  .summary li {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 10px 0;
    border-bottom: 1px solid var(--line);
  }
  .summary li:last-child {
    border-bottom: none;
  }
  .summary li span {
    margin-inline-start: 10px;
    color: var(--text-2);
  }
  .center {
    justify-content: center;
  }
  .wide {
    min-width: 240px;
  }
  @media (max-width: 760px) {
    .sl {
      display: none;
    }
    .steps li.current .sl {
      display: inline;
    }
  }
</style>

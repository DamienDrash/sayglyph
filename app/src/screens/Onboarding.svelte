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
  import type { Done, ModelKind, ModelView } from "../lib/types";

  type Step = "welcome" | "permissions" | "models" | "try" | "done";
  const STEPS: Step[] = ["welcome", "permissions", "models", "try", "done"];
  const PERMS: PermissionKind[] = ["microphone", "input_monitoring", "accessibility"];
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
      if (m.installed || app.progress[m.id]) continue;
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
      go("permissions");
    }
  }}
/>

<main class="onboarding">
  <div class="sheet smoke on-glass" bind:this={sheet}>
    <div class="head">
      <img src="/logo.svg" alt="Sayglyph" width="56" height="56" />
      <!-- Step indicator: a glass bar with a spotlight on the current step (R3). -->
      <ol class="steps" aria-label={t("onboarding.stepsLabel")} style:--active={idx}>
        {#each STEPS as s, i (s)}
          <li class:current={s === step} class:past={i < idx} aria-current={s === step ? "step" : undefined}>
            <span class="mono n">{#if i < idx}<Check size={11} aria-hidden="true" />{:else}{i + 1}{/if}</span><span class="sl">{t(`onboarding.steps.${s}`)}</span>
          </li>
        {/each}
      </ol>
    </div>

    {#key step}
      <div class="stage">
        {#if step === "welcome"}
          <h1 tabindex="-1">{t("onboarding.welcome.title")}<span class="cursor"></span></h1>
          <p class="lead">{t("onboarding.welcome.lead")}</p>
          <ul class="promise">
            {#each ["local", "fast", "yours"] as k (k)}
              <li><strong>{t(`onboarding.welcome.${k}.title`)}</strong> {t(`onboarding.welcome.${k}.text`)}</li>
            {/each}
          </ul>
          <div class="langrow">
            <span class="label" id="ob-lang">{t("settings.language.ui")}</span>
            <select aria-labelledby="ob-lang" value={app.settings?.ui_language ?? "system"} onchange={(e) => app.patch({ ui_language: (e.currentTarget as HTMLSelectElement).value })}>
              <option value="system">{t("settings.language.system")}</option>
              {#each LOCALES as l (l.code)}<option value={l.code} lang={l.code} dir={l.dir}>{l.name}</option>{/each}
            </select>
          </div>
          <div class="actions spaced">
            <button class="primary" type="button" onclick={() => go("permissions")}>{t("onboarding.start")} <kbd>⏎</kbd></button>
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
                  <span class="small mono">{fmtBytes(m.size)} · {m.license}</span>
                  {#if busy}
                    <span class="meter ob-meter" role="progressbar" aria-label={t("models.downloading", { name: m.name })} aria-valuemin={0} aria-valuemax={100} aria-valuenow={pct(m.id)}><span style:width={`${pct(m.id)}%`}></span></span>
                  {/if}
                </span>
                {#if m.installed}
                  <span class="badge done">{t("models.installed")}</span>
                {:else if busy}
                  <span class="mono small">{pct(m.id)} %</span>
                {:else if !skipped}
                  <button type="button" onclick={() => download(m)}><Download size={14} aria-hidden="true" />{t("models.download")}</button>
                {/if}
              </li>
            {/each}
          </ul>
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
            <span class="small hint-g">{t("onboarding.models.note")}</span>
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
              <p class="mono small muted">{t("home.wordsCount", { count: tried.words })} · {t("history.stt")} {fmtMs(tried.stt_ms)} · {t("history.llm")} {tried.llm_ms ? fmtMs(tried.llm_ms) : t("history.noLlm")}</p>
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
  /* Glass card over the space backdrop (DESIGN-LANGUAGE §10). */
  .onboarding {
    height: 100vh;
    overflow-y: auto;
    padding: 48px 24px 80px;
    background:
      radial-gradient(900px 520px at 20% -10%, rgba(50, 90, 149, 0.55), transparent 70%),
      radial-gradient(700px 480px at 110% 110%, rgba(38, 75, 61, 0.45), transparent 70%),
      var(--space);
  }
  .sheet {
    max-width: 780px;
    margin: 0 auto;
    padding: 28px 32px 32px;
    border-radius: var(--r-glass);
    animation: sheet-in var(--t-slow) var(--ease-out) both;
  }
  @keyframes sheet-in {
    from {
      opacity: 0;
      transform: translateY(10px);
      filter: blur(6px);
    }
  }
  .stage {
    animation: stage-in 260ms var(--ease-in-out) both;
  }
  @keyframes stage-in {
    from {
      opacity: 0;
      filter: blur(6px);
      transform: translateY(6px);
    }
  }
  .head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    margin-bottom: 28px;
  }
  .head img {
    width: 56px;
    height: 56px;
    display: block;
    flex: none;
  }
  .steps {
    position: relative;
    display: grid;
    grid-template-columns: repeat(5, 1fr);
    list-style: none;
    padding: 4px;
    margin: 0;
    font-size: 12px;
    color: var(--glass-muted);
    border-radius: 999px;
    background: rgba(255, 255, 255, 0.06);
    border: 1px solid var(--glass-rim);
    flex: 1;
    max-width: 600px;
  }
  /* Spotlight: light cone (::before) and mint strip (::after) slide together. */
  .steps::before,
  .steps::after {
    content: "";
    position: absolute;
    pointer-events: none;
    transition: inset-inline-start var(--t-slow) var(--ease-out);
  }
  .steps::before {
    top: 0;
    bottom: 0;
    inset-inline-start: calc(4px + var(--active) * (100% - 8px) / 5);
    width: calc((100% - 8px) / 5);
    background: linear-gradient(180deg, rgba(156, 252, 222, 0.3), transparent 75%);
  }
  .steps::after {
    top: -1px;
    height: 3px;
    width: calc((100% - 8px) / 5 * 0.56);
    inset-inline-start: calc(4px + var(--active) * (100% - 8px) / 5 + (100% - 8px) / 5 * 0.22);
    border-radius: 0 0 3px 3px;
    background: var(--glow);
    box-shadow: 0 0 12px var(--glow);
  }
  .steps li {
    position: relative;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    padding: 8px 6px;
    white-space: nowrap;
    min-width: 0;
  }
  .sl {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .steps li.current {
    color: var(--glass-text);
    font-weight: 600;
  }
  .n {
    display: inline-grid;
    place-items: center;
    width: 20px;
    height: 20px;
    border-radius: 999px;
    border: 1px solid var(--glass-rim);
    font-size: 11px;
    flex: none;
  }
  .steps li.current .n {
    background: var(--glow);
    border-color: var(--glow);
    color: var(--pill-ink);
  }
  .steps li.past .n {
    color: var(--glow);
    border-color: rgba(156, 252, 222, 0.5);
  }
  h1 {
    font-size: 34px;
  }
  .lead {
    font-size: 15px;
    color: var(--glass-text);
    margin-bottom: 22px;
    max-width: 62ch;
  }
  .promise {
    margin: 0 0 22px;
    padding-inline-start: 20px;
  }
  .promise li {
    margin-bottom: 8px;
  }
  .langrow {
    display: flex;
    align-items: center;
    gap: 14px;
  }
  .rows {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .prow {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 12px 14px;
    border-radius: 18px;
    background: rgba(255, 255, 255, 0.05);
    border: 1px solid var(--glass-rim);
    transition: background var(--t-base) var(--ease-out);
  }
  .prow.ok {
    background: rgba(48, 168, 96, 0.12);
  }
  .prow.skipped {
    opacity: 0.55;
  }
  .pstate {
    display: grid;
    place-items: center;
    width: 32px;
    height: 32px;
    border-radius: 12px;
    background: rgba(255, 255, 255, 0.08);
    flex: none;
  }
  .prow.ok .pstate {
    background: var(--success);
    color: #101414;
  }
  .pd {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    border: 1.5px solid var(--glass-muted);
  }
  .ptext {
    display: flex;
    flex-direction: column;
    flex: 1;
    min-width: 0;
    gap: 2px;
  }
  .ob-meter {
    margin-top: 6px;
    background: rgba(255, 255, 255, 0.1);
  }
  .ob-meter > span {
    background: var(--glow);
    box-shadow: 0 0 8px var(--glow);
  }
  .hint-g {
    color: var(--glass-muted);
  }
  .spaced {
    margin-top: 22px;
  }
  .live {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    color: var(--glass-muted);
  }
  .skip {
    margin-top: 14px;
  }
  .tryhint {
    display: flex;
    align-items: center;
    gap: 12px;
    margin-top: 12px;
    flex-wrap: wrap;
  }
  .on-glass :global(kbd.key) {
    background: rgba(255, 255, 255, 0.1);
    color: var(--glass-text);
    border-color: var(--glass-rim);
    box-shadow: 0 1px 0 var(--glass-rim);
  }
  .result {
    margin-top: 16px;
  }
  .result .label {
    margin: 0 0 6px;
  }
  .result .prose-box {
    background: rgba(255, 255, 255, 0.08);
    border-color: var(--glass-rim);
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
    padding: 8px 0;
    border-bottom: 1px dotted var(--glass-rim);
  }
  .summary li span {
    margin-inline-start: 10px;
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
  }
</style>

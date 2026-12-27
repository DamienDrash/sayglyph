<script lang="ts">
  import { liquidSelect } from "../lib/liquid";
  import { radioGroup } from "../lib/radios";
  import { listen } from "@tauri-apps/api/event";
  import { onMount, tick } from "svelte";
  import Keys from "../components/Keys.svelte";
  import Locked from "../components/Locked.svelte";
  import Modal from "../components/Modal.svelte";
  import PageHeader from "../components/PageHeader.svelte";
  import Toggle from "../components/Toggle.svelte";
  import { api, type AuditLine, type Language, type PermissionKind } from "../lib/api";
  import { PERMISSION_ORDER } from "../lib/types";
  import { PLATFORM } from "../lib/platform";

  /** Reading other apps' text fields needs AT-SPI on Linux, which is not used. */
  const FIELD_READABLE = PLATFORM !== "linux";
  import { app, attempt, useRail } from "../lib/app.svelte";
  import { fmtDateTime } from "../lib/format";
  import { LOCALES, t } from "../lib/i18n.svelte";
  import { FolderOpen, Keyboard, ScrollText, ShieldCheck } from "../lib/icons";
  import { keysText } from "../lib/keys";
  import type { Conflict, InsertMethod, OverlayPosition, Settings, ShortcutView, UpdateView } from "../lib/types";

  const s = $derived(app.settings!);
  const L = (k: keyof Settings) => app.isLocked(k);

  const OVERLAYS: OverlayPosition[] = ["top", "bottom", "hidden"];
  const INSERTS: InsertMethod[] = ["paste", "type"];
  const MAX_SECS = [60, 120, 300, 600, 1200];
  const RETENTION = [1, 7, 30, 90, 365, 0];
  // Only what this platform asks for (none on Linux with X11).
  const PERMS = $derived(PERMISSION_ORDER.filter((k) => app.info?.permissions[k] !== undefined));

  const sc = $derived(app.view?.shortcut);
  let presets = $state<ShortcutView[]>([]);
  // Which of the two shortcuts is being recorded.
  type Which = "first" | "second";
  let recording = $state<Which | null>(null);
  let shortcutError = $state<Record<Which, string>>({ first: "", second: "" });
  const presetOf = (v: ShortcutView | null | undefined) => presets.find((p) => p.spec === v?.spec)?.spec ?? "custom";
  const sc2 = $derived(app.view?.second_shortcut);

  function conflictText(c: Conflict): string {
    return t(`shortcut.conflict.${c.kind}`, "detail" in c ? { detail: c.detail } : {});
  }

  async function useShortcut(which: Which, v: ShortcutView) {
    shortcutError[which] = "";
    const refuse = (reason: string) => (shortcutError[which] = t("shortcut.notSaved", { keys: keysText(v.caps), reason }));
    if (v.conflict) return refuse(conflictText(v.conflict));
    const other = which === "first" ? s.second_language?.trigger : s.trigger;
    try {
      if (other && (await api.shortcutsOverlap(other, v.shortcut))) return refuse(t("shortcut.overlap"));
    } catch (e) {
      return app.error(e);
    }
    if (which === "first") app.patch({ trigger: v.shortcut });
    else if (s.second_language) app.patch({ second_language: { ...s.second_language, trigger: v.shortcut } });
    app.toast(t("shortcut.saved", { keys: keysText(v.caps) }));
  }

  async function pickPreset(which: Which, menu: HTMLSelectElement) {
    const p = presets.find((x) => x.spec === menu.value);
    if (p) await useShortcut(which, p);
    // Refused: the menu shows the shortcut in use again.
    if (shortcutError[which]) menu.value = presetOf(which === "first" ? sc : sc2);
  }

  /** Switches the second language on (with the first free suggestion), over or off. */
  async function pickSecondLanguage(language: string) {
    shortcutError.second = "";
    if (!language) return app.patch({ second_language: null });
    if (s.second_language) return app.patch({ second_language: { ...s.second_language, language } });
    try {
      for (const p of presets) {
        if (p.conflict || (await api.shortcutsOverlap(s.trigger, p.shortcut))) continue;
        app.patch({ second_language: { trigger: p.shortcut, language } });
        app.toast(t("shortcut.saved", { keys: keysText(p.caps) }));
        return;
      }
    } catch (e) {
      app.error(e);
    }
  }

  // Recording: the next key combination pressed anywhere becomes the
  // shortcut (the backend listens, not this window). Esc cancels, so does the
  // button for pointer users; a key press on the button would be recorded.
  // The button keeps the focus and its state is announced.
  let recordNote = $state("");
  async function recordShortcut(which: Which) {
    if (recording) {
      await attempt(() => api.cancelRecordShortcut());
      return;
    }
    recording = which;
    shortcutError[which] = "";
    recordNote = "";
    try {
      const v = await api.recordShortcut();
      if (v) await useShortcut(which, v);
      recordNote = v ? "" : t("shortcut.cancelled");
    } catch (e) {
      recordNote = "";
      app.error(e);
    } finally {
      recording = null;
    }
  }

  let devices = $state<string[]>([]);
  let languages = $state<Language[]>([]);
  let auditOpen = $state(false);
  let audit = $state<AuditLine[]>([]);
  let resetOpen = $state(false);
  let resetText = $state("");
  let resetting = $state(false);
  let minPress = $state(String(app.settings?.min_press_ms ?? 300));

  onMount(() => {
    api.listInputDevices().then((d) => (devices = d)).catch((e) => app.error(e));
    api.shortcutPresets().then((p) => (presets = p)).catch((e) => app.error(e));
    api.listLanguages().then((l) => (languages = l)).catch((e) => app.error(e));
    // Permissions change outside the app (System Settings): poll while shown.
    app.refreshInfo();
    const poll = setInterval(() => app.refreshInfo(), 1500);
    api.updateStatus().then((u) => (upd = u)).catch((e) => app.error(e));
    const unlisten = listen<UpdateView>("update-status", (e) => (upd = e.payload));
    return () => {
      clearInterval(poll);
      unlisten.then((f) => f());
    };
  });

  // A section to show (from Home or the tray menu), also while this screen is open.
  $effect(() => {
    const id = app.anchor;
    if (!id) return;
    app.anchor = null;
    tick().then(() => document.getElementById(`set-${id}`)?.scrollIntoView({ behavior: "smooth", block: "start" }));
  });

  // ---------------------------------------------------------------- updates
  // While busy the buttons are aria-disabled, not disabled: the focus stays
  // on them (a disabled button drops it) and the status line is announced.
  let upd = $state<UpdateView | null>(null);
  const updBusy = $derived(["checking", "downloading", "installing"].includes(upd?.status.state ?? ""));
  const updText = $derived.by(() => {
    const st = upd?.status;
    if (!upd || !st) return "";
    switch (st.state) {
      case "checking":
        return t("settings.updates.checking");
      case "up_to_date":
        return t("settings.updates.upToDate");
      case "available":
        return t("settings.updates.available", { version: st.version });
      case "downloading":
        return st.total ? t("settings.updates.downloading", { percent: Math.floor((st.received / st.total) * 100) }) : t("settings.updates.downloadingUnknown");
      case "installing":
        return t("settings.updates.installing");
      case "unsupported":
        return t("settings.updates.unsupported");
      case "failed":
        return t("settings.updates.failed", { error: st.message });
      default:
        return upd.last_check ? t("settings.updates.lastCheck", { time: fmtDateTime(upd.last_check) }) : t("settings.updates.never");
    }
  });

  async function checkUpdate() {
    const r = await attempt(() => api.checkUpdate());
    if (r) upd = r;
  }

  async function installUpdate() {
    // On success the app restarts; progress arrives as "update-status" events.
    await attempt(() => api.installUpdate());
  }

  function commitMinPress() {
    const n = Math.round(Number(minPress));
    if (!Number.isFinite(n) || n < 50 || n > 2000) {
      app.toast(t("settings.dictation.minPressRange"), "error");
      minPress = String(s.min_press_ms);
      return;
    }
    app.patch({ min_press_ms: n });
  }

  async function openAudit() {
    auditOpen = true;
    const r = await attempt(() => api.getAudit(200));
    if (r) audit = [...r].reverse();
  }

  const auditExtra = (a: AuditLine) =>
    Object.entries(a)
      .filter(([k]) => !["ts", "event", "version"].includes(k))
      .map(([k, v]) => `${k}=${typeof v === "object" ? JSON.stringify(v) : String(v)}`)
      .join(" · ");

  const resetWord = $derived(t("settings.privacy.resetWord"));
  async function reset() {
    resetting = true;
    const r = await attempt(() => api.resetAll());
    resetting = false;
    if (r !== undefined) {
      resetOpen = false;
      resetText = "";
      await app.load();
    }
  }

  function permState(k: PermissionKind) {
    return app.info?.permissions[k] ?? "undetermined";
  }

  useRail(() => [
    { id: "folder", label: t("settings.privacy.openFolder"), icon: FolderOpen, run: () => attempt(() => api.openDataFolder()) },
    { id: "audit", label: t("settings.privacy.audit"), icon: ScrollText, run: openAudit },
  ]);

  const levelBars = 24;
</script>

<PageHeader title={t("settings.title")}>
  {#snippet sub()}
    <p>{t("settings.lead")}{#if app.view?.organization}{" · "}<span class="locked inline"><ShieldCheck size={13} aria-hidden="true" />{t("settings.managedBy", { org: app.view.organization })}</span>{/if}</p>
  {/snippet}
</PageHeader>

<nav class="jump" aria-label={t("settings.sections")}>
  {#each ["dictation", "microphone", "language", "privacy", "updates", ...(PERMS.length ? ["permissions"] : []), "about"] as sec (sec)}
    <button type="button" class="ghost" onclick={() => document.getElementById(`set-${sec}`)?.scrollIntoView({ behavior: "smooth", block: "start" })}>{t(`settings.${sec}.title`)}</button>
  {/each}
</nav>

{#snippet picker(which: Which, view: ShortcutView | null | undefined, locked: boolean, label: string)}
  <select aria-labelledby={label} value={presetOf(view)} disabled={locked || recording !== null} onchange={(e) => pickPreset(which, e.currentTarget as HTMLSelectElement)}>
    <optgroup label={t("shortcut.suggestions")}>
      {#each presets as p (p.spec)}<option value={p.spec}>{keysText(p.caps)}</option>{/each}
    </optgroup>
    {#if presetOf(view) === "custom" && view}<option value="custom">{t("shortcut.own")}: {keysText(view.caps)}</option>{/if}
  </select>
  <button type="button" disabled={locked || (recording !== null && recording !== which)} aria-describedby="rec-note" aria-pressed={recording === which} onclick={() => recordShortcut(which)}>
    {#if recording === which}<span class="spin" aria-hidden="true"></span>{t("shortcut.cancelRecording")}{:else}<Keyboard size={16} aria-hidden="true" />{t("shortcut.record")}{/if}
  </button>
{/snippet}

<!-- ------------------------------------------------------------ dictation -->
<section class="card" id="set-dictation" aria-labelledby="h-dictation">
  <h2 id="h-dictation">{t("settings.dictation.title")}</h2>

  <div class="row shortcut">
    <div class="rtext">
      <p class="rtitle" id="l-trigger">{t("settings.dictation.trigger")}</p>
      <p class="rdesc">{t("settings.dictation.triggerText")}</p>
      {#if sc?.uses_fn}<p class="rdesc hint">{t("shortcut.fnHint")}</p>{/if}
      {#if sc?.swallows_key && !sc.can_swallow}<p class="rdesc hint warn">{t("shortcut.swallowHint")}</p>{/if}
      {#if sc && !sc.space_hands_free}<p class="rdesc hint">{t("shortcut.noSpaceHint")}</p>{/if}
      {#if shortcutError.first}<p class="rdesc err" role="alert">{shortcutError.first}</p>{/if}
      <p class="rdesc rec-note" class:sr-only={recording !== "first"} id="rec-note" role="status">{recording ? t("shortcut.recording") : recordNote}</p>
      <p class="rdesc small muted">{t("shortcut.rules")}</p>
    </div>
    <div class="rctl">
      {#if L("trigger")}<Locked />{/if}
      {#if sc}<Keys caps={sc.caps} />{/if}
      {@render picker("first", sc, L("trigger"), "l-trigger")}
    </div>
  </div>

  <div class="row">
    <div class="rtext"><p class="rtitle" id="l-dbl">{t("settings.dictation.doubleTap")}</p><p class="rdesc">{t("settings.dictation.doubleTapText")}</p></div>
    <div class="rctl">{#if L("hands_free_double_tap")}<Locked />{/if}<Toggle labelledby="l-dbl" checked={s.hands_free_double_tap} disabled={L("hands_free_double_tap")} onchange={(v) => app.patch({ hands_free_double_tap: v })} /></div>
  </div>

  <div class="row">
    <div class="rtext"><p class="rtitle" id="l-cmd">{t("settings.dictation.command")}</p><p class="rdesc">{t("settings.dictation.commandText")}</p></div>
    <div class="rctl">{#if L("command_mode")}<Locked />{/if}<Toggle labelledby="l-cmd" checked={s.command_mode} disabled={L("command_mode")} onchange={(v) => app.patch({ command_mode: v })} /></div>
  </div>

  <div class="row">
    <div class="rtext"><p class="rtitle"><label for="i-minpress">{t("settings.dictation.minPress")}</label></p><p class="rdesc">{t("settings.dictation.minPressText")}</p></div>
    <div class="rctl">
      {#if L("min_press_ms")}<Locked />{/if}
      <span class="unit-input">
        <input id="i-minpress" class="mono" type="number" min="50" max="2000" step="50" bind:value={minPress} disabled={L("min_press_ms")} onchange={commitMinPress} />
        <span class="mono small muted">ms</span>
      </span>
    </div>
  </div>

  <div class="row">
    <div class="rtext"><p class="rtitle" id="l-max">{t("settings.dictation.maxLength")}</p><p class="rdesc">{t("settings.dictation.maxLengthText")}</p></div>
    <div class="rctl">
      {#if L("max_recording_secs")}<Locked />{/if}
      <select aria-labelledby="l-max" value={String(s.max_recording_secs)} disabled={L("max_recording_secs")} onchange={(e) => app.patch({ max_recording_secs: Number((e.currentTarget as HTMLSelectElement).value) })}>
        {#each MAX_SECS.includes(s.max_recording_secs) ? MAX_SECS : [...MAX_SECS, s.max_recording_secs].sort((a, b) => a - b) as m (m)}
          <option value={String(m)}>{t("settings.dictation.minutes", { count: m / 60 })}</option>
        {/each}
      </select>
    </div>
  </div>

  <div class="row">
    <div class="rtext"><p class="rtitle" id="l-sounds">{t("settings.dictation.sounds")}</p><p class="rdesc">{t("settings.dictation.soundsText")}</p></div>
    <div class="rctl">{#if L("sounds")}<Locked />{/if}<Toggle labelledby="l-sounds" checked={s.sounds} disabled={L("sounds")} onchange={(v) => app.patch({ sounds: v })} /></div>
  </div>

  <div class="row">
    <div class="rtext"><p class="rtitle" id="l-overlay">{t("settings.dictation.overlay")}</p><p class="rdesc">{t("settings.dictation.overlayText")}</p></div>
    <div class="rctl">
      {#if L("overlay")}<Locked />{/if}
      <div class="segmented" use:liquidSelect use:radioGroup role="radiogroup" aria-labelledby="l-overlay">
        {#each OVERLAYS as o (o)}
          <button type="button" role="radio" aria-checked={s.overlay === o} disabled={L("overlay")} onclick={() => app.patch({ overlay: o })}>{t(`overlayPos.${o}`)}</button>
        {/each}
      </div>
    </div>
  </div>

  <div class="row">
    <div class="rtext"><p class="rtitle" id="l-live">{t("settings.dictation.liveText")}</p><p class="rdesc">{t("settings.dictation.liveTextText")}</p></div>
    <div class="rctl"><Toggle labelledby="l-live" checked={s.live_text} disabled={s.overlay === "hidden"} onchange={(v) => app.patch({ live_text: v })} /></div>
  </div>

  <div class="row">
    <div class="rtext"><p class="rtitle" id="l-insert">{t("settings.dictation.insert")}</p><p class="rdesc">{t(`settings.dictation.insertText.${s.insert}`)}</p></div>
    <div class="rctl">
      {#if L("insert")}<Locked />{/if}
      <div class="segmented" use:liquidSelect use:radioGroup role="radiogroup" aria-labelledby="l-insert">
        {#each INSERTS as o (o)}
          <button type="button" role="radio" aria-checked={s.insert === o} disabled={L("insert")} onclick={() => app.patch({ insert: o })}>{t(`insert.${o}`)}</button>
        {/each}
      </div>
    </div>
  </div>

  <div class="row">
    <div class="rtext"><p class="rtitle" id="l-restore">{t("settings.dictation.restore")}</p><p class="rdesc">{t("settings.dictation.restoreText")}</p></div>
    <div class="rctl">{#if L("restore_clipboard")}<Locked />{/if}<Toggle labelledby="l-restore" checked={s.restore_clipboard} disabled={L("restore_clipboard") || s.insert === "type"} onchange={(v) => app.patch({ restore_clipboard: v })} /></div>
  </div>

  <div class="row">
    <div class="rtext"><p class="rtitle" id="l-login">{t("settings.dictation.login")}</p><p class="rdesc">{t("settings.dictation.loginText")}</p></div>
    <div class="rctl">{#if L("launch_at_login")}<Locked />{/if}<Toggle labelledby="l-login" checked={s.launch_at_login} disabled={L("launch_at_login")} onchange={(v) => app.patch({ launch_at_login: v })} /></div>
  </div>
</section>

<!-- ------------------------------------------------------------ microphone -->
<section class="card" id="set-microphone" aria-labelledby="h-microphone">
  <h2 id="h-microphone">{t("settings.microphone.title")}</h2>
  <div class="row">
    <div class="rtext"><p class="rtitle" id="l-device">{t("settings.microphone.device")}</p><p class="rdesc">{t("settings.microphone.deviceText")}</p></div>
    <div class="rctl">
      {#if L("input_device")}<Locked />{/if}
      <select aria-labelledby="l-device" value={s.input_device ?? ""} disabled={L("input_device")} onchange={(e) => app.patch({ input_device: (e.currentTarget as HTMLSelectElement).value || null })}>
        <option value="">{devices[0] ? t("settings.microphone.systemDefaultNamed", { name: devices[0] }) : t("settings.microphone.systemDefault")}</option>
        {#each devices as d (d)}<option value={d}>{d}</option>{/each}
        {#if s.input_device && !devices.includes(s.input_device)}<option value={s.input_device}>{t("settings.microphone.missing", { name: s.input_device })}</option>{/if}
      </select>
    </div>
  </div>
  <div class="row">
    <div class="rtext"><p class="rtitle">{t("settings.microphone.level")}</p><p class="rdesc">{app.phase.phase === "recording" ? t("settings.microphone.levelLive") : t("settings.microphone.levelHint")}</p></div>
    <div class="rctl">
      <div class="level" role="meter" aria-label={t("settings.microphone.level")} aria-valuemin={0} aria-valuemax={100} aria-valuenow={Math.round(app.level * 100)}>
        {#each Array(levelBars) as _, i (i)}
          <span class:on={i < Math.round(app.level * levelBars)}></span>
        {/each}
      </div>
      <span class="mono small muted lvl">{Math.round(app.level * 100)} %</span>
    </div>
  </div>
</section>

<!-- ------------------------------------------------------------ language -->
<section class="card" id="set-language" aria-labelledby="h-language">
  <h2 id="h-language">{t("settings.language.title")}</h2>
  <div class="row">
    <div class="rtext"><p class="rtitle" id="l-lang">{t("settings.language.recognition")}</p><p class="rdesc">{t("settings.language.recognitionText")}</p></div>
    <div class="rctl">
      {#if L("language")}<Locked />{/if}
      <select aria-labelledby="l-lang" value={s.language} disabled={L("language")} onchange={(e) => app.patch({ language: (e.currentTarget as HTMLSelectElement).value })}>
        <option value="auto">{t("settings.language.auto")}</option>
        {#each languages as l (l.code)}<option value={l.code}>{l.name} · {l.code}</option>{/each}
      </select>
    </div>
  </div>
  <div class="row">
    <div class="rtext"><p class="rtitle" id="l-second">{t("settings.language.second")}</p><p class="rdesc">{t("settings.language.secondText")}</p></div>
    <div class="rctl">
      {#if L("second_language")}<Locked />{/if}
      <select aria-labelledby="l-second" value={s.second_language?.language ?? ""} disabled={L("second_language")} onchange={(e) => pickSecondLanguage((e.currentTarget as HTMLSelectElement).value)}>
        <option value="">{t("settings.language.secondOff")}</option>
        <option value="auto">{t("settings.language.auto")}</option>
        {#each languages as l (l.code)}<option value={l.code}>{l.name} · {l.code}</option>{/each}
      </select>
    </div>
  </div>
  {#if s.second_language}
    <div class="row shortcut">
      <div class="rtext">
        <p class="rtitle" id="l-second-trigger">{t("settings.language.secondShortcut")}</p>
        {#if shortcutError.second}<p class="rdesc err" role="alert">{shortcutError.second}</p>{/if}
        {#if recording === "second"}<p class="rdesc rec-note" aria-hidden="true">{t("shortcut.recording")}</p>{/if}
      </div>
      <div class="rctl">
        {#if sc2}<Keys caps={sc2.caps} />{/if}
        {@render picker("second", sc2, L("second_language"), "l-second-trigger")}
      </div>
    </div>
  {/if}
  <div class="row">
    <div class="rtext"><p class="rtitle" id="l-ui">{t("settings.language.ui")}</p><p class="rdesc">{t("settings.language.uiText")}</p></div>
    <div class="rctl">
      {#if L("ui_language")}<Locked />{/if}
      <select aria-labelledby="l-ui" value={s.ui_language} disabled={L("ui_language")} onchange={(e) => app.patch({ ui_language: (e.currentTarget as HTMLSelectElement).value })}>
        <option value="system">{t("settings.language.system")}</option>
        {#each LOCALES as l (l.code)}<option value={l.code} lang={l.code} dir={l.dir}>{l.name}</option>{/each}
      </select>
    </div>
  </div>
</section>

<!-- ------------------------------------------------------------ privacy -->
<section class="card" id="set-privacy" aria-labelledby="h-privacy">
  <h2 id="h-privacy">{t("settings.privacy.title")}</h2>
  <div class="statement">
    <span class="sicon" aria-hidden="true"><ShieldCheck size={20} /></span>
    <div>
      <p class="rtitle">{t("settings.privacy.statementTitle")}</p>
      <p class="small">{t("settings.privacy.statement")}</p>
      <p class="small muted">{t("settings.privacy.network")}</p>
    </div>
  </div>
  <div class="row">
    <div class="rtext"><p class="rtitle" id="l-hist">{t("settings.privacy.history")}</p><p class="rdesc">{t("settings.privacy.historyText")}</p></div>
    <div class="rctl">{#if L("history")}<Locked />{/if}<Toggle labelledby="l-hist" checked={s.history} disabled={L("history")} onchange={(v) => app.patch({ history: v })} /></div>
  </div>
  <div class="row">
    <div class="rtext"><p class="rtitle" id="l-ret">{t("settings.privacy.retention")}</p><p class="rdesc">{t("settings.privacy.retentionText")}</p></div>
    <div class="rctl">
      {#if L("history_retention_days")}<Locked />{/if}
      <select aria-labelledby="l-ret" value={String(s.history_retention_days)} disabled={L("history_retention_days") || !s.history} onchange={(e) => app.patch({ history_retention_days: Number((e.currentTarget as HTMLSelectElement).value) })}>
        {#each RETENTION.includes(s.history_retention_days) ? RETENTION : [s.history_retention_days, ...RETENTION] as d (d)}
          <option value={String(d)}>{d === 0 ? t("settings.privacy.forever") : t("settings.privacy.days", { count: d })}</option>
        {/each}
      </select>
    </div>
  </div>
  <div class="row">
    <div class="rtext"><p class="rtitle" id="l-sel">{t("settings.privacy.selection")}</p><p class="rdesc">{t("settings.privacy.selectionText")}</p></div>
    <div class="rctl">{#if L("context_from_selection")}<Locked />{/if}<Toggle labelledby="l-sel" checked={s.context_from_selection} disabled={L("context_from_selection")} onchange={(v) => app.patch({ context_from_selection: v })} /></div>
  </div>
  <div class="row">
    <div class="rtext"><p class="rtitle" id="l-learn">{t("settings.privacy.learn")}</p><p class="rdesc">{t("settings.privacy.learnText")}</p></div>
    <div class="rctl">{#if L("learn_from_corrections")}<Locked />{/if}<Toggle labelledby="l-learn" checked={s.learn_from_corrections && FIELD_READABLE} disabled={L("learn_from_corrections") || !FIELD_READABLE} onchange={(v) => app.patch({ learn_from_corrections: v })} /></div>
  </div>
  <div class="row">
    <div class="rtext"><p class="rtitle" id="l-field">{t("settings.privacy.fieldContext")}</p><p class="rdesc">{t("settings.privacy.fieldContextText")}</p></div>
    <div class="rctl">{#if L("context_from_field")}<Locked />{/if}<Toggle labelledby="l-field" checked={s.context_from_field && FIELD_READABLE} disabled={L("context_from_field") || !FIELD_READABLE} onchange={(v) => app.patch({ context_from_field: v })} /></div>
  </div>
  <div class="row">
    <div class="rtext"><p class="rtitle">{t("settings.privacy.audit")}</p><p class="rdesc">{app.view?.audit_forced ? t("settings.privacy.auditForced") : t("settings.privacy.auditText")}</p></div>
    <div class="rctl"><button type="button" onclick={openAudit}><ScrollText size={16} aria-hidden="true" />{t("settings.privacy.auditOpen")}</button></div>
  </div>
  <div class="row">
    <div class="rtext"><p class="rtitle">{t("settings.privacy.folder")}</p><p class="rdesc code">{app.info?.data_folder ?? "–"}</p></div>
    <div class="rctl"><button type="button" onclick={() => attempt(() => api.openDataFolder())}><FolderOpen size={16} aria-hidden="true" />{t("settings.privacy.openFolder")}</button></div>
  </div>
  <div class="row">
    <div class="rtext"><p class="rtitle">{t("settings.privacy.reset")}</p><p class="rdesc">{t("settings.privacy.resetText")}</p></div>
    <div class="rctl"><button type="button" class="danger" onclick={() => { resetText = ""; resetOpen = true; }}>{t("settings.privacy.resetButton")}</button></div>
  </div>
</section>

<!-- ------------------------------------------------------------ updates -->
<section class="card" id="set-updates" aria-labelledby="h-updates">
  <h2 id="h-updates">{t("settings.updates.title")}</h2>
  {#if upd?.blocked === "policy"}
    <p class="small muted"><Locked /> {t("settings.updates.policyOff")}</p>
  {:else if upd?.blocked === "not_configured"}
    <p class="small muted">{t("settings.updates.notConfigured")}</p>
  {/if}
  <div class="row">
    <div class="rtext"><p class="rtitle" id="l-upd">{t("settings.updates.auto")}</p><p class="rdesc">{t("settings.updates.autoText")}</p></div>
    <div class="rctl">{#if L("update_check")}<Locked />{/if}<Toggle labelledby="l-upd" checked={s.update_check} disabled={L("update_check") || !!upd?.blocked} onchange={(v) => app.patch({ update_check: v })} /></div>
  </div>
  <div class="row">
    <div class="rtext">
      <p class="rtitle">{t("settings.updates.version", { version: upd?.current ?? app.info?.version ?? "–" })}</p>
      <p class="rdesc" role="status" aria-live="polite">{updText}</p>
      <p class="rdesc small muted">{t("settings.updates.signed")}</p>
    </div>
    <div class="rctl">
      {#if upd?.status.state === "available" || upd?.status.state === "downloading" || upd?.status.state === "installing"}
        <button type="button" class="primary" disabled={!!upd?.blocked} aria-disabled={updBusy} onclick={() => !updBusy && installUpdate()}>{#if updBusy}<span class="spin" aria-hidden="true"></span> {/if}{t("settings.updates.install")}</button>
      {:else}
        <button type="button" disabled={!!upd?.blocked} aria-disabled={updBusy} onclick={() => !updBusy && checkUpdate()}>{#if updBusy}<span class="spin" aria-hidden="true"></span> {/if}{t("settings.updates.check")}</button>
      {/if}
    </div>
  </div>
  {#if upd?.status.state === "available" && upd.status.notes}
    <h3 class="notes-h">{t("settings.updates.notes")}</h3>
    <!-- Plain text only: the notes come from the release manifest. -->
    <pre class="notes small">{upd.status.notes}</pre>
  {/if}
</section>

<!-- ------------------------------------------------------------ permissions -->
{#if PERMS.length}
<section class="card" id="set-permissions" aria-labelledby="h-permissions">
  <h2 id="h-permissions">{t("settings.permissions.title")}</h2>
  <p class="small muted">{t("settings.permissions.lead")}</p>
  {#each PERMS as k (k)}
    {@const st = permState(k)}
    <div class="row">
      <div class="rtext"><p class="rtitle">{t(`permission.${k}.name`)}</p><p class="rdesc">{t(`permission.${k}.why`)}</p></div>
      <div class="rctl">
        <span class="badge" class:done={st === "granted"} class:danger={st === "denied"} class:attention={st === "undetermined"}>{t(`permissionState.${st}`)}</span>
        {#if st === "undetermined"}
          <button type="button" class="primary" onclick={() => attempt(() => api.openPermission(k))}>{t("settings.permissions.grant")}</button>
        {:else if st === "denied"}
          <button type="button" onclick={() => attempt(() => api.openPermission(k))}>{t("settings.permissions.openSettings")}</button>
        {/if}
      </div>
    </div>
  {/each}
</section>
{/if}

<!-- ------------------------------------------------------------ about -->
<section class="card" id="set-about" aria-labelledby="h-about">
  <h2 id="h-about">{t("settings.about.title")}</h2>
  <dl class="kv">
    <dt>{t("settings.about.version")}</dt>
    <dd>Sayglyph {app.info?.version ?? "–"}</dd>
    <dt>{t("settings.about.organisation")}</dt>
    <dd>{app.view?.organization ?? t("settings.about.none")}{app.view?.locked.length ? ` · ${t("settings.about.lockedCount", { count: app.view.locked.length })}` : ""}</dd>
  </dl>
  {#if app.info?.policy_invalid_values?.length}
    <!-- Not blocking: the policy is in force, these values got a fallback. -->
    <div class="notice warn">
      <p>{t("settings.about.invalidValues", { keys: app.info.policy_invalid_values.map((v) => v.key).join(", ") })}</p>
      <ul class="small muted">
        {#each app.info.policy_invalid_values as v (v.key)}
          <li><span class="mono">{v.key}</span>: {v.reason} → {v.applied}</li>
        {/each}
      </ul>
    </div>
  {/if}
  <dl class="kv">
    <dt>{t("settings.about.licence")}</dt>
    <dd>MIT OR Apache-2.0</dd>
    <dt>{t("settings.about.engine")}</dt>
    <dd>whisper.cpp · sherpa-onnx · llama.cpp · Silero VAD</dd>
  </dl>
  <h3 class="lic-h">{t("settings.about.thirdParty")}</h3>
  <ul class="lic mono small">
    <li><span>whisper.cpp, llama.cpp, ggml</span><span>MIT</span></li>
    <li><span>OpenAI Whisper {t("settings.about.weights")}</span><span>MIT</span></li>
    <li><span>Qwen2.5 / Qwen3 {t("settings.about.weights")}</span><span>Apache-2.0</span></li>
    <li><span>sherpa-onnx</span><span>Apache-2.0</span></li>
    <li><span>ONNX Runtime</span><span>MIT</span></li>
    <li><span>NVIDIA Parakeet TDT 0.6B v3 {t("settings.about.weights")}</span><span>CC-BY-4.0</span></li>
    <li><span>Silero VAD</span><span>MIT</span></li>
    <li><span>Tauri</span><span>MIT OR Apache-2.0</span></li>
    <li><span>Svelte</span><span>MIT</span></li>
    <li><span>Lucide</span><span>ISC</span></li>
  </ul>
  <p class="small muted">{t("settings.about.parakeetCredit")}</p>
</section>

<Modal bind:open={auditOpen} title={t("settings.privacy.auditTitle")} wide>
  <p class="small">{t("settings.privacy.auditLead")}</p>
  {#if audit.length === 0}
    <p class="small muted">{t("settings.privacy.auditEmpty")}</p>
  {:else}
    <ol class="audit">
      {#each audit as a, i (i)}
        <li>
          <span class="mono small atime">{a.ts ? fmtDateTime(String(a.ts)) : "–"}</span>
          <span class="chip">{String(a.event ?? "?")}</span>
          <span class="code small aextra">{auditExtra(a)}</span>
        </li>
      {/each}
    </ol>
  {/if}
  {#snippet footer()}
    <button type="button" class="primary" onclick={() => (auditOpen = false)}>{t("common.close")}</button>
  {/snippet}
</Modal>

<Modal bind:open={resetOpen} title={t("settings.privacy.resetTitle")}>
  <p>{t("settings.privacy.resetConfirmText")}</p>
  <label for="reset-word">{t("settings.privacy.resetType", { word: resetWord })}</label>
  <input id="reset-word" type="text" class="mono" bind:value={resetText} autocomplete="off" />
  {#snippet footer()}
    <button type="button" onclick={() => (resetOpen = false)}>{t("common.cancel")} <kbd>esc</kbd></button>
    <button type="button" class="primary" disabled={resetText.trim() !== resetWord || resetting} onclick={reset}>{resetting ? t("common.working") : t("settings.privacy.resetButton")}</button>
  {/snippet}
</Modal>

<style>
  .shortcut .rdesc.err {
    color: var(--danger);
    font-weight: 600;
  }
  .shortcut .rec-note {
    color: var(--accent-ink);
    font-weight: 600;
  }
  .shortcut .rdesc.warn {
    color: var(--danger);
  }
  .shortcut .rctl {
    flex-wrap: wrap;
    justify-content: flex-end;
  }
  .jump {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    margin: -8px 0 16px;
  }
  .jump button {
    color: var(--muted);
  }
  section.card {
    scroll-margin-top: 24px;
  }
  section.card > h2 {
    margin: 0 0 8px;
  }
  .locked.inline {
    vertical-align: middle;
  }
  .rtitle label {
    display: inline;
    margin: 0;
    font: inherit;
    color: inherit;
  }
  .unit-input {
    display: inline-flex;
    align-items: center;
    gap: 8px;
  }
  .row .rctl .unit-input input {
    min-width: 0;
    width: 100px;
    text-align: end;
  }
  .level {
    display: flex;
    gap: 3px;
    align-items: flex-end;
    height: 22px;
  }
  .level span {
    width: 4px;
    height: 100%;
    border-radius: 2px;
    background: var(--subtle);
    transition: background var(--t-fast) var(--ease-out);
  }
  .level span.on {
    background: var(--success);
  }
  .lvl {
    min-width: 40px;
    text-align: end;
  }
  .statement {
    display: flex;
    gap: 14px;
    padding: 14px 16px;
    margin: 6px 0 8px;
    border-radius: 16px;
    background: var(--card-raised);
    border: 1px solid var(--line);
  }
  .statement p {
    margin: 0 0 4px;
  }
  .sicon {
    display: grid;
    place-items: center;
    width: 36px;
    height: 36px;
    border-radius: var(--r-tile);
    background: var(--ink);
    color: var(--card-raised);
    flex: none;
  }
  .lic-h,
  .notes-h {
    margin: 18px 0 6px;
  }
  .notes {
    margin: 0;
    padding: 12px 14px;
    max-height: 240px;
    overflow: auto;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    font: inherit;
    border-radius: 12px;
    background: var(--card-raised);
    border: 1px solid var(--line);
  }
  .lic {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .lic li {
    display: flex;
    justify-content: space-between;
    padding: 7px 0;
    border-bottom: 1px dotted var(--line-strong);
  }
  .lic li:last-child {
    border-bottom: none;
  }
  .audit {
    list-style: none;
    margin: 0;
    padding: 0;
    max-height: 420px;
    overflow: auto;
  }
  .audit li {
    display: grid;
    grid-template-columns: 190px auto 1fr;
    gap: 10px;
    align-items: center;
    padding: 7px 0;
    border-bottom: 1px solid var(--line);
  }
  .aextra {
    color: var(--muted);
    overflow-wrap: anywhere;
  }
</style>

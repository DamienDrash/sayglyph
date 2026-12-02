<script lang="ts">
  // The recording indicator (window `overlay`, fixed size, transparent,
  // click-through, never focused; placed by app/src-tauri/src/notch.rs). It
  // maps the engine's phases and events to the notch pill's states:
  // hold, hands-free, command, processing, done (with the word count) and
  // error. The pill itself lives in lib/notch.
  import { onMount } from "svelte";
  import { listen } from "@tauri-apps/api/event";
  import { api } from "./lib/api";
  import { PLATFORM } from "./lib/platform";
  import { t } from "./lib/i18n.svelte";
  import { noticeText, useView } from "./lib/keys";
  import NotchPill from "./lib/notch/NotchPill.svelte";
  import { DEFAULT_GEOMETRY, type Geometry } from "./lib/notch/pill";
  import { DONE_MS, ERROR_MS, INDICATOR_NOTICES, fromPhase, isState, type NotchState } from "./lib/notch/states";
  import type { Done, Mode, Notice, Phase, SettingsView } from "./lib/types";

  let shown = $state<NotchState>("idle");
  let mode = $state<Mode>("dictate");
  let done = $state<Done | null>(null);
  let notice = $state<Notice | null>(null);
  // Live text: the last words recognised while speaking. Display only.
  let partial = $state("");
  let geometry = $state<Geometry>(DEFAULT_GEOMETRY);
  let pill: ReturnType<typeof NotchPill> | undefined = $state();
  // Preview only (mock mode): a still frame and its predecessor.
  let frozenAt = $state<number | null>(null);
  let previous = $state<NotchState | null>(null);
  let simulate = $state(false);
  let resultTimer: ReturnType<typeof setTimeout> | undefined;

  function showResult(next: NotchState, ms: number) {
    shown = next;
    clearTimeout(resultTimer);
    resultTimer = setTimeout(() => {
      if (shown === next) shown = "idle";
    }, ms);
  }

  function onPhase(p: Phase) {
    const live = fromPhase(p);
    if (p.phase === "recording" || p.phase === "processing") mode = p.mode;
    if (p.phase !== "recording") partial = "";
    if (live) {
      clearTimeout(resultTimer);
      if (live !== "processing") {
        done = null;
        notice = null;
      }
      shown = live;
    } else if (shown !== "done" && shown !== "error") {
      // Cancelled, or idle without a result: back into the notch.
      shown = "idle";
    }
  }

  const label = $derived.by(() => {
    switch (shown) {
      case "hold":
        return t("overlay.hold");
      case "handsfree":
        return t("overlay.handsFree");
      case "command":
        return t("overlay.command");
      case "processing":
        return mode === "command" ? t("overlay.editing") : t("overlay.transcribing");
      case "done":
        return done
          ? `${done.inserted ? t("overlay.inserted") : t("overlay.copied")} · ${t("overlay.words", { count: done.words })}`
          : t("overlay.inserted");
      case "error":
        return notice?.code === "nothing_heard" ? t("overlay.nothingHeard") : notice ? noticeText(notice) : "";
      default:
        return "";
    }
  });

  // Linux (best effort, see docs/ACCESSIBILITY.md): what the screen reader should read – results only, never
  // "listening" (speech while the microphone is open would be dictated).
  // macOS and Windows announce from Rust (VoiceOver, UI Automation).
  const announcement = $derived(PLATFORM === "linux" && (shown === "done" || shown === "error") ? label : "");

  onMount(() => {
    // The overlay may not call commands in the app (Rust sends the settings
    // with every show); the preview's mock answers this.
    api.getSettings().then(useView).catch(() => {});
    const subs = [
      listen<Phase>("phase", (e) => onPhase(e.payload)),
      listen<{ level: number; seconds: number }>("level", (e) => pill?.pushLevel(e.payload.level)),
      listen<string>("partial", (e) => {
        if (shown === "hold" || shown === "handsfree" || shown === "command") partial = e.payload;
      }),
      listen<Done>("done", (e) => {
        done = e.payload;
        showResult("done", DONE_MS);
      }),
      listen<Notice>("notice", (e) => {
        if (!e.payload.code || !INDICATOR_NOTICES.has(e.payload.code)) return;
        notice = e.payload;
        showResult("error", ERROR_MS);
      }),
      listen<SettingsView>("settings-changed", (e) => useView(e.payload)),
      listen<Geometry>("overlay-geometry", (e) => (geometry = e.payload)),
    ];

    // Previews for screenshots: overlay.html?state=hold|handsfree|command|processing|done|error
    // &t=<ms after the change, for a still frame>&geom=notch|top|bottom&live=<text>
    if (import.meta.env.MODE === "mock") {
      const q = new URLSearchParams(location.search);
      const st = q.get("state");
      const geom = q.get("geom");
      if (geom === "top" || geom === "bottom") geometry = { kind: geom, notch_w: 150, notch_h: 32 };
      if (isState(st) && st !== "idle") {
        simulate = true;
        const prev: Record<NotchState, NotchState> = {
          idle: "done",
          hold: "idle",
          handsfree: "idle",
          command: "idle",
          processing: "hold",
          done: "processing",
          error: "processing",
        };
        const ft = Number(q.get("t"));
        if (q.has("t") && Number.isFinite(ft) && ft >= 0) {
          frozenAt = Math.min(ft, 1e5);
          previous = prev[st];
        }
        if (st === "done") done = { history_id: 1, mode: "dictate", text: "", raw: "", inserted: true, app: "Notes", words: 14, audio_ms: 7000, stt_ms: 400, llm_ms: 300, fallback: null };
        if (st === "error") notice = { level: "info", code: "nothing_heard", message: "Nothing was heard." };
        shown = st;
        // &live=<text>: live text while recording.
        partial = q.get("live")?.slice(0, 200) ?? "";
      }
    }
    return () => {
      clearTimeout(resultTimer);
      for (const s of subs) s.then((f) => f());
    };
  });
</script>

<main>
  <h1 class="sr-only">Sayglyph</h1>
  <!-- Inserted fresh per result: WebKitGTK exposes role="alert" as an AT-SPI
       notification, which Orca reads also from a window without focus. -->
  {#key announcement}{#if announcement}<p class="sr-only" role="alert">{announcement}</p>{/if}{/key}
  <NotchPill bind:this={pill} current={shown} {label} live={partial} words={done?.words ?? 0} {geometry} {frozenAt} {previous} {simulate} />
</main>

<style>
  :global(html.overlay-doc),
  :global(html.overlay-doc body) {
    background: transparent !important;
    overflow: hidden;
  }
  :global(#overlay) {
    height: 100%;
  }
</style>

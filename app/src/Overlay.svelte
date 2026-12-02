<script lang="ts">
  // The recording pill (window `overlay`, 260×64, transparent, click-through):
  // a smoked-glass capsule (DESIGN-LANGUAGE §5) with mint level bars and a mono
  // timer while recording, a lilac accent in command mode, shimmering dots
  // while transcribing, a tick when done and a red dot for a brief notice.
  import { onMount } from "svelte";
  import { listen } from "@tauri-apps/api/event";
  import { api } from "./lib/api";
  import { fmtTimer } from "./lib/format";
  import { t } from "./lib/i18n.svelte";
  import { noticeText, useView } from "./lib/keys";
  import { Check, Mic, WandSparkles } from "./lib/icons";
  import type { Done, Notice, Phase, SettingsView } from "./lib/types";

  const BARS = 15;
  let phase = $state<Phase>({ phase: "idle" });
  let levels = $state<number[]>(Array(BARS).fill(0));
  let seconds = $state(0);
  let done = $state<Done | null>(null);
  let notice = $state<Notice | null>(null);
  let doneTimer: ReturnType<typeof setTimeout> | undefined;
  let noticeTimer: ReturnType<typeof setTimeout> | undefined;

  function pushLevel(level: number, s: number) {
    levels = [...levels.slice(1), Math.max(0, Math.min(1, level))];
    seconds = s;
  }

  function setPhase(p: Phase) {
    if (p.phase === "recording" && phase.phase !== "recording") {
      levels = Array(BARS).fill(0);
      seconds = 0;
      done = null;
    }
    phase = p;
  }

  onMount(() => {
    api.getSettings().then(useView).catch(() => {});
    const subs = [
      listen<Phase>("phase", (e) => setPhase(e.payload)),
      listen<{ level: number; seconds: number }>("level", (e) => pushLevel(e.payload.level, e.payload.seconds)),
      listen<Done>("done", (e) => {
        done = e.payload;
        clearTimeout(doneTimer);
        doneTimer = setTimeout(() => (done = null), 1200);
      }),
      listen<Notice>("notice", (e) => {
        notice = e.payload;
        clearTimeout(noticeTimer);
        noticeTimer = setTimeout(() => (notice = null), 2600);
      }),
      listen<SettingsView>("settings-changed", (e) => useView(e.payload)),
    ];

    // Preview states for screenshots: overlay.html?state=recording|handsfree|command|processing|done|notice
    let sim: ReturnType<typeof setInterval> | undefined;
    if (import.meta.env.MODE === "mock") {
      const st = new URLSearchParams(location.search).get("state");
      if (st === "recording" || st === "handsfree" || st === "command") {
        setPhase({ phase: "recording", mode: st === "command" ? "command" : "dictate", hands_free: st === "handsfree" });
        let i = 0;
        let s = 6.2;
        sim = setInterval(() => {
          i++;
          s += 0.05;
          pushLevel(0.35 + 0.3 * Math.sin(i / 2.3) + 0.25 * Math.sin(i / 1.1 + 1) * Math.random(), s);
        }, 50);
      } else if (st === "processing") {
        setPhase({ phase: "processing", mode: "dictate" });
      } else if (st === "done") {
        done = { history_id: 1, mode: "dictate", text: "", raw: "", inserted: true, app: "Notes", words: 24, audio_ms: 7000, stt_ms: 400, llm_ms: 300, fallback: null };
      } else if (st === "notice") {
        notice = { level: "error", message: t("overlay.sampleNotice") };
      }
    }
    return () => {
      clearInterval(sim);
      for (const s of subs) s.then((f) => f());
    };
  });

  const command = $derived((phase.phase === "recording" || phase.phase === "processing") && phase.mode === "command");
  const view = $derived(
    notice ? "notice" : phase.phase === "recording" ? "recording" : phase.phase === "processing" ? "processing" : done ? "done" : "idle",
  );
  const handsFree = $derived(phase.phase === "recording" && phase.hands_free);
  const status = $derived(
    view === "recording"
      ? command
        ? t("overlay.command")
        : handsFree
          ? t("overlay.handsFree")
          : t("overlay.listening")
      : view === "processing"
        ? command
          ? t("overlay.editing")
          : t("overlay.transcribing")
        : view === "done"
          ? done?.inserted
            ? t("overlay.inserted")
            : t("overlay.copied")
          : view === "notice"
            ? (notice ? noticeText(notice) : "")
            : "",
  );
</script>

<div class="stage">
  {#if view !== "idle"}
    <div class="pill" class:command class:notice={view === "notice"} role="status" aria-live="polite" aria-label={status}>
      {#if view === "recording"}
        <span class="ico" aria-hidden="true">
          {#if command}<WandSparkles size={16} />{:else}<Mic size={16} />{/if}
        </span>
        <span class="bars" aria-hidden="true">
          {#each levels as l, i (i)}
            <span class="bar" style:height={`${4 + l * 24}px`}></span>
          {/each}
        </span>
        <span class="right">
          <span class="timer mono">{fmtTimer(seconds)}</span>
          <span class="sub mono">
            {#if command}{t("overlay.commandShort")}{:else if handsFree}{t("overlay.handsFreeShort")}{:else}<kbd>esc</kbd>{/if}
          </span>
        </span>
      {:else if view === "processing"}
        <span class="ico" aria-hidden="true">
          {#if command}<WandSparkles size={16} />{:else}<Mic size={16} />{/if}
        </span>
        <span class="dots" aria-hidden="true"><span></span><span></span><span></span></span>
        <span class="label shimmer">{status}</span>
        <kbd class="esc" aria-hidden="true">esc</kbd>
      {:else if view === "done"}
        <span class="ico ok" aria-hidden="true"><Check size={16} /></span>
        <span class="label">{status}</span>
        {#if done}<span class="mono words">{t("overlay.words", { count: done.words })}</span>{/if}
      {:else}
        <span class="ico err" aria-hidden="true"><span class="dot"></span></span>
        <span class="label msg">{status}</span>
      {/if}
    </div>
  {/if}
</div>

<style>
  :global(html.overlay-doc),
  :global(html.overlay-doc body) {
    background: transparent !important;
    overflow: hidden;
  }
  :global(#overlay) {
    height: 100%;
  }
  .stage {
    width: 100%;
    height: 100vh;
    display: grid;
    place-items: center;
    user-select: none;
    cursor: default;
  }
  .pill {
    --accent: var(--glow);
    width: 244px;
    height: 48px;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 0 14px 0 8px;
    border-radius: 999px;
    color: var(--glass-text);
    background: linear-gradient(180deg, rgba(36, 29, 26, 0.82) 0%, rgba(20, 20, 24, 0.9) 100%);
    backdrop-filter: blur(28px) saturate(140%);
    -webkit-backdrop-filter: blur(28px) saturate(140%);
    border: 1px solid var(--glass-rim);
    box-shadow:
      var(--glass-highlight),
      0 6px 18px rgba(0, 0, 0, 0.35);
    animation: in var(--t-slow) var(--ease-spring) both;
    overflow: hidden;
  }
  .pill.command {
    --accent: var(--command);
  }
  @keyframes in {
    from {
      opacity: 0;
      transform: scale(0.86);
      filter: blur(4px);
    }
  }
  .ico {
    display: grid;
    place-items: center;
    width: 32px;
    height: 32px;
    border-radius: 50%;
    flex: none;
    color: var(--accent);
    background: color-mix(in srgb, var(--accent) 16%, transparent);
    box-shadow: 0 0 14px color-mix(in srgb, var(--accent) 35%, transparent);
  }
  .ico.ok {
    color: #101414;
    background: var(--success);
    box-shadow: 0 0 14px rgba(48, 168, 96, 0.5);
    animation: pop 360ms var(--ease-spring) both;
  }
  .ico.err {
    background: rgba(255, 107, 94, 0.14);
    box-shadow: none;
  }
  .dot {
    width: 9px;
    height: 9px;
    border-radius: 50%;
    background: #ff6b5e;
  }
  @keyframes pop {
    from {
      transform: scale(0.4) rotate(-14deg);
    }
  }
  .bars {
    flex: 1;
    height: 30px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 2px;
  }
  .bar {
    width: 4px;
    border-radius: 2px;
    background: var(--accent);
    box-shadow: 0 0 6px color-mix(in srgb, var(--accent) 70%, transparent);
    transition: height 60ms linear;
  }
  .right {
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    line-height: 1.1;
    flex: none;
    min-width: 54px;
  }
  .timer {
    font-size: 13px;
    font-weight: 500;
    font-variant-numeric: tabular-nums;
  }
  .sub {
    font-size: 9.5px;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--accent);
    margin-top: 2px;
    white-space: nowrap;
  }
  .sub kbd,
  .esc {
    height: 15px;
    min-width: 0;
    padding: 0 4px;
    font-size: 9.5px;
    border-radius: 4px;
    color: var(--glass-muted);
    text-transform: none;
  }
  .esc {
    margin-inline-start: auto;
    flex: none;
  }
  .dots {
    display: inline-flex;
    gap: 4px;
    flex: none;
  }
  .dots span {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--accent);
    animation: bounce 1s var(--ease-in-out) infinite;
  }
  .dots span:nth-child(2) {
    animation-delay: 150ms;
  }
  .dots span:nth-child(3) {
    animation-delay: 300ms;
  }
  @keyframes bounce {
    0%,
    100% {
      opacity: 0.35;
      transform: translateY(0);
    }
    50% {
      opacity: 1;
      transform: translateY(-3px);
    }
  }
  .label {
    font-size: 13px;
    font-weight: 500;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    min-width: 0;
  }
  .label.msg {
    flex: 1;
  }
  .shimmer {
    background: linear-gradient(90deg, var(--glass-muted) 0%, #ffffff 50%, var(--glass-muted) 100%);
    background-size: 200% 100%;
    -webkit-background-clip: text;
    background-clip: text;
    color: transparent;
    animation: shimmer 1.6s linear infinite;
  }
  @keyframes shimmer {
    from {
      background-position: 100% 0;
    }
    to {
      background-position: -100% 0;
    }
  }
  .words {
    margin-inline-start: auto;
    font-size: 11px;
    color: var(--glass-muted);
  }
  @media (prefers-reduced-motion: reduce) {
    .bar {
      transition: none;
    }
    .dots span,
    .shimmer {
      animation: none !important;
    }
    .shimmer {
      color: var(--glass-text);
      background: none;
    }
    .dots span {
      opacity: 0.8;
    }
  }
  @media (prefers-reduced-transparency: reduce) {
    .pill {
      background: var(--glass-mid);
      backdrop-filter: none;
      -webkit-backdrop-filter: none;
    }
  }
  @media (forced-colors: active) {
    .pill {
      background: Canvas;
      color: CanvasText;
      border: 1px solid CanvasText;
    }
  }
</style>

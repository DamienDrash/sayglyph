// Global UI state (Svelte 5 runes): route, backend state from commands and
// events, debounced settings saving, toasts and the context rail.

import type { Component } from "svelte";
import { api } from "./api";
import { errorText } from "./format";
import { t } from "./i18n.svelte";
import { averageBeforeToday } from "./series";
import { useView } from "./keys";
import { PERMISSION_ORDER, type AppInfo, type Done, type ModelView, type PermissionKind, type Phase, type Settings, type SettingsView, type Stats } from "./types";

export const SCREENS = ["home", "history", "dictionary", "snippets", "styles", "models", "settings", "help"] as const;
export type Screen = (typeof SCREENS)[number];

export function isScreen(v: unknown): v is Screen {
  return typeof v === "string" && (SCREENS as readonly string[]).includes(v);
}

/** One action in the white context rail (DESIGN-LANGUAGE §6.1). */
export interface RailAction {
  id: string;
  label: string;
  icon: Component;
  run: () => void;
  /** The one blue main action of the screen (at most one). */
  primary?: boolean;
  disabled?: boolean;
}

export interface Toast {
  id: number;
  text: string;
  kind: "info" | "warning" | "error";
}

/** Something the user has to do before dictation works (lime "needs you"). */
export interface Need {
  id: PermissionKind | "speech" | "cleanup";
  screen: Screen;
  /** Settings section to scroll to, if any. */
  anchor?: string;
}

export interface Progress {
  done: number;
  total: number;
}

function readHash(): { screen: Screen | null; onboarding: boolean } {
  const h = location.hash.replace(/^#\/?/, "").split(/[?/]/)[0];
  return { screen: isScreen(h) ? h : null, onboarding: h === "onboarding" };
}

class AppState {
  route = $state<Screen>(readHash().screen ?? "home");
  /** `#/onboarding` shows the onboarding even when it is done (preview, re-run). */
  forceOnboarding = $state(readHash().onboarding);
  info = $state<AppInfo | null>(null);
  view = $state<SettingsView | null>(null);
  models = $state<ModelView[]>([]);
  progress = $state<Record<string, Progress>>({});
  phase = $state<Phase>({ phase: "idle" });
  level = $state(0);
  levelSeconds = $state(0);
  lastDone = $state<Done | null>(null);
  /** Increases on every finished dictation; screens refresh on it. */
  doneTick = $state(0);
  loadError = $state("");
  toasts = $state<Toast[]>([]);
  rail = $state<RailAction[]>([]);
  stats = $state<Stats | null>(null);
  /** Search text handed from the sidebar search to the history screen. */
  historyQuery = $state("");
  /** Section of the settings screen to scroll to after navigation. */
  anchor = $state<string | null>(null);
  private nextToast = 1;
  private toastTimers = new Map<number, { left: number; since: number; handle: ReturnType<typeof setTimeout> | undefined }>();
  private toastsHeld = false;
  /** The notice about unusable policy values was shown in this run. */
  private policyValuesNoticed = false;
  private saveTimer: ReturnType<typeof setTimeout> | null = null;
  private edits = 0;

  get settings(): Settings | null {
    return this.view?.settings ?? null;
  }

  get managed(): boolean {
    return !!this.view?.organization || !!this.info?.policy_active;
  }

  /** True if the organisation policy fixes this settings key. */
  isLocked(key: keyof Settings | string): boolean {
    return this.view?.locked.includes(key as string) ?? false;
  }

  get needs(): Need[] {
    const out: Need[] = [];
    const p = this.info?.permissions;
    if (p) {
      for (const k of PERMISSION_ORDER) {
        if (p[k] && p[k] !== "granted") out.push({ id: k, screen: "settings", anchor: "permissions" });
      }
    }
    const s = this.settings;
    if (s && this.models.length) {
      const speech = this.models.find((m) => m.id === s.speech_model);
      if (!speech?.installed) out.push({ id: "speech", screen: "models" });
      if (s.cleanup === "full" && s.llm.kind === "builtin") {
        const llmId = s.llm.model;
        const llm = this.models.find((m) => m.id === llmId);
        if (!llm?.installed) out.push({ id: "cleanup", screen: "models" });
      }
    }
    return out;
  }

  go(screen: Screen, anchor: string | null = null) {
    this.forceOnboarding = false;
    this.anchor = anchor;
    this.route = screen;
    const hash = `#/${screen}`;
    if (location.hash !== hash) history.replaceState(null, "", hash);
  }

  syncFromHash() {
    const h = readHash();
    if (h.onboarding) this.forceOnboarding = true;
    else if (h.screen) {
      this.forceOnboarding = false;
      this.route = h.screen;
    }
  }

  toast(text: string, kind: Toast["kind"] = "info") {
    const id = this.nextToast++;
    this.toasts = [...this.toasts.slice(-3), { id, text, kind }];
    // Long enough to read a warning or an error; info goes sooner.
    const ms = kind === "error" ? 10000 : kind === "warning" ? 8000 : 4500;
    const timer = { left: ms, since: Date.now(), handle: undefined as ReturnType<typeof setTimeout> | undefined };
    this.toastTimers.set(id, timer);
    if (!this.toastsHeld) timer.handle = setTimeout(() => this.dismiss(id), ms);
  }

  dismiss(id: number) {
    clearTimeout(this.toastTimers.get(id)?.handle);
    this.toastTimers.delete(id);
    this.toasts = this.toasts.filter((x) => x.id !== id);
  }

  /**
   * Stop the toasts from going while the pointer is over them or the focus is
   * in them (WCAG 2.2.1: enough time to read; the dismiss button stays reachable).
   */
  holdToasts(hold: boolean) {
    if (hold === this.toastsHeld) return;
    this.toastsHeld = hold;
    for (const [id, tm] of this.toastTimers) {
      if (hold) {
        clearTimeout(tm.handle);
        tm.handle = undefined;
        tm.left -= Date.now() - tm.since;
      } else {
        tm.since = Date.now();
        tm.handle = setTimeout(() => this.dismiss(id), Math.max(2000, tm.left));
      }
    }
  }

  error(e: unknown) {
    this.toast(errorText(e), "error");
  }

  async load() {
    try {
      const [info, view, models] = await Promise.all([api.appInfo(), api.getSettings(), api.listModels()]);
      this.info = info;
      this.phase = info.phase;
      // Once per run: the policy is in force, a few values got a fallback.
      // Details stay in Settings → About.
      if (info.policy_invalid_values?.length && !this.policyValuesNoticed) {
        this.policyValuesNoticed = true;
        this.toast(t("settings.about.invalidValuesToast"), "warning");
      }
      this.setView(view);
      this.models = models;
    } catch (e) {
      this.loadError = errorText(e);
    }
  }

  async refreshInfo() {
    try {
      this.info = await api.appInfo();
    } catch {
      // Keep the last known state; a later poll tries again.
    }
  }

  async refreshStats() {
    try {
      this.stats = await api.getStats();
    } catch {
      // The home screen shows its own error; the sidebar card stays as it was.
    }
  }

  /** Average words per day before today (last 28 days). */
  get dailyAverage(): number {
    return averageBeforeToday(this.stats);
  }

  async refreshModels() {
    try {
      this.models = await api.listModels();
    } catch (e) {
      this.error(e);
    }
  }

  setView(view: SettingsView) {
    this.view = view;
    useView(view);
  }

  /**
   * Change settings. The UI updates at once; the backend gets the whole
   * settings object after a short pause (debounced). A rejected save shows the
   * error and reloads the saved state.
   */
  patch(p: Partial<Settings>) {
    if (!this.view) return;
    this.view.settings = { ...this.view.settings, ...p };
    if ("ui_language" in p) useView(this.view);
    this.edits++;
    if (this.saveTimer) clearTimeout(this.saveTimer);
    this.saveTimer = setTimeout(() => this.flush(), 350);
  }

  /** Save now and return the error text, if any (used for inline errors). */
  async flush(): Promise<string | null> {
    if (this.saveTimer) clearTimeout(this.saveTimer);
    this.saveTimer = null;
    if (!this.view) return null;
    const at = this.edits;
    try {
      const saved = await api.saveSettings($state.snapshot(this.view.settings) as Settings);
      // Later edits win: only take the answer if nothing changed meanwhile.
      if (at === this.edits) this.setView(saved);
      return null;
    } catch (e) {
      this.error(e);
      try {
        this.setView(await api.getSettings());
      } catch {
        // Nothing more to do; the toast explains the problem.
      }
      return errorText(e);
    }
  }
}

export const app = new AppState();

/**
 * Register the context-rail actions of a screen while it is shown.
 * Call at component init; the function is re-run when its state changes.
 */
export function useRail(actions: () => RailAction[]) {
  $effect(() => {
    app.rail = actions();
    return () => {
      app.rail = [];
    };
  });
}

/** Run an action, report errors as toast. Returns the result or undefined. */
export async function attempt<T>(fn: () => Promise<T>, success?: string): Promise<T | undefined> {
  try {
    const r = await fn();
    if (success) app.toast(success);
    return r;
  } catch (e) {
    app.error(e);
    return undefined;
  }
}

/** Label of an engine phase for status pills. */
export function phaseLabel(p: Phase): string {
  switch (p.phase) {
    case "idle":
      return t("phase.ready");
    case "recording":
      return p.mode === "command" ? t("phase.command") : p.hands_free ? t("phase.handsFree") : t("phase.listening");
    case "processing":
      return t("phase.transcribing");
    case "loading":
      return t("phase.loading");
    case "unavailable":
      return t("phase.unavailable");
  }
}

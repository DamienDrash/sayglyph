// Key caps of the dictation shortcut as the backend describes them
// (ShortcutView.caps): symbols such as "⌃", names such as "space", and
// "right ⌥" for one side of a modifier. Only the word "right" is translated.

import { has, i18n, t } from "./i18n.svelte";
import { IS_PC } from "./platform";
import type { Notice, SettingsView } from "./types";

/**
 * One cap for display, e.g. "right ⌥" → "rechte ⌥", "Space" → "space" (Mac
 * key caps are lower-case words; PC key caps keep "Ctrl", "Space").
 */
export function capLabel(cap: string): string {
  if (cap.startsWith("right ")) return t("keys.right", { key: cap.slice(6) });
  return !IS_PC && /^[A-Za-z]{3,}$/.test(cap) ? cap.toLowerCase() : cap;
}

/** Caps as one string for running text, e.g. "⌃+⇧+space". */
export function keysText(caps: string[]): string {
  return caps.map(capLabel).join("+");
}

/**
 * Apply a settings view: UI language, then {key} and {command} for texts
 * that name the shortcut (after the language, since "right" is translated).
 */
export function useView(view: Pick<SettingsView, "settings" | "shortcut">) {
  i18n.use(view.settings.ui_language);
  const sc = view.shortcut;
  // Isolated left to right (U+2066 … U+2069), so "⌃+⇧+space" keeps its order inside Arabic text.
  const ltr = (s: string) => `\u2066${s}\u2069`;
  if (sc) i18n.defaults = { key: ltr(keysText(sc.caps)), command: ltr(capLabel(sc.command_caps[sc.command_caps.length - 1])) };
}

/** A notice from the engine in the app language (English text as fallback). */
export function noticeText(n: Notice): string {
  const key = `notice.${n.code}`;
  return n.code && has(key) ? t(key, { detail: n.detail ?? "" }) : n.message;
}

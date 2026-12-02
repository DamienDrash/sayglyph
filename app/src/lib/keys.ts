// Key caps of the dictation shortcut as the backend describes them
// (ShortcutView.caps): symbols such as "⌃", names such as "space", and
// "right ⌥" for one side of a modifier. Only the word "right" is translated.

import { i18n, t } from "./i18n.svelte";
import type { SettingsView } from "./types";

/** One cap for display, e.g. "right ⌥" → "rechts ⌥". */
export function capLabel(cap: string): string {
  return cap.startsWith("right ") ? t("keys.right", { key: cap.slice(6) }) : cap;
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
  if (sc) i18n.defaults = { key: keysText(sc.caps), command: capLabel(sc.command_caps[sc.command_caps.length - 1]) };
}

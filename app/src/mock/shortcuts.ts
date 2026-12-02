// Shortcut views for the browser preview (mirrors app/src-tauri shortcut_view
// for the presets and a few recorded examples; the real rules live in Rust).

import { IS_PC } from "../lib/platform";
import type { Shortcut, ShortcutView } from "../lib/types";

const v = (spec: string, shortcut: Shortcut, caps: string[], command: string, extra: Partial<ShortcutView> = {}): ShortcutView => ({
  shortcut,
  spec,
  caps,
  command_caps: [...caps, command],
  space_hands_free: shortcut.key === null,
  uses_fn: shortcut.modifiers.includes("fn"),
  swallows_key: shortcut.key !== null,
  can_swallow: true,
  conflict: null,
  ...extra,
});

const mac: ShortcutView[] = [
  v("fn", { modifiers: ["fn"], key: null }, ["fn"], "⌃"),
  v("right-opt", { modifiers: ["right_option"], key: null }, ["right ⌥"], "⌃"),
  v("right-cmd", { modifiers: ["right_command"], key: null }, ["right ⌘"], "⌃"),
  v("right-ctrl", { modifiers: ["right_control"], key: null }, ["right ⌃"], "⌥"),
  v("ctrl+opt", { modifiers: ["left_control", "left_option"], key: null }, ["⌃", "⌥"], "⇧"),
  v("ctrl+shift+space", { modifiers: ["left_control", "left_shift"], key: 49 }, ["⌃", "⇧", "space"], "⌥"),
];

/** Windows and Linux (`?platform=windows|linux`): right Ctrl first. */
const pc: ShortcutView[] = [
  v("right-ctrl", { modifiers: ["right_control"], key: null }, ["right Ctrl"], "Shift"),
  v("ctrl+opt", { modifiers: ["left_control", "left_option"], key: null }, ["Ctrl", "Alt"], "Shift"),
  v("ctrl+shift+space", { modifiers: ["left_control", "left_shift"], key: 49 }, ["Ctrl", "Shift", "Space"], "Alt"),
];

export const presets: ShortcutView[] = IS_PC ? pc : mac;

/** What "Record…" returns in the preview: ?record=spotlight shows a conflict. */
export function recorded(kind: string | null): ShortcutView {
  if (kind === "spotlight")
    return v("cmd+space", { modifiers: ["left_command"], key: 49 }, ["⌘", "space"], "⌃", { conflict: { kind: "system", detail: "Spotlight" } });
  return v("ctrl+opt+d", { modifiers: ["left_control", "left_option"], key: 2 }, ["⌃", "⌥", "D"], "⇧");
}

/** The view for a saved shortcut (presets and the recorded examples). */
export function viewOf(s: Shortcut): ShortcutView {
  const same = (x: ShortcutView) => JSON.stringify(x.shortcut) === JSON.stringify(s);
  return structuredClone(presets.find(same) ?? [recorded(null), recorded("spotlight")].find(same) ?? presets[0]);
}

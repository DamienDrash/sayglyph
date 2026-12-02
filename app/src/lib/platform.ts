// The desktop the app runs on. Texts that name macOS, the menu bar, System
// Settings or ⌘ have overrides for Windows and Linux in the locale files:
// `windows.<key>` / `linux.<key>`, then `pc.<key>` (both), then `<key>`.
//
// Known before the first IPC call from the web view's user agent (WebView2
// says "Windows", WebKitGTK "Linux"/"X11"), so the first paint is right.
// The mock preview takes `?platform=windows|linux|macos`.

export type Platform = "macos" | "windows" | "linux";

function detect(): Platform {
  if (typeof location !== "undefined") {
    const p = new URLSearchParams(location.search).get("platform");
    if (p === "macos" || p === "windows" || p === "linux") return p;
  }
  const ua = typeof navigator !== "undefined" ? navigator.userAgent : "";
  if (/Windows/i.test(ua)) return "windows";
  if (/Linux|X11|CrOS|FreeBSD/i.test(ua) && !/Android/i.test(ua)) return "linux";
  return "macos";
}

export const PLATFORM: Platform = detect();

/** Windows or Linux: no fn key, Ctrl+V, tray instead of menu bar. */
export const IS_PC = PLATFORM !== "macos";

/** The modifier of the app's own shortcuts as shown on key caps: "⌘" or "Ctrl+". */
export const MOD = IS_PC ? "Ctrl+" : "⌘";

/** The same modifier for `aria-keyshortcuts` ("Meta+1", "Control+1"). */
export const ARIA_MOD = IS_PC ? "Control" : "Meta";

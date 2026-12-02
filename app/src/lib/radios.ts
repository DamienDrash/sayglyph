// Keyboard model of a radio group (WAI-ARIA APG "Radio Group"): the group is
// one tab stop – the checked radio, or the first one if none is checked –
// and the arrow keys move the choice (selection follows focus), Home and End
// jump to the ends. Left and right follow the reading direction, so in a
// right-to-left layout the left arrow goes to the next radio.
//
// Use on the element with role="radiogroup" whose radios are buttons with
// role="radio" and aria-checked (the segmented controls).

const RADIO = '[role="radio"]';

export function radioGroup(node: HTMLElement) {
  const radios = () => [...node.querySelectorAll<HTMLElement>(RADIO)];
  const enabled = (r: HTMLElement) => !(r as HTMLButtonElement).disabled && r.getAttribute("aria-disabled") !== "true";

  /** Roving tabindex: only the checked (or first enabled) radio is tabbable. */
  function sync() {
    const all = radios();
    const stop = all.find((r) => r.getAttribute("aria-checked") === "true" && enabled(r)) ?? all.find(enabled);
    for (const r of all) {
      const want = r === stop ? "0" : "-1";
      if (r.getAttribute("tabindex") !== want) r.setAttribute("tabindex", want);
    }
  }

  function onKey(e: KeyboardEvent) {
    if (e.altKey || e.ctrlKey || e.metaKey) return;
    const all = radios().filter(enabled);
    const i = all.indexOf(document.activeElement as HTMLElement);
    if (i < 0 || !all.length) return;
    const rtl = getComputedStyle(node).direction === "rtl";
    let next: number;
    switch (e.key) {
      case "ArrowDown":
        next = i + 1;
        break;
      case "ArrowUp":
        next = i - 1;
        break;
      case "ArrowRight":
        next = rtl ? i - 1 : i + 1;
        break;
      case "ArrowLeft":
        next = rtl ? i + 1 : i - 1;
        break;
      case "Home":
        next = 0;
        break;
      case "End":
        next = all.length - 1;
        break;
      default:
        return;
    }
    e.preventDefault();
    const target = all[(next + all.length) % all.length];
    target.focus();
    // Selection follows focus; the component updates aria-checked.
    if (target.getAttribute("aria-checked") !== "true") target.click();
  }

  sync();
  const mo = new MutationObserver(sync);
  mo.observe(node, { subtree: true, childList: true, attributes: true, attributeFilter: ["aria-checked", "disabled"] });
  node.addEventListener("keydown", onKey);
  return {
    destroy() {
      mo.disconnect();
      node.removeEventListener("keydown", onKey);
    },
  };
}

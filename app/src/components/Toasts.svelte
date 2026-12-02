<script lang="ts">
  import { CircleCheck, X } from "../lib/icons";
  import { app } from "../lib/app.svelte";
  import { t } from "../lib/i18n.svelte";
</script>

<!-- Glass pills bottom right (DESIGN-LANGUAGE §10): info with a green tick,
     warnings and errors with a dot and a word. Screen readers get the texts
     from two live regions that are always present: info politely, warnings
     and errors at once (role="alert"). The pills stay while hovered or
     focused. -->
<div class="sr-only" role="status">
  {#each app.toasts.filter((x) => x.kind === "info") as toast (toast.id)}<p>{toast.text}</p>{/each}
</div>
<div class="sr-only" role="alert">
  {#each app.toasts.filter((x) => x.kind !== "info") as toast (toast.id)}<p>{toast.kind === "error" ? t("toast.error") : t("toast.warning")} {toast.text}</p>{/each}
</div>
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="toasts"
  onmouseenter={() => app.holdToasts(true)}
  onmouseleave={() => app.holdToasts(false)}
  onfocusin={() => app.holdToasts(true)}
  onfocusout={(e) => {
    if (!(e.currentTarget as HTMLElement).contains(e.relatedTarget as Node | null)) app.holdToasts(false);
  }}
>
  {#each app.toasts as toast (toast.id)}
    <div class="toast pop" class:error={toast.kind === "error"}>
      {#if toast.kind === "info"}
        <span class="ok" aria-hidden="true"><CircleCheck size={18} /></span>
      {:else}
        <span class="dot" class:err={toast.kind === "error"} class:warn={toast.kind === "warning"} aria-hidden="true"></span>
      {/if}
      <span class="text" aria-hidden="true">
        {#if toast.kind === "error"}<strong>{t("toast.error")}</strong>{" "}{:else if toast.kind === "warning"}<strong>{t("toast.warning")}</strong>{" "}{/if}{toast.text}
      </span>
      <button class="x" type="button" aria-label={t("toast.dismissText", { text: toast.text })} onclick={() => app.dismiss(toast.id)}><X size={14} aria-hidden="true" /></button>
    </div>
  {/each}
</div>

<style>
  .toasts {
    position: fixed;
    inset-inline-end: 20px;
    bottom: 20px;
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    gap: 8px;
    z-index: 50;
    max-width: 440px;
  }
  .toast {
    display: flex;
    gap: 10px;
    align-items: center;
    border-radius: var(--r-l);
    padding: 8px 8px 8px 14px;
    font-size: 13px;
    animation: in var(--t-base) var(--ease-out) both;
  }
  @keyframes in {
    from {
      opacity: 0;
      transform: translateY(6px);
    }
  }
  .ok {
    display: inline-flex;
    color: var(--ok);
    flex: none;
  }
  .dot {
    width: 8px;
    height: 8px;
  }
  .err {
    background: var(--danger);
  }
  .warn {
    background: var(--accent);
  }
  .text {
    flex: 1;
  }
  .x {
    width: 24px;
    min-height: 24px;
    padding: 0;
    box-shadow: none;
    color: var(--text-2);
    flex: none;
  }
</style>

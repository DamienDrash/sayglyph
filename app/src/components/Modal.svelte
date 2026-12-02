<script lang="ts">
  import type { Snippet } from "svelte";
  import { X } from "../lib/icons";
  import { t } from "../lib/i18n.svelte";

  interface Props {
    open: boolean;
    title: string;
    wide?: boolean;
    onclose?: () => void;
    children: Snippet;
    footer?: Snippet;
  }

  let { open = $bindable(), title, wide = false, onclose, children, footer }: Props = $props();
  let dialog: HTMLDialogElement | undefined = $state();
  const titleId = `modal-${Math.random().toString(36).slice(2)}`;

  $effect(() => {
    if (!dialog) return;
    if (open && !dialog.open) dialog.showModal();
    if (!open && dialog.open) dialog.close();
  });

  function close() {
    open = false;
    onclose?.();
  }
</script>

<!-- Native <dialog>: focus trap, Esc to close and inert background come for free. -->
<dialog bind:this={dialog} class="smoke on-glass" class:wide aria-labelledby={titleId} onclose={close}>
  {#if open}
    <header>
      <h2 id={titleId}>{title}</h2>
      <button class="ghost" type="button" aria-label={t("common.close")} onclick={close}><X size={16} aria-hidden="true" /></button>
    </header>
    <div class="body">
      {@render children()}
    </div>
    {#if footer}
      <footer class="actions">
        {@render footer()}
      </footer>
    {/if}
  {/if}
</dialog>

<style>
  /* Smoked glass dialog (R4, docs/DESIGN-LANGUAGE.md §6.7). The content is
     light text on dark glass in both themes; form controls inside keep
     their own light surfaces. */
  dialog {
    color: var(--glass-text);
    border-radius: var(--r-glass);
    padding: 0;
    width: min(520px, calc(100vw - 48px));
    max-height: calc(100vh - 64px);
    overflow: auto;
  }
  dialog[open] {
    animation: pop var(--t-slow) var(--ease-out);
  }
  @keyframes pop {
    from {
      opacity: 0;
      transform: translateY(8px) scale(0.98);
      filter: blur(6px);
    }
  }
  dialog.wide {
    width: min(860px, calc(100vw - 48px));
  }
  dialog::backdrop {
    background: rgba(6, 9, 18, 0.45);
    backdrop-filter: blur(8px);
    -webkit-backdrop-filter: blur(8px);
  }
  header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 12px;
    padding: 22px 24px 6px;
  }
  h2 {
    margin: 0;
    font-size: 22px;
    font-weight: 600;
    letter-spacing: -0.02em;
  }
  header button {
    width: 32px;
    min-height: 32px;
    padding: 0;
    border-radius: 50%;
    background: rgba(255, 255, 255, 0.08);
    border: 1px solid var(--glass-rim);
    color: var(--glass-text);
  }
  .body {
    padding: 12px 24px 18px;
  }
  .body :global(p) {
    color: var(--glass-text);
  }
  footer {
    justify-content: flex-end;
    padding: 4px 24px 22px;
  }
</style>

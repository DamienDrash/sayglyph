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
<dialog bind:this={dialog} class="pop" class:wide aria-labelledby={titleId} onclose={close}>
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
  /* A plain sheet: the window's own surface, a hairline and a soft shadow. */
  dialog {
    color: var(--text);
    border: 0;
    border-radius: var(--r-l);
    padding: 0;
    width: min(520px, calc(100vw - 48px));
    max-height: calc(100vh - 64px);
    overflow: auto;
  }
  dialog[open] {
    animation: pop var(--t-base) var(--ease-out);
  }
  @keyframes pop {
    from {
      opacity: 0;
      transform: translateY(6px);
    }
  }
  dialog.wide {
    width: min(820px, calc(100vw - 48px));
  }
  dialog::backdrop {
    background: var(--scrim);
  }
  header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 12px;
    padding: 20px 24px 4px;
  }
  h2 {
    margin: 0;
    font-size: 17px;
    font-weight: 600;
    color: var(--text);
  }
  header button {
    width: 28px;
    min-height: 28px;
    padding: 0;
    color: var(--text-2);
  }
  .body {
    padding: 12px 24px 18px;
  }
  footer {
    justify-content: flex-end;
    padding: 4px 24px 20px;
  }
</style>

<script lang="ts">
  import { t } from "../preferences.svelte";
  import { fly } from "svelte/transition";
  import type { ToastMessage } from "../types";

  let {
    toasts,
    onDismiss,
  }: {
    toasts: ToastMessage[];
    onDismiss: (id: number) => void;
  } = $props();

  function runAction(toast: ToastMessage) {
    const action = toast.action;
    if (action) {
      action.run();
      onDismiss(toast.id);
    }
  }
</script>

<div class="toast-stack" aria-live="polite">
  {#each toasts as toast (toast.id)}
    <div
      class="toast"
      data-kind={toast.kind}
      role={toast.kind === "error" ? "alert" : "status"}
      transition:fly={{ y: 10, duration: 160 }}
    >
      <span class="toast-mark" aria-hidden="true"></span>
      <p class="toast-message">{toast.message}</p>
      {#if toast.action}
        <button class="toast-action" onclick={() => runAction(toast)}>{toast.action.label}</button>
      {/if}
      <button class="toast-close" aria-label={t("dismissToast")} onclick={() => onDismiss(toast.id)}>×</button>
    </div>
  {/each}
</div>

<style>
  .toast-stack {
    position: fixed;
    inset-inline-end: 20px;
    bottom: 20px;
    z-index: 80;
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    gap: 8px;
    pointer-events: none;
  }

  .toast {
    display: flex;
    align-items: flex-start;
    gap: 10px;
    width: min(420px, calc(100vw - 40px));
    padding: 10px 12px;
    border: 1px solid var(--border);
    border-radius: 10px;
    background: var(--panel);
    box-shadow: var(--shadow);
    pointer-events: auto;
  }

  .toast-mark {
    width: 4px;
    align-self: stretch;
    border-radius: 999px;
    background: var(--text-faint);
    flex: 0 0 4px;
  }

  .toast[data-kind="success"] .toast-mark {
    background: var(--success);
  }

  .toast[data-kind="warning"] .toast-mark {
    background: var(--warning);
  }

  .toast[data-kind="error"] .toast-mark {
    background: var(--danger);
  }

  .toast-message {
    margin: 1px 0 0;
    flex: 1;
    font-size: 13px;
    line-height: 1.5;
    overflow-wrap: anywhere;
  }

  .toast-action {
    flex: 0 0 auto;
    margin-top: -1px;
    padding: 3px 9px;
    border: 1px solid var(--border-strong);
    border-radius: 6px;
    background: var(--bg);
    font-size: 12px;
    font-weight: 550;
    color: var(--text);
  }

  .toast-action:hover {
    background: var(--surface-hover);
  }

  .toast-close {
    flex: 0 0 auto;
    width: 22px;
    height: 22px;
    margin-top: -2px;
    border: none;
    border-radius: 5px;
    background: transparent;
    color: var(--text-faint);
    font-size: 15px;
    line-height: 1;
  }

  .toast-close:hover {
    background: var(--surface-hover);
    color: var(--text);
  }
</style>

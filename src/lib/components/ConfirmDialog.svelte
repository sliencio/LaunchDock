<script lang="ts">
  import { dismissOnBackdrop } from "../backdrop";
  import { localizedError, t } from "../preferences.svelte";

  let {
    title,
    message,
    confirmLabel,
    danger = false,
    onConfirm,
    onCancel,
  }: {
    title: string;
    message: string;
    confirmLabel?: string;
    danger?: boolean;
    onConfirm: () => Promise<void>;
    onCancel: () => void;
  } = $props();

  let busy = $state(false);
  let error = $state<string | null>(null);

  async function confirm() {
    if (busy) return;
    busy = true;
    error = null;
    try {
      await onConfirm();
      onCancel();
    } catch (err) {
      error = localizedError(err);
    } finally {
      busy = false;
    }
  }
</script>

<svelte:window
  onkeydown={(event) => {
    if (event.key === "Escape" && !event.isComposing && !busy) onCancel();
  }}
/>

<div
  class="overlay"
  role="presentation"
  use:dismissOnBackdrop={() => { if (!busy) onCancel(); }}
>
  <div
    class="dialog narrow"
    role="alertdialog"
    aria-modal="true"
    aria-labelledby="confirm-dialog-title"
    aria-describedby="confirm-dialog-message"
  >
    <div class="dialog-header">
      <h2 id="confirm-dialog-title" class="dialog-title">{title}</h2>
    </div>

    <div class="dialog-body">
      <p id="confirm-dialog-message" class="message">{message}</p>
      {#if error}
        <p class="form-error" role="alert">{error}</p>
      {/if}
    </div>

    <div class="dialog-footer">
      <button class="btn ghost" onclick={onCancel} disabled={busy}>{t("cancel")}</button>
      <button class="btn" class:danger onclick={confirm} disabled={busy}>
        {busy ? t("working") : confirmLabel ?? t("confirm")}
      </button>
    </div>
  </div>
</div>

<style>
  .narrow {
    width: min(420px, 100%);
  }

  .message {
    margin: 0;
    font-size: 13.5px;
    color: var(--text-muted);
    line-height: 1.6;
  }
</style>

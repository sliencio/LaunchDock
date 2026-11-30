<script lang="ts">
  import { friendlyError } from "../detect";

  let {
    title,
    label,
    value,
    submitLabel = "确定",
    onSubmit,
    onCancel,
  }: {
    title: string;
    label: string;
    value: string;
    submitLabel?: string;
    onSubmit: (value: string) => Promise<void>;
    onCancel: () => void;
  } = $props();

  // svelte-ignore state_referenced_locally
  let text = $state(value);
  let busy = $state(false);
  let error = $state<string | null>(null);
  let inputEl = $state<HTMLInputElement | null>(null);

  $effect(() => {
    inputEl?.focus();
    inputEl?.select();
  });

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    if (busy) return;
    if (!text.trim()) {
      error = "请填写名称";
      return;
    }
    busy = true;
    error = null;
    try {
      await onSubmit(text);
      onCancel();
    } catch (err) {
      error = friendlyError(err);
    } finally {
      busy = false;
    }
  }
</script>

<svelte:window
  onkeydown={(event) => {
    if (event.key === "Escape" && !busy) onCancel();
  }}
/>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="overlay"
  role="presentation"
  onclick={(event) => {
    if (event.target === event.currentTarget && !busy) onCancel();
  }}
>
  <div
    class="dialog narrow"
    role="dialog"
    aria-modal="true"
    aria-labelledby="prompt-dialog-title"
  >
    <form onsubmit={submit}>
      <div class="dialog-header">
      <h2 id="prompt-dialog-title" class="dialog-title">{title}</h2>
    </div>

    <div class="dialog-body">
      <div class="field">
        <label for="prompt-input">{label}</label>
        <input
          id="prompt-input"
          class="input"
          bind:this={inputEl}
          bind:value={text}
          autocomplete="off"
          maxlength="80"
        />
      </div>
      {#if error}
        <p class="form-error" role="alert">{error}</p>
      {/if}
    </div>

    <div class="dialog-footer">
      <button type="button" class="btn ghost" onclick={onCancel} disabled={busy}>取消</button>
      <button type="submit" class="btn primary" disabled={busy}>{busy ? "保存中…" : submitLabel}</button>
    </div>
    </form>
  </div>
</div>

<style>
  .narrow {
    width: min(400px, 100%);
  }

  .dialog > form {
    display: flex;
    flex-direction: column;
  }
</style>

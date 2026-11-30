<script lang="ts">
  import { dismissOnBackdrop } from "../backdrop";
  import type { Category, LinkInput, LinkItem, TargetKind } from "../types";
  import { guessKind, normalizeUrl, suggestName } from "../detect";
  import { localizedError, t } from "../preferences.svelte";
  import { open as openFileDialog } from "@tauri-apps/plugin-dialog";
  import KindIcon from "./KindIcon.svelte";

  let {
    mode,
    link,
    categories,
    initialCategoryId,
    onSubmit,
    onCancel,
  }: {
    mode: "create" | "edit";
    link: LinkItem | null;
    categories: Category[];
    initialCategoryId: string;
    onSubmit: (input: LinkInput) => Promise<void>;
    onCancel: () => void;
  } = $props();

  const kindOptions: TargetKind[] = ["url", "file", "directory", "app"];

  // svelte-ignore state_referenced_locally
  let name = $state(link?.name ?? "");
  // svelte-ignore state_referenced_locally
  let target = $state(link?.target ?? "");
  // svelte-ignore state_referenced_locally
  let args = $state(link?.args ?? "");
  // svelte-ignore state_referenced_locally
  let kind = $state<TargetKind>(link?.kind ?? "url");
  // svelte-ignore state_referenced_locally
  let categoryId = $state(link?.categoryId ?? initialCategoryId);
  // svelte-ignore state_referenced_locally
  let kindTouched = $state(Boolean(link));
  let busy = $state(false);
  let error = $state<string | null>(null);

  const isWindows = navigator.userAgent.includes("Windows");
  const isMac =
    typeof navigator !== "undefined" && navigator.userAgent.includes("Mac");

  function applyGuess() {
    if (kindTouched || mode === "edit") return;
    const guessed = guessKind(target);
    if (guessed) kind = guessed;
  }

  function suggestIfEmpty() {
    if (!name.trim() && target.trim()) {
      name = suggestName(target, kind);
    }
  }

  async function browse() {
    error = null;
    try {
      const selected = await openFileDialog({
        title: t("chooseTarget"),
        directory: kind === "directory" || (kind === "app" && isMac),
        multiple: false,
        filters:
          kind === "app" && isWindows
            ? [{ name: t("app"), extensions: ["exe", "lnk", "bat", "cmd", "com"] }]
            : undefined,
      });
      if (typeof selected === "string") {
        target = selected;
        if (!name.trim()) name = suggestName(selected, kind);
      }
    } catch (err) {
      error = localizedError(err, "invalidTarget");
    }
  }

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    if (busy) return;

    const trimmedTarget = target.trim();
    if (!trimmedTarget) {
      error = t("targetRequired");
      return;
    }

    const finalTarget =
      kind === "url" ? normalizeUrl(trimmedTarget) : trimmedTarget;
    const finalName = name.trim() || suggestName(finalTarget, kind);

    busy = true;
    error = null;
    try {
      await onSubmit({
        name: finalName,
        target: finalTarget,
        kind,
        categoryId,
        args: kind === "app" ? args.trim() : "",
      });
      onCancel();
    } catch (err) {
      error = localizedError(err, "invalidTarget");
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
    class="dialog"
    role="dialog"
    aria-modal="true"
    aria-labelledby="link-dialog-title"
  >
    <form onsubmit={submit}>
      <div class="dialog-header">
      <h2 id="link-dialog-title" class="dialog-title">
        {mode === "create" ? t("addLink") : t("editLink")}
      </h2>
    </div>

    <div class="dialog-body">
      <div class="kind-picker" role="group" aria-label={t("targetType")}>
        {#each kindOptions as option (option)}
          <button
            type="button"
            class="kind-option"
            class:selected={kind === option}
            aria-pressed={kind === option}
            onclick={() => {
              kind = option;
              kindTouched = true;
              suggestIfEmpty();
            }}
          >
            <KindIcon kind={option} size={15} />
            {t(option)}
          </button>
        {/each}
      </div>

      <div class="field">
        <label for="link-target">{t("target")}</label>
        <div class="target-row">
          <input
            id="link-target"
            class="input"
            bind:value={target}
            dir="ltr"
            placeholder={kind === "url" ? "https://example.com" : t("pathPlaceholder")}
            autocomplete="off"
            spellcheck="false"
            oninput={applyGuess}
            onblur={suggestIfEmpty}
          />
          {#if kind !== "url"}
            <button type="button" class="btn" onclick={browse} disabled={busy}>{t("browse")}</button>
          {/if}
        </div>
      </div>

      <div class="field">
        <label for="link-name">{t("name")}</label>
        <input
          id="link-name"
          class="input"
          bind:value={name}
          placeholder={t("namePlaceholder")}
          autocomplete="off"
        />
      </div>

      {#if kind === "app"}
        <div class="field">
          <label for="link-args">{t("launchArgs")} <span class="optional">{t("optional")}</span></label>
          <input
            id="link-args"
            class="input"
            bind:value={args}
            placeholder='--profile "Work"'
            dir="ltr"
            autocomplete="off"
            spellcheck="false"
          />
          <p class="field-hint">
            {t("argsHint")}
          </p>
        </div>
      {/if}

      <div class="field">
        <label for="link-category">{t("category")}</label>
        <select id="link-category" class="input select" bind:value={categoryId}>
          {#each categories as category (category.id)}
            <option value={category.id}>{category.name}</option>
          {/each}
        </select>
      </div>

      {#if error}
        <p class="form-error" role="alert">{error}</p>
      {/if}
    </div>

    <div class="dialog-footer">
      <button type="button" class="btn ghost" onclick={onCancel} disabled={busy}>{t("cancel")}</button>
      <button type="submit" class="btn primary" disabled={busy}>
        {busy ? t("saving") : t("save")}
      </button>
    </div>
    </form>
  </div>
</div>

<style>
  .dialog > form {
    display: flex;
    flex-direction: column;
  }

  .kind-picker {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 6px;
    padding: 4px;
    border: 1px solid var(--border);
    border-radius: 9px;
    background: var(--bg);
  }

  .kind-option {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 5px;
    padding: 6px 4px;
    overflow-wrap: anywhere;
    border: 1px solid transparent;
    border-radius: 6px;
    background: transparent;
    color: var(--text-muted);
    font-size: 12.5px;
    transition: background 0.15s ease, color 0.15s ease, border-color 0.15s ease;
  }

  .kind-option:hover {
    background: var(--surface-hover);
    color: var(--text);
  }

  .kind-option.selected {
    background: var(--panel);
    border-color: var(--border-strong);
    color: var(--text);
    box-shadow: var(--shadow-sm);
    font-weight: 550;
  }

  .target-row {
    display: flex;
    gap: 8px;
  }

  .target-row .input {
    flex: 1;
  }

  .optional {
    font-weight: 400;
    color: var(--text-faint);
  }

  .field-hint {
    margin: 0;
    font-size: 11.5px;
    line-height: 1.5;
    color: var(--text-faint);
  }
</style>

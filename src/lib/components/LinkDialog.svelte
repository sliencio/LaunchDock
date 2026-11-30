<script lang="ts">
  import type { Category, LinkInput, LinkItem, TargetKind } from "../types";
  import { friendlyError, guessKind, normalizeUrl, suggestName } from "../detect";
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

  const kindOptions: { value: TargetKind; label: string }[] = [
    { value: "url", label: "网址" },
    { value: "file", label: "文件" },
    { value: "directory", label: "文件夹" },
    { value: "app", label: "应用" },
  ];

  // The dialog mounts fresh for each open, so props intentionally seed state.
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
        title: "选择目标",
        directory: kind === "directory" || (kind === "app" && isMac),
        multiple: false,
        filters:
          kind === "app" && !isMac
            ? [{ name: "应用程序", extensions: ["exe", "lnk", "bat", "cmd", "com"] }]
            : undefined,
      });
      if (typeof selected === "string") {
        target = selected;
        if (!name.trim()) name = suggestName(selected, kind);
      }
    } catch (err) {
      error = friendlyError(err);
    }
  }

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    if (busy) return;

    const trimmedTarget = target.trim();
    if (!trimmedTarget) {
      error = "请填写目标";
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
    class="dialog"
    role="dialog"
    aria-modal="true"
    aria-labelledby="link-dialog-title"
  >
    <form onsubmit={submit}>
      <div class="dialog-header">
      <h2 id="link-dialog-title" class="dialog-title">
        {mode === "create" ? "添加链接" : "编辑链接"}
      </h2>
      <p class="dialog-subtitle">
        {mode === "create"
          ? "网址、文件、文件夹或应用都可以，点击条目即可打开。"
          : "修改目标、名称或所在分类。"}
      </p>
    </div>

    <div class="dialog-body">
      <div class="kind-picker" role="group" aria-label="目标类型">
        {#each kindOptions as option (option.value)}
          <button
            type="button"
            class="kind-option"
            class:selected={kind === option.value}
            aria-pressed={kind === option.value}
            onclick={() => {
              kind = option.value;
              kindTouched = true;
              suggestIfEmpty();
            }}
          >
            <KindIcon kind={option.value} size={15} />
            {option.label}
          </button>
        {/each}
      </div>

      <div class="field">
        <label for="link-target">目标</label>
        <div class="target-row">
          <input
            id="link-target"
            class="input"
            bind:value={target}
            placeholder={kind === "url" ? "https://example.com" : "选择或粘贴完整路径"}
            autocomplete="off"
            spellcheck="false"
            oninput={applyGuess}
            onblur={suggestIfEmpty}
          />
          {#if kind !== "url"}
            <button type="button" class="btn" onclick={browse} disabled={busy}>浏览…</button>
          {/if}
        </div>
      </div>

      <div class="field">
        <label for="link-name">名称</label>
        <input
          id="link-name"
          class="input"
          bind:value={name}
          placeholder="留空则自动使用目标名称"
          autocomplete="off"
        />
      </div>

      {#if kind === "app"}
        <div class="field">
          <label for="link-args">启动参数 <span class="optional">可选</span></label>
          <input
            id="link-args"
            class="input"
            bind:value={args}
            placeholder='例如 --profile work "C:\我的文档"'
            autocomplete="off"
            spellcheck="false"
          />
          <p class="field-hint">
            .exe 直接传递参数；.bat / .cmd 通过命令行执行；.lnk 会跟随其指向的程序判断。
          </p>
        </div>
      {/if}

      <div class="field">
        <label for="link-category">所在分类</label>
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
      <button type="button" class="btn ghost" onclick={onCancel} disabled={busy}>取消</button>
      <button type="submit" class="btn primary" disabled={busy}>
        {busy ? "保存中…" : "保存"}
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
    grid-template-columns: repeat(4, 1fr);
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

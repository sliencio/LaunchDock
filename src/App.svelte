<script lang="ts">
  import { onMount } from "svelte";
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import type {
    AppData,
    Category,
    DragState,
    LinkInput,
    LinkItem,
    ToastMessage,
  } from "./lib/types";
  import * as api from "./lib/api";
  import { friendlyError } from "./lib/detect";
  import CategorySidebar from "./lib/components/CategorySidebar.svelte";
  import LinkList from "./lib/components/LinkList.svelte";
  import LinkDialog from "./lib/components/LinkDialog.svelte";
  import PromptDialog from "./lib/components/PromptDialog.svelte";
  import ConfirmDialog from "./lib/components/ConfirmDialog.svelte";
  import Toasts from "./lib/components/Toasts.svelte";

  type LinkDialogState = {
    mode: "create" | "edit";
    link: LinkItem | null;
    categoryId: string;
  };

  type PromptState = {
    title: string;
    label: string;
    value: string;
    submitLabel: string;
    action: (value: string) => Promise<void>;
  };

  type ConfirmState = {
    title: string;
    message: string;
    confirmLabel: string;
    danger: boolean;
    action: () => Promise<void>;
  };

  let data = $state<AppData | null>(null);
  let loading = $state(true);
  let loadError = $state<string | null>(null);
  let selectedId = $state("");
  let toasts = $state<ToastMessage[]>([]);
  let toastSeq = 0;
  let linkDialog = $state<LinkDialogState | null>(null);
  let prompt = $state<PromptState | null>(null);
  let confirmation = $state<ConfirmState | null>(null);
  let dragging = $state<DragState | null>(null);
  let dropActive = $state(false);

  const categories = $derived(data?.categories ?? []);
  const links = $derived(data?.links ?? []);
  const selected = $derived(
    categories.find((category) => category.id === selectedId) ??
      categories[0] ??
      null,
  );
  const currentLinks = $derived(
    selected ? links.filter((link) => link.categoryId === selected.id) : [],
  );

  function pushToast(
    kind: ToastMessage["kind"],
    message: string,
    action?: ToastMessage["action"],
  ) {
    const id = ++toastSeq;
    toasts = [...toasts, { id, kind, message, action }];
    if (kind !== "error" || !action) {
      setTimeout(() => dismissToast(id), kind === "error" ? 9000 : 4200);
    }
  }

  function dismissToast(id: number) {
    toasts = toasts.filter((toast) => toast.id !== id);
  }

  function inTauri(): boolean {
    return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
  }

  async function load() {
    loading = true;
    loadError = null;

    if (!inTauri()) {
      loadError =
        "请在 Tauri 桌面窗口中运行 LaunchDock：使用 npm run tauri dev，而不是直接在浏览器中打开页面。";
      loading = false;
      return;
    }

    try {
      const result = await api.loadData();
      data = result.data;
      selectedId = result.data.defaultCategoryId;
      if (result.warning) pushToast("warning", result.warning);
    } catch (error) {
      loadError = friendlyError(error);
    } finally {
      loading = false;
    }
  }

  onMount(() => {
    void load();
    if (!inTauri()) return;

    let disposed = false;
    let stop: (() => void) | undefined;

    void getCurrentWebview()
      .onDragDropEvent((event) => {
        const payload = event.payload;
        if (payload.type === "enter" || payload.type === "over") {
          dropActive = true;
        } else if (payload.type === "leave") {
          dropActive = false;
        } else if (payload.type === "drop") {
          dropActive = false;
          if (payload.paths.length > 0) void importPaths(payload.paths);
        }
      })
      .then((unlisten) => {
        if (disposed) unlisten();
        else stop = unlisten;
      })
      .catch((error) => {
        console.error("无法监听系统拖放事件：", error);
      });

    return () => {
      disposed = true;
      stop?.();
    };
  });

  // Keep the selection valid after categories change.
  $effect(() => {
    const list = categories;
    if (list.length === 0) return;
    if (!list.some((category) => category.id === selectedId)) {
      selectedId = list.some((category) => category.id === data?.defaultCategoryId)
        ? data!.defaultCategoryId
        : list[0].id;
    }
  });

  function addCategory() {
    prompt = {
      title: "新建分类",
      label: "分类名称",
      value: "",
      submitLabel: "创建",
      action: async (value) => {
        const result = await api.createCategory(value);
        data = result.data;
        selectedId = result.id;
        pushToast("success", `已创建分类「${value.trim()}」`);
      },
    };
  }

  function renameCategory(category: Category) {
    prompt = {
      title: "重命名分类",
      label: "分类名称",
      value: category.name,
      submitLabel: "保存",
      action: async (value) => {
        data = await api.renameCategory(category.id, value);
        pushToast("success", "分类已重命名");
      },
    };
  }

  function deleteCategory(category: Category) {
    if (!data) return;
    const count = data.links.filter(
      (link) => link.categoryId === category.id,
    ).length;
    const fallback = data.categories.find(
      (item) => item.id === data!.defaultCategoryId,
    );
    const message =
      count === 0
        ? `分类「${category.name}」是空的，删除后不可撤销。`
        : `分类「${category.name}」中的 ${count} 个条目将移动到「${fallback?.name ?? "默认分类"}」分类。`;

    confirmation = {
      title: "删除分类",
      message,
      confirmLabel: "删除分类",
      danger: true,
      action: async () => {
        const next = await api.deleteCategory(category.id);
        data = next;
        if (selectedId === category.id) selectedId = next.defaultCategoryId;
        pushToast("success", `已删除分类「${category.name}」`);
      },
    };
  }

  function moveCategory(category: Category, offset: number) {
    void apply(() => api.moveCategory(category.id, offset));
  }

  function addLink() {
    if (!data) return;
    linkDialog = {
      mode: "create",
      link: null,
      categoryId: selected?.id ?? data.defaultCategoryId,
    };
  }

  function editLink(link: LinkItem) {
    linkDialog = { mode: "edit", link, categoryId: link.categoryId };
  }

  function deleteLink(link: LinkItem) {
    confirmation = {
      title: "删除条目",
      message: `删除「${link.name}」？此操作不可撤销。`,
      confirmLabel: "删除条目",
      danger: true,
      action: async () => {
        data = await api.deleteLink(link.id);
        pushToast("success", `已删除「${link.name}」`);
      },
    };
  }

  function moveLink(link: LinkItem, offset: number) {
    void apply(() => api.moveLink(link.id, offset));
  }

  function startLinkDrag(link: LinkItem) {
    dragging = { type: "link", id: link.id };
  }

  function startCategoryDrag(category: Category) {
    dragging = { type: "category", id: category.id };
  }

  function endDrag() {
    dragging = null;
  }

  function placeLinkAt(categoryId: string, index: number) {
    const drag = dragging;
    if (!drag || drag.type !== "link") return;
    dragging = null;
    void apply(() => api.placeLink(drag.id, categoryId, index));
  }

  function dropLinkOnCategory(categoryId: string) {
    if (!data) return;
    const drag = dragging;
    if (!drag || drag.type !== "link") return;
    const index = data.links.filter(
      (link) => link.categoryId === categoryId && link.id !== drag.id,
    ).length;
    dragging = null;
    void apply(() => api.placeLink(drag.id, categoryId, index));
  }

  function placeCategoryAt(index: number) {
    const drag = dragging;
    if (!drag || drag.type !== "category") return;
    dragging = null;
    void apply(() => api.placeCategory(drag.id, index));
  }

  async function importPaths(paths: string[]) {
    if (!data || !selected) return;
    const categoryId = selected.id;
    const categoryName = selected.name;

    try {
      const result = await api.importPaths(categoryId, paths);
      data = result.data;

      if (result.added > 0) {
        pushToast("success", `已添加 ${result.added} 个条目到「${categoryName}」`);
      }
      if (result.skipped.length > 0) {
        const first = result.skipped[0];
        const rest =
          result.skipped.length > 1
            ? `（另有 ${result.skipped.length - 1} 个）`
            : "";
        pushToast(
          "warning",
          `${result.skipped.length} 个路径未添加：${first}${rest}`,
        );
      }
    } catch (error) {
      pushToast("error", friendlyError(error));
    }
  }

  async function openLink(link: LinkItem) {
    try {
      await api.openLink(link.id);
    } catch (error) {
      // Keep the reason visible and offer the fix: edit the target in place.
      pushToast("error", friendlyError(error), {
        label: "编辑目标",
        run: () => editLink(link),
      });
    }
  }

  async function apply(run: () => Promise<AppData>, success?: string) {
    try {
      data = await run();
      if (success) pushToast("success", success);
    } catch (error) {
      pushToast("error", friendlyError(error));
    }
  }

  async function saveLink(input: LinkInput) {
    if (!linkDialog) return;

    if (linkDialog.mode === "create") {
      const result = await api.createLink(input);
      data = result.data;
      selectedId = input.categoryId;
      pushToast("success", `已添加「${input.name}」`);
    } else if (linkDialog.link) {
      data = await api.updateLink(linkDialog.link.id, input);
      selectedId = input.categoryId;
      pushToast("success", `已保存「${input.name}」`);
    }

    linkDialog = null;
  }
</script>

{#if loading}
  <div class="splash">
    <div class="spinner" aria-hidden="true"></div>
    <p class="splash-note">正在载入保存的数据…</p>
  </div>
{:else if loadError}
  <div class="splash">
    <div class="splash-badge" aria-hidden="true">!</div>
    <h1>无法打开 LaunchDock</h1>
    <p class="splash-message">{loadError}</p>
    <button class="btn primary" onclick={load}>重试</button>
  </div>
{:else if data && selected}
  <div class="shell">
    <CategorySidebar
      {categories}
      {links}
      selectedId={selected.id}
      defaultCategoryId={data.defaultCategoryId}
      onSelect={(id) => (selectedId = id)}
      onAdd={addCategory}
      onRename={renameCategory}
      onDelete={deleteCategory}
      onMove={moveCategory}
      {dragging}
      onDragCategoryStart={startCategoryDrag}
      onDragEnd={endDrag}
      onPlaceCategory={placeCategoryAt}
      onDropLink={dropLinkOnCategory}
    />
    <main class="main">
      <LinkList
        category={selected}
        links={currentLinks}
        onAdd={addLink}
        onOpen={openLink}
        onEdit={editLink}
        onDelete={deleteLink}
        onMove={moveLink}
        {dragging}
        onDragLinkStart={startLinkDrag}
        onDragEnd={endDrag}
        onPlaceLink={placeLinkAt}
      />
    </main>
  </div>
{/if}

{#if dropActive}
  <div class="drop-overlay" aria-hidden="true">
    <div class="drop-card">
      <svg
        width="26"
        height="26"
        viewBox="0 0 24 24"
        fill="none"
        stroke="currentColor"
        stroke-width="1.6"
        stroke-linecap="round"
        stroke-linejoin="round"
      >
        <path d="M12 4v11" />
        <path d="m7.5 10.5 4.5 4.5 4.5-4.5" />
        <path d="M5 20h14" />
      </svg>
      <strong>松开以添加条目</strong>
      <span>添加到「{selected?.name ?? "当前分类"}」</span>
    </div>
  </div>
{/if}

{#if linkDialog && data}
  <LinkDialog
    mode={linkDialog.mode}
    link={linkDialog.link}
    categories={data.categories}
    initialCategoryId={linkDialog.categoryId}
    onSubmit={saveLink}
    onCancel={() => (linkDialog = null)}
  />
{/if}

{#if prompt}
  <PromptDialog
    title={prompt.title}
    label={prompt.label}
    value={prompt.value}
    submitLabel={prompt.submitLabel}
    onSubmit={prompt.action}
    onCancel={() => (prompt = null)}
  />
{/if}

{#if confirmation}
  <ConfirmDialog
    title={confirmation.title}
    message={confirmation.message}
    confirmLabel={confirmation.confirmLabel}
    danger={confirmation.danger}
    onConfirm={confirmation.action}
    onCancel={() => (confirmation = null)}
  />
{/if}

<Toasts {toasts} onDismiss={dismissToast} />

<style>
  .shell {
    display: flex;
    height: 100%;
  }

  .main {
    flex: 1;
    min-width: 0;
    height: 100%;
    background: var(--bg);
  }

  .splash {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 14px;
    height: 100%;
    padding: 40px;
    text-align: center;
  }

  .splash h1 {
    margin: 4px 0 0;
    font-size: 20px;
    font-weight: 650;
  }

  .spinner {
    width: 26px;
    height: 26px;
    border: 3px solid var(--border-strong);
    border-top-color: var(--accent);
    border-radius: 50%;
    animation: spin 0.8s linear infinite;
  }

  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }

  .splash-note {
    margin: 0;
    color: var(--text-muted);
    font-size: 13px;
  }

  .splash-badge {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 46px;
    height: 46px;
    border-radius: 50%;
    background: var(--danger-soft);
    color: var(--danger);
    font-size: 22px;
    font-weight: 700;
  }

  .splash-message {
    margin: 0;
    max-width: 520px;
    color: var(--text-muted);
    font-size: 13px;
    line-height: 1.6;
    overflow-wrap: anywhere;
    user-select: text;
  }

  .drop-overlay {
    position: fixed;
    inset: 0;
    z-index: 60;
    display: flex;
    align-items: center;
    justify-content: center;
    border: 2px dashed var(--accent);
    background: color-mix(in srgb, var(--accent) 14%, transparent);
    pointer-events: none;
  }

  .drop-card {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 6px;
    padding: 22px 32px;
    border: 1px solid var(--border);
    border-radius: 14px;
    background: var(--panel);
    box-shadow: var(--shadow);
    color: var(--text-muted);
    font-size: 12.5px;
  }

  .drop-card svg {
    color: var(--accent);
  }

  .drop-card strong {
    color: var(--text);
    font-size: 15px;
  }
</style>

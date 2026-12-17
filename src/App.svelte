<script lang="ts">
  import { onMount } from "svelte";
  import { getVersion } from "@tauri-apps/api/app";
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import type {
    AppData,
    Category,
    DragState,
    LinkArgsPatch,
    LinkInput,
    LinkItem,
    ToastMessage,
  } from "./lib/types";
  import * as api from "./lib/api";
  import { rememberCategory, restoreCategory } from "./lib/selected-category";
  import { localizedError, applyPreferences, currentLocale, observeSystemTheme, preferences, refreshSystemLocale, t } from "./lib/preferences.svelte";
  import CategorySidebar from "./lib/components/CategorySidebar.svelte";
  import LinkList from "./lib/components/LinkList.svelte";
  import LinkDialog from "./lib/components/LinkDialog.svelte";
  import PromptDialog from "./lib/components/PromptDialog.svelte";
  import ConfirmDialog from "./lib/components/ConfirmDialog.svelte";
  import SettingsDialog from "./lib/components/SettingsDialog.svelte";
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

  let version = $state("");
  let settingsOpen = $state(false);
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
  let dropCategory = $state<string | null>(null);

  const categories = $derived(data?.categories.map((category) => ({
    ...category,
    name: category.starter ? t(category.starter) : category.name,
  })) ?? []);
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
      loadError = t("desktopRequired");
      loading = false;
      return;
    }

    try {
      const result = await api.loadData();
      selectedId = restoreCategory(result.data);
      data = result.data;
      if (result.warning) pushToast("warning", localizedError(result.warning, "recovered"));
    } catch (error) {
      loadError = localizedError(error);
    } finally {
      loading = false;
    }
  }

  onMount(observeSystemTheme);

  onMount(() => {
    void load();
    if (!inTauri()) return;

    void getVersion().then((value) => (version = value)).catch(console.error);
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

  $effect(applyPreferences);

  $effect(() => {
    if (!inTauri()) return;
    void api.setCloseBehavior(preferences.minimizeOnClose, t("open"), t("quitApplication"))
      .catch((error) => pushToast("error", localizedError(error)));
  });

  // 分组变更后保留有效的选中项。
  $effect(() => {
    const list = categories;
    if (list.length === 0) return;
    if (!list.some((category) => category.id === selectedId)) {
      selectedId = list.some((category) => category.id === data?.defaultCategoryId)
        ? data!.defaultCategoryId
        : list[0].id;
    }
    rememberCategory(selectedId);
  });

  function checkCategoryName(value: string, exceptId?: string) {
    if (categories.some((item) => item.id !== exceptId && item.name === value.trim())) {
      throw new Error(t("duplicateCategory"), { cause: "duplicateCategory" });
    }
  }

  function addCategory() {
    prompt = {
      title: t("newCategory"),
      label: t("categoryName"),
      value: "",
      submitLabel: t("create"),
      action: async (value) => {
        checkCategoryName(value);
        const result = await api.createCategory(value);
        data = result.data;
        selectedId = result.id;
        pushToast("success", t("createdCategory"));
      },
    };
  }

  function renameCategory(category: Category) {
    prompt = {
      title: t("renameCategory"),
      label: t("categoryName"),
      value: category.name,
      submitLabel: t("save"),
      action: async (value) => {
        checkCategoryName(value, category.id);
        data = await api.renameCategory(category.id, value);
        pushToast("success", t("renamedCategory"));
      },
    };
  }

  function deleteCategory(category: Category) {
    if (!data) return;
    const count = data.links.filter(
      (link) => link.categoryId === category.id,
    ).length;
    const fallback = categories.find(
      (item) => item.id === data!.defaultCategoryId,
    );
    const message =
      count === 0
        ? t("deleteEmptyCategory", { name: category.name })
        : t("deleteFilledCategory", { name: category.name, fallback: fallback?.name ?? t("defaultTag") });

    confirmation = {
      title: t("deleteCategory"),
      message,
      confirmLabel: t("deleteCategory"),
      danger: true,
      action: async () => {
        const next = await api.deleteCategory(category.id);
        data = next;
        if (selectedId === category.id) selectedId = next.defaultCategoryId;
        pushToast("success", t("deletedCategory"));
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
      title: t("deleteLink"),
      message: t("deleteLinkConfirm", { name: link.name }),
      confirmLabel: t("deleteLink"),
      danger: true,
      action: async () => {
        data = await api.deleteLink(link.id);
        pushToast("success", t("deletedLink"));
      },
    };
  }

  function deleteSelectedLinks(ids: string[]) {
    confirmation = {
      title: t("deleteSelected"),
      message: t("deleteSelectedConfirm", { count: ids.length }),
      confirmLabel: t("deleteSelected"),
      danger: true,
      action: async () => {
        data = await api.deleteLinks(ids);
        pushToast("success", t("deletedSelected", { count: ids.length }));
      },
    };
  }

  async function moveSelectedLinks(ids: string[], categoryId: string) {
    try {
      data = await api.moveLinksToCategory(ids, categoryId);
      pushToast("success", t("movedSelected", { count: ids.length }));
      return true;
    } catch (error) {
      pushToast("error", localizedError(error));
      return false;
    }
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

  async function placeLinkAt(categoryId: string, index: number) {
    const drag = dragging;
    if (!drag || drag.type !== "link") return;
    dragging = null;
    await apply(() => api.placeLink(drag.id, categoryId, index));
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
    try {
      const result = await api.importPaths(categoryId, paths);
      data = result.data;

      if (result.added > 0) {
        pushToast("success", t("importedCount", { count: result.added }));
      }
      if (result.skipped.length > 0) {
        const summary = t("skippedCount", { count: result.skipped.length });
        console.warn(...result.skipped);
        pushToast("warning", currentLocale() === "zh-CN"
          ? summary + " " + result.skipped[0]
          : summary);
      }
    } catch (error) {
      pushToast("error", localizedError(error));
    }
  }

  async function openLink(link: LinkItem) {
    try {
      await api.openLink(link.id);
    } catch (error) {
      pushToast("error", localizedError(error, "openFailed"), {
        label: t("editLink"),
        run: () => editLink(link),
      });
    }
  }

  async function revealLink(link: LinkItem) {
    try {
      await api.revealLink(link.id);
    } catch (error) {
      pushToast("error", localizedError(error, "revealFailed"));
    }
  }

  async function copyTarget(link: LinkItem) {
    try {
      await navigator.clipboard.writeText(link.target);
      pushToast("success", t("copied"));
    } catch (error) {
      console.error(error);
      pushToast("error", t("copyFailed"));
    }
  }

  function handleContextMenu(event: MouseEvent) {
    const target = event.target;
    if (target instanceof Element && target.closest("input, textarea, [contenteditable='true']")) return;
    event.preventDefault();
  }

  async function apply(run: () => Promise<AppData>, success?: string) {
    try {
      data = await run();
      if (success) pushToast("success", success);
    } catch (error) {
      pushToast("error", localizedError(error));
    }
  }

  async function updateLinkArgs(id: string, patch: LinkArgsPatch) {
    data = await api.updateLinkArgs(id, patch);
  }

  async function saveLink(input: LinkInput) {
    if (!linkDialog) return;

    if (linkDialog.mode === "create") {
      const result = await api.createLink(input);
      data = result.data;
      selectedId = input.categoryId;
      pushToast("success", t("addedLink"));
    } else if (linkDialog.link) {
      data = await api.updateLink(linkDialog.link.id, input);
      selectedId = input.categoryId;
      pushToast("success", t("savedLink"));
    }

    linkDialog = null;
  }
</script>

<svelte:window oncontextmenu={handleContextMenu} onlanguagechange={refreshSystemLocale} />

{#if loading}
  <div class="splash">
    <div class="spinner" aria-hidden="true"></div>
    <p class="splash-note">{t("loading")}</p>
  </div>
{:else if loadError}
  <div class="splash">
    <div class="splash-badge" aria-hidden="true">!</div>
    <h1>{t("loadFailed")}</h1>
    <p class="splash-message">{loadError}</p>
    <button class="btn primary" onclick={load}>{t("retry")}</button>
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
      {version}
      {dropCategory}
      onSettings={() => (settingsOpen = true)}
    />
    <main class="main">
      {#key selected.id}
        <LinkList
          category={selected}
          {categories}
          onDeleteSelected={deleteSelectedLinks}
          onMoveSelected={moveSelectedLinks}
          links={currentLinks}
          onAdd={addLink}
          onOpen={openLink}
          onUpdateLinkArgs={updateLinkArgs}
          onReveal={revealLink}
          onCopy={copyTarget}
          onEdit={editLink}
          onDelete={deleteLink}
          onMove={moveLink}
          {dragging}
          onDragLinkStart={startLinkDrag}
          onDragEnd={endDrag}
          onPlaceLink={placeLinkAt}
          onDropLink={dropLinkOnCategory}
          bind:dropCategory
        />
      {/key}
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
      <strong>{t("dropLinks")}</strong>
      {#if selected}<span>{t("dropCategory", { name: selected.name })}</span>{/if}
    </div>
  </div>
{/if}

{#if linkDialog && data}
  <LinkDialog
    mode={linkDialog.mode}
    link={linkDialog.link}
    {categories}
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

{#if settingsOpen}
  <SettingsDialog onClose={() => (settingsOpen = false)} />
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

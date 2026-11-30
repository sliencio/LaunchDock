<script lang="ts">
  import type { Category, DragState, LinkItem } from "../types";
  import { adjustDropIndex } from "../detect";
  import { t } from "../preferences.svelte";
  import ActionIcon from "./ActionIcon.svelte";

  let {
    categories,
    links,
    selectedId,
    defaultCategoryId,
    onSelect,
    onAdd,
    onRename,
    onDelete,
    onMove,
    dragging,
    onDragCategoryStart,
    onDragEnd,
    onPlaceCategory,
    version,
    dropCategory,
    onSettings,
  }: {
    categories: Category[];
    links: LinkItem[];
    selectedId: string;
    defaultCategoryId: string;
    onSelect: (id: string) => void;
    onAdd: () => void;
    onRename: (category: Category) => void;
    onDelete: (category: Category) => void;
    onMove: (category: Category, offset: number) => void;
    dragging: DragState | null;
    onDragCategoryStart: (category: Category) => void;
    onDragEnd: () => void;
    onPlaceCategory: (index: number) => void;
    version: string;
    dropCategory: string | null;
    onSettings: () => void;
  } = $props();

  let overId = $state<string | null>(null);
  let dropSlot = $state<number | null>(null);

  const counts = $derived.by(() => {
    const map: Record<string, number> = {};
    for (const link of links) {
      map[link.categoryId] = (map[link.categoryId] ?? 0) + 1;
    }
    return map;
  });

  function slotAt(event: DragEvent, index: number): number {
    const rect = (event.currentTarget as HTMLElement).getBoundingClientRect();
    return event.clientY < rect.top + rect.height / 2 ? index : index + 1;
  }

  function resetDragUi() {
    overId = null;
    dropSlot = null;
  }

  function finishDrag() {
    resetDragUi();
    onDragEnd();
  }

  function handleDragStart(event: DragEvent, category: Category) {
    if (event.dataTransfer) {
      event.dataTransfer.setData("text/plain", category.id);
      event.dataTransfer.effectAllowed = "move";
    }
    resetDragUi();
    onDragCategoryStart(category);
  }

  function handleDragOver(event: DragEvent, category: Category, index: number) {
    if (dragging?.type !== "category") return;
    event.preventDefault();
    if (event.dataTransfer) event.dataTransfer.dropEffect = "move";
    overId = category.id;
    dropSlot = slotAt(event, index);
  }

  function handleDrop(event: DragEvent, index: number) {
    const drag = dragging;
    if (drag?.type !== "category") return;
    event.preventDefault();
    const from = categories.findIndex((item) => item.id === drag.id);
    onPlaceCategory(adjustDropIndex(from, slotAt(event, index)));
    resetDragUi();
  }

  function handleDragLeave(event: DragEvent, category: Category) {
    const next = event.relatedTarget as Node | null;
    if (next && (event.currentTarget as HTMLElement).contains(next)) return;
    if (overId === category.id) resetDragUi();
  }
</script>

<aside class="sidebar">
  <div class="brand">
    <div class="brand-mark" aria-hidden="true"><span></span><span></span><span></span></div>
    <div class="brand-text">
      <strong>LaunchDock</strong>
    </div>
  </div>

  <div class="section-head">
    <span>{t("categories")}</span>
    <button class="icon-btn" onclick={onAdd} title={t("newCategory")} aria-label={t("newCategory")}>
      <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round">
        <path d="M12 5v14M5 12h14" />
      </svg>
    </button>
  </div>

  <nav class="category-list" aria-label={t("categories")}>
    {#each categories as category, index (category.id)}
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div
        class="category-row"
        class:active={category.id === selectedId}
        class:dragging={dragging?.type === "category" && dragging.id === category.id}
        data-drop-category={category.id}
        class:drop-link={dropCategory === category.id && selectedId !== category.id}
        class:drop-above={dragging?.type === "category" &&
          overId === category.id &&
          dropSlot === index}
        class:drop-below={dragging?.type === "category" &&
          overId === category.id &&
          dropSlot === index + 1}
        draggable="true"
        ondragstart={(event) => handleDragStart(event, category)}
        ondragend={finishDrag}
        ondragover={(event) => handleDragOver(event, category, index)}
        ondrop={(event) => handleDrop(event, index)}
        ondragleave={(event) => handleDragLeave(event, category)}
      >
        <button
          class="category-main"
          onclick={() => onSelect(category.id)}
          aria-current={category.id === selectedId ? "true" : undefined}
        >
          <span class="category-dot" aria-hidden="true"></span>
          <span class="category-name">{category.name}</span>
          {#if category.id === defaultCategoryId}
            <span class="default-tag">{t("defaultTag")}</span>
          {/if}
          <span class="category-count">{counts[category.id] ?? 0}</span>
        </button>

        {#if category.id === selectedId}
          <div class="category-actions">
            <button class="icon-btn" title={t("renameCategory")} aria-label={t("renameCategory")} onclick={() => onRename(category)}>
              <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
                <path d="m15 5 4 4L8 20H4v-4Z" />
              </svg>
            </button>
            <button
              class="icon-btn"
              title={t("moveUp")}
              aria-label={t("moveUp")}
              disabled={index === 0}
              onclick={() => onMove(category, -1)}
            >
              <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
                <path d="m6 14 6-6 6 6" />
              </svg>
            </button>
            <button
              class="icon-btn"
              title={t("moveDown")}
              aria-label={t("moveDown")}
              disabled={index === categories.length - 1}
              onclick={() => onMove(category, 1)}
            >
              <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
                <path d="m6 10 6 6 6-6" />
              </svg>
            </button>
            {#if category.id !== defaultCategoryId}
              <button class="icon-btn danger" title={t("deleteCategory")} aria-label={t("deleteCategory")} onclick={() => onDelete(category)}>
                <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
                  <path d="M4 7h16M9.5 7V4.5h5V7M6.5 7l1 13h9l1-13M10 11v5M14 11v5" />
                </svg>
              </button>
            {/if}
          </div>
        {/if}
      </div>
    {/each}
  </nav>

  <div class="sidebar-footer">
    <button class="btn ghost settings-button" onclick={onSettings} type="button">
      <ActionIcon name="settings" size={16} />
      <span>{t("settings")}</span>
    </button>
    <span class="version" dir="ltr">{version ? `v${version}` : ""}</span>
  </div>
</aside>

<style>
  .sidebar {
    display: flex;
    flex-direction: column;
    width: 244px;
    flex: 0 0 244px;
    height: 100%;
    padding: 18px 12px 14px;
    background: var(--sidebar);
    border-inline-end: 1px solid var(--border);
  }

  .brand {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 0 8px 16px;
  }

  .brand-mark {
    display: flex;
    align-items: flex-end;
    justify-content: center;
    gap: 3px;
    width: 34px;
    height: 34px;
    padding-bottom: 8px;
    border-radius: 10px;
    background: linear-gradient(145deg, #5b6cff, #8a4bff);
    box-shadow: 0 4px 12px rgba(79, 99, 229, 0.35);
    flex: 0 0 34px;
  }

  .brand-mark span {
    width: 5px;
    height: 5px;
    border-radius: 50%;
    background: #fff;
  }

  .brand-mark span:nth-child(2) {
    width: 6px;
    height: 6px;
  }

  .brand-text {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }

  .brand-text strong {
    font-size: 15px;
    letter-spacing: 0.01em;
  }


  .section-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 4px 8px 6px 12px;
    font-size: 11.5px;
    font-weight: 600;
    letter-spacing: 0.08em;
    color: var(--text-faint);
  }

  .category-list {
    display: flex;
    flex-direction: column;
    gap: 2px;
    overflow-y: auto;
    flex: 1;
    margin: 0 -2px;
    padding: 0 2px;
  }

  .category-row {
    border-radius: 8px;
    transition: background 0.15s ease;
  }

  .category-row.active {
    background: var(--panel);
    box-shadow: var(--shadow-sm);
  }

  .category-row.dragging {
    opacity: 0.45;
  }

  .category-row.drop-link {
    background: var(--accent-soft);
    box-shadow: inset 0 0 0 1px var(--accent);
  }

  .category-row.drop-above {
    box-shadow: inset 0 2px 0 var(--accent);
  }

  .category-row.drop-below {
    box-shadow: inset 0 -2px 0 var(--accent);
  }

  .category-main {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 100%;
    padding: 9px 10px;
    border: none;
    border-radius: 8px;
    background: transparent;
    text-align: start;
  }

  .category-row.active .category-main {
    padding-bottom: 5px;
  }

  .category-dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--border-strong);
    flex: 0 0 7px;
    transition: background 0.15s ease;
  }

  .category-row.active .category-dot {
    background: var(--accent);
  }

  .category-name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-weight: 450;
  }

  .category-row.active .category-name {
    font-weight: 600;
  }

  .default-tag {
    font-size: 10px;
    font-weight: 600;
    color: var(--accent);
    background: var(--accent-soft);
    border-radius: 4px;
    padding: 1px 4px;
    flex: 0 0 auto;
  }

  .category-count {
    min-width: 18px;
    text-align: end;
    font-size: 11.5px;
    color: var(--text-faint);
    font-variant-numeric: tabular-nums;
  }

  .category-actions {
    display: flex;
    justify-content: flex-end;
    gap: 2px;
    padding: 0 6px 5px;
  }

  .sidebar-footer {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
    padding: 12px 12px 4px;
    font-size: 11.5px;
    color: var(--text-faint);
  }

  .settings-button {
    padding-inline: 6px;
    min-width: 0;
  }
  .settings-button span {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .version {
    color: var(--text-muted);
    font-variant-numeric: tabular-nums;
  }
</style>

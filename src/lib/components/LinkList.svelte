<script lang="ts">
  import type { Category, DragState, LinkItem } from "../types";
  import { adjustDropIndex, kindLabels } from "../detect";
  import KindIcon from "./KindIcon.svelte";

  let {
    category,
    links,
    onAdd,
    onOpen,
    onEdit,
    onDelete,
    onMove,
    dragging,
    onDragLinkStart,
    onDragEnd,
    onPlaceLink,
  }: {
    category: Category | null;
    links: LinkItem[];
    onAdd: () => void;
    onOpen: (link: LinkItem) => void;
    onEdit: (link: LinkItem) => void;
    onDelete: (link: LinkItem) => void;
    onMove: (link: LinkItem, offset: number) => void;
    dragging: DragState | null;
    onDragLinkStart: (link: LinkItem) => void;
    onDragEnd: () => void;
    onPlaceLink: (categoryId: string, index: number) => void;
  } = $props();

  let dropIndex = $state<number | null>(null);

  function slotAt(event: DragEvent, index: number): number {
    const rect = (event.currentTarget as HTMLElement).getBoundingClientRect();
    return event.clientY < rect.top + rect.height / 2 ? index : index + 1;
  }

  function clearDragUi() {
    dropIndex = null;
    onDragEnd();
  }

  function handleDragStart(event: DragEvent, link: LinkItem) {
    if (event.dataTransfer) {
      event.dataTransfer.setData("text/plain", link.id);
      event.dataTransfer.effectAllowed = "move";
    }
    dropIndex = null;
    onDragLinkStart(link);
  }

  function handleDragOver(event: DragEvent, index: number) {
    if (dragging?.type !== "link") return;
    event.preventDefault();
    if (event.dataTransfer) event.dataTransfer.dropEffect = "move";
    dropIndex = slotAt(event, index);
  }

  function handleDrop(event: DragEvent, index: number) {
    const drag = dragging;
    if (!drag || drag.type !== "link" || !category) return;
    event.preventDefault();

    const raw = slotAt(event, index);
    const from = links.findIndex((item) => item.id === drag.id);
    const target = Math.max(
      0,
      Math.min(adjustDropIndex(from, raw), links.length - (from >= 0 ? 1 : 0)),
    );
    dropIndex = null;

    if (from === target) {
      onDragEnd();
      return;
    }
    onPlaceLink(category.id, target);
  }

  function handleAreaDragOver(event: DragEvent) {
    if (dragging?.type !== "link") return;
    const element = event.target as HTMLElement | null;
    if (element?.closest(".link-row")) return;
    event.preventDefault();
    dropIndex = links.length;
  }

  function handleAreaDrop(event: DragEvent) {
    const drag = dragging;
    if (!drag || drag.type !== "link" || !category) return;
    const element = event.target as HTMLElement | null;
    if (element?.closest(".link-row")) return;
    event.preventDefault();

    const from = links.findIndex((item) => item.id === drag.id);
    const target = Math.max(0, links.length - 1);
    dropIndex = null;

    if (from === -1 || from === target) {
      onDragEnd();
      return;
    }
    onPlaceLink(category.id, target);
  }

  function handleAreaDragLeave(event: DragEvent) {
    const next = event.relatedTarget as Node | null;
    if (next && (event.currentTarget as HTMLElement).contains(next)) return;
    dropIndex = null;
  }
</script>

<section class="content">
  <header class="toolbar">
    <div class="heading">
      <h2>{category?.name ?? "分类"}</h2>
      <p>{links.length === 0 ? "还没有条目" : `${links.length} 个条目`}</p>
    </div>
    <button class="btn primary" onclick={onAdd}>
      <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round">
        <path d="M12 5v14M5 12h14" />
      </svg>
      添加链接
    </button>
  </header>

  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    class="list-area"
    ondragover={handleAreaDragOver}
    ondrop={handleAreaDrop}
    ondragleave={handleAreaDragLeave}
  >
    {#if links.length === 0}
      <div class="empty">
        <div class="empty-art"><KindIcon kind="app" size={30} /></div>
        <h3>这个分类还是空的</h3>
        <p>添加网址、文件、文件夹或应用，之后点击即可打开。</p>
        <button class="btn primary" onclick={onAdd}>添加第一个链接</button>
      </div>
    {:else}
      <ul class="link-list" class:drop-at-end={dropIndex === links.length}>
        {#each links as link, index (link.id)}
          <li
            class="link-row"
            class:dragging={dragging?.type === "link" && dragging.id === link.id}
            class:drop-above={dropIndex === index}
            draggable="true"
            ondragstart={(event) => handleDragStart(event, link)}
            ondragend={clearDragUi}
            ondragover={(event) => handleDragOver(event, index)}
            ondrop={(event) => handleDrop(event, index)}
          >
            <button class="link-main" onclick={() => onOpen(link)} title={`打开「${link.name}」`}>
              <span class="kind-icon" data-kind={link.kind}><KindIcon kind={link.kind} /></span>
              <span class="link-text">
                <span class="link-name">{link.name}</span>
                <span
                  class="link-target"
                  title={link.args ? `${link.target} ${link.args}` : link.target}
                >
                  {link.target}{#if link.args}<span class="link-args"> {link.args}</span>{/if}
                </span>
              </span>
              <span class="kind-chip">{kindLabels[link.kind]}</span>
            </button>

            <div class="link-actions">
              <button
                class="icon-btn"
                title="上移"
                aria-label="上移条目"
                disabled={index === 0}
                onclick={() => onMove(link, -1)}
              >
                <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
                  <path d="m6 14 6-6 6 6" />
                </svg>
              </button>
              <button
                class="icon-btn"
                title="下移"
                aria-label="下移条目"
                disabled={index === links.length - 1}
                onclick={() => onMove(link, 1)}
              >
                <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
                  <path d="m6 10 6 6 6-6" />
                </svg>
              </button>
              <button class="icon-btn" title="编辑" aria-label="编辑条目" onclick={() => onEdit(link)}>
                <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
                  <path d="m15 5 4 4L8 20H4v-4Z" />
                </svg>
              </button>
              <button class="icon-btn danger" title="删除" aria-label="删除条目" onclick={() => onDelete(link)}>
                <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
                  <path d="M4 7h16M9.5 7V4.5h5V7M6.5 7l1 13h9l1-13M10 11v5M14 11v5" />
                </svg>
              </button>
            </div>
          </li>
        {/each}
      </ul>
      <p class="hint">
        点击打开；拖动条目可排序或移到其他分类，也可以把文件直接拖进窗口
      </p>
    {/if}
  </div>
</section>

<style>
  .content {
    display: flex;
    flex-direction: column;
    height: 100%;
    min-width: 0;
  }

  .toolbar {
    display: flex;
    align-items: flex-end;
    justify-content: space-between;
    gap: 16px;
    padding: 24px 28px 18px;
    border-bottom: 1px solid var(--border);
  }

  .heading h2 {
    margin: 0;
    font-size: 21px;
    font-weight: 650;
    letter-spacing: -0.01em;
  }

  .heading p {
    margin: 3px 0 0;
    font-size: 12.5px;
    color: var(--text-muted);
  }

  .list-area {
    flex: 1;
    overflow-y: auto;
    padding: 16px 28px 28px;
  }

  .link-list {
    display: flex;
    flex-direction: column;
    gap: 6px;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .link-row {
    display: flex;
    align-items: center;
    gap: 4px;
    padding: 4px;
    border: 1px solid var(--border);
    border-radius: 10px;
    background: var(--panel);
    transition: border-color 0.15s ease, box-shadow 0.15s ease, opacity 0.15s ease;
  }

  .link-row.dragging {
    opacity: 0.45;
  }

  .link-row.drop-above {
    box-shadow: inset 0 2px 0 var(--accent);
  }

  .link-list.drop-at-end {
    box-shadow: inset 0 -2px 0 var(--accent);
    border-radius: 10px;
  }

  .link-args {
    color: var(--text-faint);
  }

  .link-row:hover {
    border-color: var(--border-strong);
    box-shadow: var(--shadow-sm);
  }

  .link-main {
    display: flex;
    align-items: center;
    gap: 12px;
    flex: 1;
    min-width: 0;
    padding: 7px 8px;
    border: none;
    border-radius: 7px;
    background: transparent;
    text-align: left;
  }

  .link-main:active {
    background: var(--surface-hover);
  }

  .kind-icon {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 36px;
    height: 36px;
    flex: 0 0 36px;
    border-radius: 9px;
    background: var(--surface-hover);
    color: var(--text-muted);
  }

  .kind-icon[data-kind="url"] {
    background: var(--accent-soft);
    color: var(--accent);
  }

  .kind-icon[data-kind="file"] {
    background: rgba(56, 145, 214, 0.13);
    color: #3589cf;
  }

  .kind-icon[data-kind="directory"] {
    background: rgba(221, 160, 45, 0.14);
    color: #b8860b;
  }

  .kind-icon[data-kind="app"] {
    background: rgba(48, 174, 117, 0.14);
    color: #2f9e6b;
  }

  @media (prefers-color-scheme: dark) {
    .kind-icon[data-kind="file"] {
      color: #7cbef0;
    }

    .kind-icon[data-kind="directory"] {
      color: #e5bb63;
    }

    .kind-icon[data-kind="app"] {
      color: #6fd8a6;
    }
  }

  .link-text {
    display: flex;
    flex-direction: column;
    gap: 1px;
    flex: 1;
    min-width: 0;
  }

  .link-name {
    font-weight: 500;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .link-target {
    font-size: 12px;
    color: var(--text-faint);
    font-family: "Cascadia Mono", "Consolas", "Menlo", monospace;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .kind-chip {
    flex: 0 0 auto;
    font-size: 11px;
    color: var(--text-faint);
    border: 1px solid var(--border);
    border-radius: 999px;
    padding: 1px 8px;
    margin-right: 2px;
  }

  .link-actions {
    display: flex;
    gap: 1px;
    padding-right: 4px;
    opacity: 0.45;
    transition: opacity 0.15s ease;
  }

  .link-row:hover .link-actions,
  .link-row:focus-within .link-actions {
    opacity: 1;
  }

  .hint {
    margin: 14px 2px 0;
    font-size: 11.5px;
    color: var(--text-faint);
    text-align: center;
  }

  .empty {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    min-height: 60vh;
    padding: 32px;
    text-align: center;
  }

  .empty-art {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 68px;
    height: 68px;
    margin-bottom: 16px;
    border-radius: 18px;
    background: var(--panel);
    border: 1px solid var(--border);
    color: var(--text-faint);
    box-shadow: var(--shadow-sm);
  }

  .empty h3 {
    margin: 0 0 6px;
    font-size: 16px;
  }

  .empty p {
    margin: 0 0 18px;
    max-width: 300px;
    font-size: 13px;
    color: var(--text-muted);
  }
</style>

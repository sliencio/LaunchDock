<script lang="ts">
  import { onDestroy, tick } from "svelte";
  import type { Category, DragState, LinkItem } from "../types";
  import { adjustDropIndex } from "../detect";
  import { t } from "../preferences.svelte";
  import ActionIcon from "./ActionIcon.svelte";
  import KindIcon from "./KindIcon.svelte";

  let {
    category, links, onAdd, onOpen, onReveal, onCopy, onEdit, onDelete, onMove,
    dragging, onDragLinkStart, onDragEnd, onPlaceLink, onDropLink,
    dropCategory = $bindable(null),
  }: {
    category: Category;
    links: LinkItem[];
    onAdd: () => void;
    onOpen: (link: LinkItem) => void;
    onReveal: (link: LinkItem) => void;
    onCopy: (link: LinkItem) => void;
    onEdit: (link: LinkItem) => void;
    onDelete: (link: LinkItem) => void;
    onMove: (link: LinkItem, offset: number) => void;
    dragging: DragState | null;
    onDragLinkStart: (link: LinkItem) => void;
    onDragEnd: () => void;
    onPlaceLink: (categoryId: string, index: number) => void;
    onDropLink: (categoryId: string) => void;
    dropCategory: string | null;
  } = $props();

  let area: HTMLDivElement;
  let pointer: { id: number; x: number; y: number; link: LinkItem } | null = null;
  let dropIndex = $state<number | null>(null);
  let scrollFrame = 0;
  let menu = $state<{ link: LinkItem; x: number; y: number } | null>(null);
  let menuNode = $state<HTMLDivElement>();
  let menuAnchor: HTMLButtonElement | null = null;

  function startDrag(event: PointerEvent, link: LinkItem) {
    if (event.button !== 0 || !event.isPrimary) return;
    pointer = { id: event.pointerId, x: event.clientX, y: event.clientY, link };
    (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
  }

  function updateDropTarget(x: number, y: number) {
    const hit = document.elementFromPoint(x, y);
    dropCategory = hit?.closest<HTMLElement>("[data-drop-category]")?.dataset.dropCategory ?? null;
    const row = hit?.closest<HTMLElement>("[data-link-index]");
    if (row && area.contains(row)) {
      const bounds = row.getBoundingClientRect();
      dropIndex = Number(row.dataset.linkIndex) + Number(y >= bounds.top + bounds.height / 2);
    } else {
      dropIndex = hit && area.contains(hit) ? links.length : null;
    }
  }

  function autoScroll(x: number, y: number) {
    const bounds = area.getBoundingClientRect();
    if (x < bounds.left || x > bounds.right || y < bounds.top || y > bounds.bottom) return;
    const edge = 32;
    const direction = y < bounds.top + edge ? -1 : y > bounds.bottom - edge ? 1 : 0;
    if (!direction) return;
    const previous = area.scrollTop;
    area.scrollTop += direction * 9;
    if (area.scrollTop === previous) return;
    updateDropTarget(x, y);
    scrollFrame = requestAnimationFrame(() => autoScroll(x, y));
  }

  function moveDrag(event: PointerEvent) {
    if (pointer?.id !== event.pointerId) return;
    if (!dragging) {
      if (Math.hypot(event.clientX - pointer.x, event.clientY - pointer.y) < 5) return;
      closeMenu();
      onDragLinkStart(pointer.link);
    }
    updateDropTarget(event.clientX, event.clientY);
    cancelAnimationFrame(scrollFrame);
    scrollFrame = requestAnimationFrame(() => autoScroll(event.clientX, event.clientY));
  }

  function finishDrag(event?: PointerEvent) {
    if (!pointer || (event && pointer.id !== event.pointerId)) return;
    const { link } = pointer;
    pointer = null;
    cancelAnimationFrame(scrollFrame);
    if (event?.type === "pointerup" && dragging?.type === "link") {
      updateDropTarget(event.clientX, event.clientY);
      const from = links.findIndex((item) => item.id === link.id);
      if (dropCategory && dropCategory !== category.id) {
        onDropLink(dropCategory);
      } else if (dropIndex !== null && from >= 0) {
        const target = adjustDropIndex(from, dropIndex);
        if (target !== from) onPlaceLink(category.id, target);
      }
    }
    dropIndex = null;
    dropCategory = null;
    onDragEnd();
  }

  async function showMenu(event: MouseEvent, link: LinkItem) {
    event.preventDefault();
    if (dragging) return;
    const row = (event.currentTarget as HTMLElement).closest(".link-row");
    menuAnchor = row?.querySelector<HTMLButtonElement>(".more-action") ?? null;
    const anchor = menuAnchor?.getBoundingClientRect();
    const fromPointer = event.type === "contextmenu" && (event.clientX !== 0 || event.clientY !== 0);
    menu = {
      link,
      x: fromPointer ? event.clientX : anchor?.left ?? 8,
      y: fromPointer ? event.clientY : anchor?.bottom ?? 8,
    };

    await tick();
    if (!menu || menu.link.id !== link.id || !menuNode) return;
    menu.x = Math.max(8, Math.min(menu.x, window.innerWidth - menuNode.offsetWidth - 8));
    menu.y = Math.max(8, Math.min(menu.y, window.innerHeight - menuNode.offsetHeight - 8));
    menuNode.querySelector("button")?.focus();
  }

  function closeMenu(restoreFocus = false) {
    if (!menu) return;
    menu = null;
    if (restoreFocus) menuAnchor?.focus();
    menuAnchor = null;
  }

  function choose(action: (link: LinkItem) => void) {
    if (!menu) return;
    const { link } = menu;
    closeMenu(true);
    action(link);
  }

  function outsideMenu(event: PointerEvent) {
    if (menu && event.target instanceof Node && !menuNode?.contains(event.target)) {
      closeMenu();
    }
  }

  function handleKey(event: KeyboardEvent) {
    if (event.isComposing) return;
    if (event.key === "Escape" && pointer) finishDrag();
    if (!menu || !menuNode) return;
    if (event.key === "Escape" || event.key === "Tab") {
      if (event.key === "Escape") event.preventDefault();
      closeMenu(true);
      return;
    }
    const buttons = Array.from(menuNode.querySelectorAll<HTMLButtonElement>("button:not(:disabled)"));
    const current = buttons.findIndex((button) => button === document.activeElement);
    const target = {
      ArrowUp: (current - 1 + buttons.length) % buttons.length,
      ArrowDown: (current + 1) % buttons.length,
      Home: 0,
      End: buttons.length - 1,
    }[event.key];
    if (target === undefined) return;
    event.preventDefault();
    buttons[target]?.focus();
  }

  onDestroy(() => {
    cancelAnimationFrame(scrollFrame);
    if (pointer) {
      dropCategory = null;
      onDragEnd();
    }
  });

  const actionLabel = (link: LinkItem) => t(link.kind === "app" ? "run" : "open");
  const actionIcon = (link: LinkItem) => link.kind === "app" ? "run" : link.kind === "directory" ? "folder" : "external";
  const menuIndex = $derived(menu ? links.findIndex((link) => link.id === menu?.link.id) : -1);
</script>

<svelte:window
  onpointerdown={outsideMenu}
  onpointermove={moveDrag}
  onpointerup={finishDrag}
  onpointercancel={finishDrag}
  onkeydown={handleKey}
  onresize={() => closeMenu()}
  onblur={() => { closeMenu(); finishDrag(); }}
/>

<section class="content">
  <header class="toolbar">
    <div class="heading">
      <h2>{category.name}</h2>
      <p>{links.length === 0 ? t("noItems") : t("itemCount", { count: links.length })}</p>
    </div>
    <button class="btn primary" onclick={onAdd}>
      <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true">
        <path d="M12 5v14M5 12h14" />
      </svg>
      {t("addLink")}
    </button>
  </header>

  <div class="list-area" bind:this={area} onscroll={() => closeMenu()}>
    {#if links.length === 0}
      <div class="empty">
        <div class="empty-art"><KindIcon kind="app" size={30} /></div>
        <h3>{t("emptyCategory")}</h3>
        <button class="btn primary" onclick={onAdd}>{t("firstLink")}</button>
      </div>
    {:else}
      <ul class="link-list" class:drop-at-end={dropIndex === links.length}>
        {#each links as link, index (link.id)}
          <li
            class="link-row"
            data-link-index={index}
            class:dragging={dragging?.type === "link" && dragging.id === link.id}
            class:drop-above={dropIndex === index}
            oncontextmenu={(event) => showMenu(event, link)}
          >
            <button
              type="button"
              class="icon-btn drag-handle"
              title={t("dragReorder")}
              aria-label={t("dragReorder")}
              onpointerdown={(event) => startDrag(event, link)}
              onclick={(event) => { if (event.detail === 0) void showMenu(event, link); }}
            >
              <ActionIcon name="grip" size={15} />
            </button>
            <button type="button" class="link-main" onclick={() => onOpen(link)} title={actionLabel(link)}>
              <span class="kind-icon" data-kind={link.kind}><KindIcon kind={link.kind} /></span>
              <span class="link-text">
                <bdi class="link-name">{link.name}</bdi>
                <bdi class="link-target" dir="ltr" title={link.target}>{link.target}{#if link.args}<span class="link-args"> {link.args}</span>{/if}</bdi>
              </span>
            </button>
            <button class="icon-btn primary-action" type="button" title={actionLabel(link)} aria-label={actionLabel(link)} onclick={() => onOpen(link)}>
              <ActionIcon name={actionIcon(link)} />
            </button>
            <button class="icon-btn more-action" type="button" title={t("moreActions")} aria-label={t("moreActions")} aria-haspopup="menu" aria-expanded={menu?.link.id === link.id} onclick={(event) => showMenu(event, link)}>
              <ActionIcon name="more" />
            </button>
          </li>
        {/each}
      </ul>
    {/if}
  </div>
</section>

{#if menu && menuIndex >= 0}
  <div class="context-menu" role="menu" aria-label={t("moreActions")} style:left={`${menu.x}px`} style:top={`${menu.y}px`} bind:this={menuNode}>
    <button type="button" role="menuitem" tabindex="-1" onclick={() => choose(onOpen)}>{actionLabel(menu.link)}</button>
    {#if menu.link.kind !== "url"}
      <button type="button" role="menuitem" tabindex="-1" onclick={() => choose(onReveal)}>{t("reveal")}</button>
    {/if}
    <button type="button" role="menuitem" tabindex="-1" onclick={() => choose(onCopy)}>{t(menu.link.kind === "url" ? "copyUrl" : "copyPath")}</button>
    <div class="menu-separator" role="separator"></div>
    <button type="button" role="menuitem" tabindex="-1" onclick={() => choose(onEdit)}>{t("editLink")}</button>
    <button type="button" role="menuitem" tabindex="-1" disabled={menuIndex === 0} onclick={() => choose((link) => onMove(link, -1))}>{t("moveUp")}</button>
    <button type="button" role="menuitem" tabindex="-1" disabled={menuIndex === links.length - 1} onclick={() => choose((link) => onMove(link, 1))}>{t("moveDown")}</button>
    <button type="button" role="menuitem" tabindex="-1" class="danger" onclick={() => choose(onDelete)}>{t("deleteLink")}</button>
  </div>
{/if}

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
  .heading {
    min-width: 0;
  }
  .heading h2 {
    margin: 0;
    font-size: 21px;
    font-weight: 650;
    overflow-wrap: anywhere;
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
    gap: 7px;
    padding: 5px 8px;
    border: 1px solid var(--border);
    border-radius: 10px;
    background: var(--panel);
  }
  .link-row:hover, .link-row:focus-within {
    border-color: var(--border-strong);
    box-shadow: var(--shadow-sm);
  }
  .link-row.dragging {
    opacity: 0.5;
  }
  .link-row.drop-above {
    box-shadow: 0 -3px 0 var(--accent);
  }
  .link-list.drop-at-end {
    box-shadow: 0 3px 0 var(--accent);
    border-radius: 10px;
  }
  .link-main {
    display: flex;
    align-items: center;
    gap: 11px;
    flex: 1;
    min-width: 0;
    padding: 4px;
    border: 0;
    border-radius: 7px;
    background: transparent;
    text-align: start;
  }
  .link-text {
    display: flex;
    flex-direction: column;
    gap: 2px;
    flex: 1;
    min-width: 0;
  }
  .link-name, .link-target {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .link-name {
    font-weight: 550;
  }
  .link-target {
    font-size: 12px;
    color: var(--text-muted);
    text-align: start;
  }
  .link-args {
    color: var(--text-faint);
  }
  .kind-icon {
    display: grid;
    place-items: center;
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
    background: var(--surface-active);
    color: var(--accent);
  }
  .kind-icon[data-kind="directory"] {
    background: var(--warning-soft);
    color: var(--warning);
  }
  .kind-icon[data-kind="app"] {
    background: var(--surface-hover);
    color: var(--success);
  }
  .drag-handle {
    touch-action: none;
    cursor: grab;
    color: var(--text-muted);
    width: 24px;
  }
  .drag-handle:active {
    cursor: grabbing;
  }
  .primary-action {
    color: var(--accent);
    background: var(--accent-soft);
    width: 34px;
    height: 34px;
    border-radius: 8px;
  }
  .primary-action:hover {
    background: var(--surface-active);
  }
  .context-menu {
    position: fixed;
    z-index: 30;
    display: grid;
    min-width: 180px;
    max-width: calc(100vw - 16px);
    max-height: calc(100vh - 16px);
    overflow: auto;
    padding: 5px;
    border: 1px solid var(--border-strong);
    border-radius: 10px;
    background: var(--panel);
    box-shadow: var(--shadow);
  }
  .context-menu button {
    padding: 6px 10px;
    border: 0;
    border-radius: 6px;
    background: transparent;
    text-align: start;
    white-space: nowrap;
  }
  .context-menu button:disabled {
    opacity: 0.45;
    cursor: default;
  }
  .context-menu button:not(:disabled):is(:hover, :focus-visible) {
    background: var(--surface-hover);
    outline-offset: -2px;
  }
  .context-menu .danger {
    color: var(--danger);
  }
  .menu-separator {
    height: 1px;
    margin: 4px;
    background: var(--border);
  }
  .empty {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    min-height: 55vh;
    padding: 24px;
    text-align: center;
  }
  .empty-art {
    display: grid;
    place-items: center;
    width: 64px;
    height: 64px;
    margin-bottom: 14px;
    border-radius: 17px;
    background: var(--panel);
    border: 1px solid var(--border);
    color: var(--text-muted);
  }
  .empty h3 {
    margin: 0 0 14px;
    font-size: 16px;
  }
</style>

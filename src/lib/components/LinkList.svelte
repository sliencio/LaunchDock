<script lang="ts">
  import { onDestroy, tick } from "svelte";
  import type { Category, DragState, LinkArgsPatch, LinkItem } from "../types";
  import { localizedError, t } from "../preferences.svelte";
  import ActionIcon from "./ActionIcon.svelte";
  import KindIcon from "./KindIcon.svelte";

  let {
    category, categories, links, onAdd, onOpen, onUpdateLinkArgs, onReveal, onCopy, onEdit, onDelete, onMove,
    onDeleteSelected, onMoveSelected,
    dragging, onDragLinkStart, onDragEnd, onPlaceLink, onDropLink,
    dropCategory = $bindable(null),
  }: {
    category: Category;
    categories: Category[];
    links: LinkItem[];
    onDeleteSelected: (ids: string[]) => void;
    onMoveSelected: (ids: string[], categoryId: string) => Promise<boolean>;
    onAdd: () => void;
    onOpen: (link: LinkItem) => void;
    onUpdateLinkArgs: (id: string, patch: LinkArgsPatch) => Promise<void>;
    onReveal: (link: LinkItem) => void;
    onCopy: (link: LinkItem) => void;
    onEdit: (link: LinkItem) => void;
    onDelete: (link: LinkItem) => void;
    onMove: (link: LinkItem, offset: number) => void;
    dragging: DragState | null;
    onDragLinkStart: (link: LinkItem) => void;
    onDragEnd: () => void;
    onPlaceLink: (categoryId: string, index: number) => Promise<void>;
    onDropLink: (categoryId: string) => void;
    dropCategory: string | null;
  } = $props();

  type Gesture = {
    id: number;
    x: number;
    y: number;
    row: HTMLLIElement;
    handle: HTMLElement;
    link: LinkItem;
    from: number;
  };

  type DragPreview = {
    link: LinkItem;
    from: number;
    to: number | null;
    x: number;
    y: number;
    width: number;
    height: number;
    step: number;
    offsetX: number;
    offsetY: number;
  };

  let area: HTMLDivElement;
  let list = $state<HTMLUListElement>();
  let ghost = $state<HTMLDivElement>();
  let pointer: Gesture | null = null;
  let preview = $state<DragPreview | null>(null);
  const showReordering = $derived(preview !== null && links[preview.from]?.id === preview.link.id);
  let blockedClick: string | null = null;
  let scrollFrame = 0;
  let dropAnimation: Animation | undefined;
  let disposed = false;
  let menu = $state<{ link: LinkItem; x: number; y: number } | null>(null);
  let menuNode = $state<HTMLDivElement>();
  let menuAnchor: HTMLButtonElement | null = null;
  let selecting = $state(false);
  let chosen = $state<string[]>([]);
  let batchBusy = $state(false);
  const argsDrafts = $state<Record<string, string>>({});
  const argsErrors = $state<Record<string, string>>({});
  const argsBusy = $state<Record<string, boolean>>({});
  const pendingArgs = new Map<string, Promise<boolean>>();
  const selectedIds = $derived(links.filter((link) => chosen.includes(link.id)).map((link) => link.id));
  const allSelected = $derived(links.length > 0 && selectedIds.length === links.length);

  function toggleLink(id: string) {
    chosen = chosen.includes(id) ? chosen.filter((item) => item !== id) : [...chosen, id];
  }

  async function moveSelected(event: Event) {
    const select = event.currentTarget as HTMLSelectElement;
    const categoryId = select.value;
    select.value = "";
    if (!categoryId || !selectedIds.length || batchBusy) return;
    batchBusy = true;
    try {
      if (await onMoveSelected(selectedIds, categoryId)) chosen = [];
    } finally {
      batchBusy = false;
    }
  }

  function startDrag(event: PointerEvent, link: LinkItem, from: number) {
    if (selecting) return;
    if (event.button !== 0 || !event.isPrimary || pointer || preview || dragging) return;
    const handle = event.currentTarget as HTMLElement;
    if (event.pointerType === "touch" && !handle.classList.contains("drag-handle")) return;
    const row = handle.closest<HTMLLIElement>(".link-row");
    if (!row || !list) return;
    blockedClick = null;
    pointer = { id: event.pointerId, x: event.clientX, y: event.clientY, row, handle, link, from };
  }

  function openFromRow(event: MouseEvent, link: LinkItem) {
    if (selecting) { toggleLink(link.id); return; }
    if (event.detail > 0 && blockedClick === link.id) return;
    void runLink(link);
  }

  function patchArgs(link: LinkItem, patch: LinkArgsPatch): Promise<boolean> {
    const { id } = link;
    argsBusy[id] = true;
    delete argsErrors[id];
    const task = onUpdateLinkArgs(id, patch)
      .then(() => {
        delete argsDrafts[id];
        return true;
      })
      .catch((error: unknown) => {
        argsErrors[id] = localizedError(error);
        return false;
      })
      .finally(() => {
        pendingArgs.delete(id);
        delete argsBusy[id];
      });
    pendingArgs.set(id, task);
    return task;
  }

  async function saveArgs(link: LinkItem): Promise<boolean> {
    const pending = pendingArgs.get(link.id);
    if (pending) return pending;

    const draft = argsDrafts[link.id];
    if (draft !== undefined && draft.trim() !== link.args) {
      return patchArgs(link, { args: draft });
    }

    delete argsDrafts[link.id];
    delete argsErrors[link.id];
    return true;
  }

  async function toggleArgs(link: LinkItem) {
    if (argsBusy[link.id]) return;
    const draft = argsDrafts[link.id];
    const patch: LinkArgsPatch = { showArgs: !link.showArgs };
    if (draft !== undefined && draft.trim() !== link.args) patch.args = draft;
    if (await patchArgs(link, patch) && patch.showArgs) {
      await tick();
      document.getElementById("link-args-" + link.id)?.focus();
    }
  }

  async function runLink(link: LinkItem) {
    if (link.showArgs && !await saveArgs(link)) return;
    onOpen(links.find((item) => item.id === link.id) ?? link);
  }

  async function editFromMenu(link: LinkItem) {
    if (link.showArgs && !await saveArgs(link)) return;
    onEdit(links.find((item) => item.id === link.id) ?? link);
  }

  function updateDropTarget(x: number, y: number) {
    if (!preview || !list) return;
    const hit = document.elementFromPoint(x, y);
    const overList = hit !== null && area.contains(hit);
    dropCategory = hit?.closest<HTMLElement>("[data-drop-category]")?.dataset.dropCategory ?? null;
    preview.x = overList ? list.getBoundingClientRect().left : x - preview.offsetX;
    preview.y = y - preview.offsetY;

    if (!overList) {
      preview.to = null;
      return;
    }

    // 用未位移的行中点计算插入位置，防止让位动画使落点来回跳动。
    const center = preview.y + preview.height / 2 - list.getBoundingClientRect().top;
    let destination = 0;
    for (const [index, row] of Array.from(list.children).entries()) {
      if (index === preview.from) continue;
      const original = row as HTMLElement;
      if (center < original.offsetTop + original.offsetHeight / 2) break;
      destination++;
    }
    preview.to = destination;
  }

  function rowShift(index: number): number {
    const drag = preview;
    if (!drag || drag.to === null || !showReordering || !list) return 0;
    if (index > drag.from && index <= drag.to) return -drag.step;
    if (index < drag.from && index >= drag.to) return drag.step;
    if (index !== drag.from) return 0;

    const original = list.children[drag.from] as HTMLElement;
    const neighbor = list.children[drag.to] as HTMLElement;
    const offset = drag.to > drag.from ? neighbor.offsetHeight - original.offsetHeight : 0;
    return neighbor.offsetTop - original.offsetTop + offset;
  }

  function autoScroll(x: number, y: number) {
    const bounds = area.getBoundingClientRect();
    if (x < bounds.left || x > bounds.right || y < bounds.top || y > bounds.bottom) return;
    const edge = 48;
    const proximity = y < bounds.top + edge
      ? y - bounds.top - edge
      : Math.max(0, y - (bounds.bottom - edge));
    if (proximity === 0) return;
    const previous = area.scrollTop;
    area.scrollTop += Math.sign(proximity) * Math.ceil(Math.abs(proximity) / 4);
    if (area.scrollTop === previous) return;
    updateDropTarget(x, y);
    scrollFrame = requestAnimationFrame(() => autoScroll(x, y));
  }

  function moveDrag(event: PointerEvent) {
    const gesture = pointer;
    if (!gesture || gesture.id !== event.pointerId || !list) return;
    if (!preview) {
      if (Math.hypot(event.clientX - gesture.x, event.clientY - gesture.y) < 5) return;
      const bounds = gesture.row.getBoundingClientRect();
      const gap = Number.parseFloat(getComputedStyle(list).rowGap) || 0;
      preview = {
        link: gesture.link, from: gesture.from, to: gesture.from,
        x: bounds.left, y: bounds.top, width: bounds.width, height: bounds.height,
        offsetX: gesture.x - bounds.left, offsetY: gesture.y - bounds.top,
        step: bounds.height + gap,
      };
      gesture.handle.setPointerCapture(gesture.id);
      blockedClick = gesture.link.id;
      closeMenu();
      onDragLinkStart(gesture.link);
    }
    updateDropTarget(event.clientX, event.clientY);
    cancelAnimationFrame(scrollFrame);
    scrollFrame = requestAnimationFrame(() => autoScroll(event.clientX, event.clientY));
  }

  async function finishDrag(event?: PointerEvent) {
    const gesture = pointer;
    if (!gesture || (event && gesture.id !== event.pointerId)) return;
    pointer = null;
    cancelAnimationFrame(scrollFrame);
    if (!preview) return;

    const released = event?.type === "pointerup";
    if (released) updateDropTarget(event.clientX, event.clientY);
    const categoryTarget = released ? dropCategory : null;
    if (categoryTarget && categoryTarget !== category.id) {
      dropCategory = null;
      preview = null;
      onDropLink(categoryTarget);
      return;
    }

    const target = (released ? preview.to : null) ?? gesture.from;
    preview.to = target;
    dropCategory = null;

    const row = list?.children[target] as HTMLElement | undefined;
    if (list && row && ghost && !matchMedia("(prefers-reduced-motion: reduce)").matches) {
      const bounds = list.getBoundingClientRect();
      const offset = target > gesture.from ? row.offsetHeight - preview.height : 0;
      const x = bounds.left - preview.x;
      const y = bounds.top + row.offsetTop + offset - preview.y;
      dropAnimation = ghost.animate(
        [{ transform: "translate3d(0, 0, 0) scale(1.015)" },
          { transform: `translate3d(${x}px, ${y}px, 0) scale(1)` }],
        { duration: 140, easing: "cubic-bezier(0.2, 0.7, 0.3, 1)", fill: "forwards" },
      );
      await dropAnimation.finished.catch(() => {});
    }
    if (disposed) return;

    if (target !== gesture.from) await onPlaceLink(category.id, target);
    else onDragEnd();
    if (disposed) return;
    dropAnimation = undefined;
    preview = null;
  }

  async function showMenu(event: MouseEvent, link: LinkItem) {
    if (event.target instanceof HTMLInputElement && event.target.classList.contains("inline-args-input")) return;
    event.preventDefault();
    if (selecting) return;
    if (dragging || preview) return;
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
    disposed = true;
    cancelAnimationFrame(scrollFrame);
    dropAnimation?.cancel();
    if (preview) dropCategory = null;
    if (preview && dragging?.type === "link") onDragEnd();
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
  onresize={() => { closeMenu(); finishDrag(); }}
  onblur={() => { closeMenu(); finishDrag(); }}
/>

<section class="content">
  <header class="toolbar">
    <div class="heading">
      <h2>{category.name}</h2>
      <p>{links.length === 0 ? t("noItems") : t("itemCount", { count: links.length })}</p>
    </div>
    <div class="toolbar-actions">
    <button class="btn select-mode" aria-pressed={selecting} disabled={links.length === 0 && !selecting} onclick={() => { selecting = !selecting; chosen = []; closeMenu(); }}>
      {selecting ? t("done") : t("selectItems")}
    </button>
    <button class="btn primary" onclick={onAdd}>
      <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true">
        <path d="M12 5v14M5 12h14" />
      </svg>
      {t("addLink")}
    </button>
    </div>
  </header>

  {#if selecting}
    <div class="batch-toolbar">
      <label class="select-all"><input type="checkbox" checked={allSelected} onchange={() => { chosen = allSelected ? [] : links.map((link) => link.id); }} /> {t("selectAll")}</label>
      <span aria-live="polite">{t("selectedCount", { count: selectedIds.length })}</span>
      <select class="select" aria-label={t("moveSelected")} value="" disabled={!selectedIds.length || batchBusy || categories.length < 2} onchange={moveSelected}>
        <option value="">{t("moveSelected")}</option>
        {#each categories.filter((item) => item.id !== category.id) as destination (destination.id)}
          <option value={destination.id}>{destination.name}</option>
        {/each}
      </select>
      <button class="btn danger" disabled={!selectedIds.length || batchBusy} onclick={() => onDeleteSelected(selectedIds)}>{t("deleteSelected")}</button>
    </div>
  {/if}

  <div class="list-area" bind:this={area} onscroll={() => closeMenu()}>
    {#if links.length === 0}
      <div class="empty">
        <div class="empty-art"><KindIcon kind="app" size={30} /></div>
        <h3>{t("emptyCategory")}</h3>
        <button class="btn primary" onclick={onAdd}>{t("firstLink")}</button>
      </div>
    {:else}
      <ul class="link-list" class:reordering={showReordering} bind:this={list}>
        {#each links as link, index (link.id)}
          <li
            class="link-row"
            data-link-index={index}
            class:dragging={preview?.link.id === link.id}
            style:--row-shift={rowShift(index) + "px"}
            oncontextmenu={(event) => showMenu(event, link)}
          >
            <div class="link-row-main">
              {#if selecting}
                <input class="row-checkbox" type="checkbox" aria-label={t("selectNamed", { name: link.name })} checked={selectedIds.includes(link.id)} onchange={() => toggleLink(link.id)} />
              {:else}
              <button
                type="button"
                class="icon-btn drag-handle"
                title={t("dragReorder")}
                aria-label={t("dragReorder")}
                onpointerdown={(event) => startDrag(event, link, index)}
                onclick={(event) => { if (event.detail === 0) void showMenu(event, link); }}
              >
                <ActionIcon name="grip" size={15} />
              </button>
              {/if}
              <button
                type="button"
                class="link-main"
                onclick={(event) => openFromRow(event, link)}
                onpointerdown={(event) => startDrag(event, link, index)}
                title={selecting ? t("selectNamed", { name: link.name }) : actionLabel(link)}
              >
                {@render linkDetails(link)}
              </button>
              {#if !selecting}
              <button class="icon-btn primary-action" type="button" title={actionLabel(link)} aria-label={actionLabel(link)} onclick={() => runLink(link)}>
                <ActionIcon name={actionIcon(link)} />
              </button>
              <button class="icon-btn more-action" type="button" title={t("moreActions")} aria-label={t("moreActions")} aria-haspopup="menu" aria-expanded={menu?.link.id === link.id} onclick={(event) => showMenu(event, link)}>
                <ActionIcon name="more" />
              </button>
              {/if}
            </div>
            {#if !selecting && link.kind === "app"}
              {#if link.showArgs}
                <form class="inline-args" onsubmit={(event) => { event.preventDefault(); void saveArgs(link); }}>
                  <input
                    id={"link-args-" + link.id}
                    class="input inline-args-input"
                    aria-label={t("launchArgs")}
                    aria-invalid={!!argsErrors[link.id]}
                    aria-describedby={argsErrors[link.id] ? "link-args-error-" + link.id : undefined}
                    autocomplete="off"
                    spellcheck="false"
                    dir="ltr"
                    placeholder={t("launchArgs")}
                    readonly={argsBusy[link.id]}
                    value={argsDrafts[link.id] ?? link.args}
                    oninput={(event) => {
                      argsDrafts[link.id] = event.currentTarget.value;
                      delete argsErrors[link.id];
                    }}
                    onkeydown={(event) => {
                      if (event.key === "Escape" && !event.isComposing && !argsBusy[link.id]) {
                        delete argsDrafts[link.id];
                        delete argsErrors[link.id];
                        event.currentTarget.value = link.args;
                      }
                    }}
                  />
                  <button class="btn" type="submit" disabled={argsBusy[link.id] || (argsDrafts[link.id] ?? link.args).trim() === link.args}>
                    {argsBusy[link.id] ? t("saving") : t("save")}
                  </button>
                </form>
              {/if}
              {#if argsErrors[link.id]}
                <p class="form-error inline-args-error" id={"link-args-error-" + link.id} role="alert">{argsErrors[link.id]}</p>
              {/if}
            {/if}
          </li>
        {/each}
      </ul>
    {/if}
  </div>
</section>

{#snippet linkDetails(link: LinkItem)}
  <span class="kind-icon" data-kind={link.kind}><KindIcon kind={link.kind} /></span>
  <span class="link-text">
    <bdi class="link-name">{link.name}</bdi>
    <bdi class="link-target" dir="ltr" title={link.target}>
      {link.target}
    </bdi>
  </span>
{/snippet}

{#if preview}
  <div
    class="link-row drag-preview"
    style:left={preview.x + "px"}
    style:top={preview.y + "px"}
    style:width={preview.width + "px"}
    style:height={preview.height + "px"}
    bind:this={ghost}
    aria-hidden="true"
  >
    <div class="link-row-main">
      <span class="icon-btn drag-handle"><ActionIcon name="grip" size={15} /></span>
      <span class="link-main">{@render linkDetails(preview.link)}</span>
      <span class="icon-btn primary-action"><ActionIcon name={actionIcon(preview.link)} /></span>
      <span class="icon-btn more-action"><ActionIcon name="more" /></span>
    </div>
    {#if preview.link.showArgs}
      <div class="inline-args">
        <span class="input inline-args-input" dir="ltr">{argsDrafts[preview.link.id] ?? preview.link.args}</span>
        <span class="btn">{t("save")}</span>
      </div>
    {/if}
  </div>
{/if}

{#if menu && menuIndex >= 0}
  <div class="context-menu" role="menu" aria-label={t("moreActions")} style:left={`${menu.x}px`} style:top={`${menu.y}px`} bind:this={menuNode}>
    <button type="button" role="menuitem" tabindex="-1" onclick={() => choose(runLink)}>{actionLabel(menu.link)}</button>
    {#if menu.link.kind !== "url"}
      <button type="button" role="menuitem" tabindex="-1" onclick={() => choose(onReveal)}>{t("reveal")}</button>
    {/if}
    <button type="button" role="menuitem" tabindex="-1" onclick={() => choose(onCopy)}>{t(menu.link.kind === "url" ? "copyUrl" : "copyPath")}</button>
    <div class="menu-separator" role="separator"></div>
    {#if menu.link.kind === "app"}
      <button
        type="button"
        role="menuitemcheckbox"
        tabindex="-1"
        aria-checked={menu.link.showArgs}
        disabled={argsBusy[menu.link.id]}
        onclick={() => choose(toggleArgs)}
      >
        <span class="menu-check" aria-hidden="true">{menu.link.showArgs ? "✓" : ""}</span>
        {t("showArgs")}
      </button>
    {/if}
    <button type="button" role="menuitem" tabindex="-1" onclick={() => choose(editFromMenu)}>{t("editLink")}</button>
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
  .toolbar-actions, .batch-toolbar { display: flex; align-items: center; gap: 10px; }
  .select-mode { min-height: 38px; }
  .select-mode[aria-pressed="true"] { border-color: var(--accent); color: var(--accent); background: var(--accent-soft); }
  .batch-toolbar {
    flex-wrap: wrap;
    gap: 12px;
    padding: 14px 28px;
    border-bottom: 1px solid var(--border);
    background: var(--panel);
    color: var(--text);
    font-size: 14px;
  }
  .batch-toolbar select {
    min-width: 170px;
    max-width: 220px;
    min-height: 40px;
    padding: 8px 34px 8px 12px;
    border: 1px solid var(--border-strong);
    border-radius: 8px;
    background-color: var(--bg);
    color: var(--text);
    font: inherit;
  }
  .batch-toolbar .btn { min-height: 40px; font-size: inherit; }
  .select-all { display: inline-flex; align-items: center; gap: 8px; min-height: 40px; cursor: pointer; font-weight: 500; }
  .select-all input, .row-checkbox { width: 18px; height: 18px; accent-color: var(--accent); cursor: pointer; }
  .row-checkbox { flex: 0 0 auto; margin: 0 5px; }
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
    position: relative;
    display: flex;
    flex-direction: column;
    gap: 6px;
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .link-row {
    display: flex;
    flex-direction: column;
    padding: 5px 8px;
    border: 1px solid var(--border);
    border-radius: 10px;
    background: var(--panel);
  }
  .link-row-main {
    display: flex;
    align-items: center;
    gap: 7px;
  }

  .inline-args {
    display: flex;
    gap: 6px;
    margin: 4px 0 4px 35px;
  }

  .inline-args-input {
    flex: 1;
    min-width: 0;
    text-align: left;
  }

  .inline-args span.inline-args-input {
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }

  .inline-args-error {
    margin: 0 0 4px 35px;
  }

  .menu-check {
    display: inline-block;
    width: 1em;
    color: var(--accent);
  }

  .link-row:hover, .link-row:focus-within {
    border-color: var(--border-strong);
    box-shadow: var(--shadow-sm);
  }
  li.link-row {
    transform: translateY(var(--row-shift, 0px));
  }

  .reordering > .link-row {
    transition: transform 145ms cubic-bezier(0.2, 0.7, 0.3, 1);
  }

  .link-row.dragging {
    border: 1px dashed var(--border-strong);
    background: var(--surface-hover);
    box-shadow: none;
  }

  .link-row.dragging > * {
    opacity: 0;
  }

  .drag-preview {
    position: fixed;
    z-index: 25;
    pointer-events: none;
    border-color: var(--accent);
    box-shadow: var(--shadow);
    transform: scale(1.015);
  }

  @media (prefers-reduced-motion: reduce) {
    .reordering > .link-row { transition: none; }
    .drag-preview { transform: none; }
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
    touch-action: pan-y;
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

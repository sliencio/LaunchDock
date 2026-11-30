import type { Action } from "svelte/action";

export const dismissOnBackdrop: Action<HTMLElement, () => void> = (node, dismiss) => {
  let beganOnBackdrop = false;
  let endedOnBackdrop = false;

  function start(event: PointerEvent) {
    endedOnBackdrop = false;
    beganOnBackdrop = event.isPrimary && event.button === 0 && event.target === node;
  }

  function end(event: PointerEvent) {
    endedOnBackdrop = event.isPrimary && event.button === 0 &&
      document.elementFromPoint(event.clientX, event.clientY) === node;
  }

  function reset() {
    beganOnBackdrop = false;
    endedOnBackdrop = false;
  }

  function click(event: MouseEvent) {
    const shouldDismiss = beganOnBackdrop && endedOnBackdrop && event.target === node;
    reset();
    if (shouldDismiss) dismiss();
  }

  node.addEventListener("pointerdown", start, true);
  node.addEventListener("pointerup", end, true);
  node.addEventListener("pointercancel", reset);
  node.addEventListener("click", click);

  return {
    update: (next) => (dismiss = next),
    destroy() {
      node.removeEventListener("pointerdown", start, true);
      node.removeEventListener("pointerup", end, true);
      node.removeEventListener("pointercancel", reset);
      node.removeEventListener("click", click);
    },
  };
};
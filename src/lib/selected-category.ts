import type { AppData } from "./types";

const storageKey = "launchdock.selectedCategory";

export function restoreCategory(data: AppData, storage?: Pick<Storage, "getItem">): string {
  let saved: string | null = null;
  try {
    saved = (storage ?? localStorage).getItem(storageKey);
  } catch {
    // Storage can be unavailable; the app remains usable with its default category.
  }
  if (data.categories.some((category) => category.id === saved)) return saved!;
  if (data.categories.some((category) => category.id === data.defaultCategoryId)) return data.defaultCategoryId;
  return data.categories[0]?.id ?? "";
}

export function rememberCategory(id: string, storage?: Pick<Storage, "setItem">): void {
  try {
    (storage ?? localStorage).setItem(storageKey, id);
  } catch {
    // Remembering the last selection is optional when storage is unavailable.
  }
}

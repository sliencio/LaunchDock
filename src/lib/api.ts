import { invoke } from "@tauri-apps/api/core";
import type { AppData, CreateResult, ImportResult, LinkArgsPatch, LinkInput, LoadResult } from "./types";

export const setCloseBehavior = (minimize: boolean, openLabel: string, quitLabel: string) =>
  invoke<void>("set_close_behavior", { minimize, openLabel, quitLabel });

export const loadData = () => invoke<LoadResult>("load_data");

export const createCategory = (name: string) =>
  invoke<CreateResult>("create_category", { name });

export const renameCategory = (id: string, name: string) =>
  invoke<AppData>("rename_category", { id, name });

export const deleteCategory = (id: string) =>
  invoke<AppData>("delete_category", { id });

export const moveCategory = (id: string, offset: number) =>
  invoke<AppData>("move_category", { id, offset });

export const createLink = (input: LinkInput) =>
  invoke<CreateResult>("create_link", { input });

export const updateLink = (id: string, input: LinkInput) =>
  invoke<AppData>("update_link", { id, input });

export const updateLinkArgs = (id: string, patch: LinkArgsPatch) =>
  invoke<AppData>("update_link_args", { id, ...patch });

export const deleteLink = (id: string) => invoke<AppData>("delete_link", { id });
export const deleteLinks = (ids: string[]) => invoke<AppData>("delete_links", { ids });
export const moveLinksToCategory = (ids: string[], categoryId: string) =>
  invoke<AppData>("move_links_to_category", { ids, categoryId });

export const moveLink = (id: string, offset: number) =>
  invoke<AppData>("move_link", { id, offset });

export const placeLink = (id: string, categoryId: string, index: number) =>
  invoke<AppData>("place_link", { id, categoryId, index });

export const placeCategory = (id: string, index: number) =>
  invoke<AppData>("place_category", { id, index });

export const importPaths = (categoryId: string, paths: string[]) =>
  invoke<ImportResult>("import_paths", { categoryId, paths });

export const openLink = (id: string) => invoke<void>("open_link", { id });

export const revealLink = (id: string) => invoke<void>("reveal_link", { id });

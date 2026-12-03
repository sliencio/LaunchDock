export type TargetKind = "url" | "file" | "directory" | "app";

export interface Category {
  id: string;
  name: string;
  starter?: "starterCommon" | "starterWork" | "starterTools";
}

export interface LinkItem {
  id: string;
  name: string;
  target: string;
  kind: TargetKind;
  categoryId: string;
  /** Extra command line arguments, only used for app targets. */
  args: string;
  showArgs: boolean;
}

export interface LinkArgsPatch {
  args?: string;
  showArgs?: boolean;
}

export interface AppData {
  version: number;
  categories: Category[];
  links: LinkItem[];
  defaultCategoryId: string;
}

export interface LoadResult {
  data: AppData;
  warning: string | null;
}

export interface CreateResult {
  data: AppData;
  id: string;
}

export interface LinkInput {
  name: string;
  target: string;
  kind: TargetKind;
  categoryId: string;
  /** Extra command line arguments, only used for app targets. */
  args: string;
}

export interface ImportResult {
  data: AppData;
  added: number;
  skipped: string[];
}

export type DragState =
  | { type: "link"; id: string }
  | { type: "category"; id: string };

export interface ToastMessage {
  id: number;
  kind: "success" | "info" | "warning" | "error";
  message: string;
  action?: { label: string; run: () => void };
}

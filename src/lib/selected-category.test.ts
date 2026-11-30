import { describe, expect, it } from "vitest";
import { rememberCategory, restoreCategory } from "./selected-category";
import type { AppData } from "./types";

const data: AppData = {
  version: 2,
  categories: [{ id: "common", name: "Common" }, { id: "work", name: "Work" }],
  defaultCategoryId: "common",
  links: [],
};

describe("last selected category", () => {
  it("restores the selection saved during a previous session", () => {
    const values = new Map<string, string>();
    const storage = {
      getItem: (key: string) => values.get(key) ?? null,
      setItem: (key: string, value: string) => { values.set(key, value); },
    };
    expect(restoreCategory(data, storage)).toBe("common");
    rememberCategory("work", storage);
    expect(restoreCategory(data, storage)).toBe("work");
    expect(restoreCategory({ ...data, categories: [data.categories[0]] }, storage)).toBe("common");
  });

  it("falls back safely if storage or the saved category is unavailable", () => {
    const unavailable = { getItem: () => { throw new Error("unavailable"); }, setItem: () => { throw new Error("unavailable"); } };
    expect(restoreCategory(data, unavailable)).toBe("common");
    expect(() => rememberCategory("work", unavailable)).not.toThrow();
    expect(restoreCategory({ ...data, defaultCategoryId: "missing" }, { getItem: () => "missing" })).toBe("common");
  });
});

import { friendlyError } from "./detect";
import { locales, matchLocale, messages, systemLocale } from "./messages";
import type { Locale, MessageKey, MessageValues } from "./messages";

export type Theme = "light" | "dark" | "auto";
export type LocaleChoice = Locale | "system";

const storageKey = "launchdock.preferences";

function readPreferences(): { theme: Theme; language: LocaleChoice; minimizeOnClose: boolean } {
  try {
    const saved = JSON.parse(localStorage.getItem(storageKey) ?? "{}");
    return {
      minimizeOnClose: saved.minimizeOnClose === true,
      theme: saved.theme === "light" || saved.theme === "dark" ? saved.theme : "auto",
      language: typeof saved.language === "string" ? matchLocale(saved.language) ?? "system" : "system",
    };
  } catch {
    return { theme: "auto", language: "system", minimizeOnClose: false };
  }
}

export const preferences = $state(readPreferences());
let detectedLocale = $state(typeof navigator === "undefined" ? "en" : systemLocale(navigator.languages));

export function refreshSystemLocale() {
  detectedLocale = systemLocale(navigator.languages);
}

export function currentLocale(): Locale {
  return preferences.language === "system" ? detectedLocale : preferences.language;
}

export function languageLabel(locale: Locale): string {
  const uiLocale = currentLocale();
  const name = locales[locale];
  if (uiLocale === locale || typeof Intl.DisplayNames !== "function") return name;

  const displayTags = { "en": "en-US", "zh-CN": "zh-Hans", "zh-TW": "zh-Hant" } as Partial<Record<Locale, string>>;
  const displayName = new Intl.DisplayNames([uiLocale], { type: "language", fallback: "none" })
    .of(displayTags[locale] ?? locale);
  if (!displayName || displayName.toLowerCase() === name.toLowerCase()) return name;
  const autonym = String.fromCodePoint(0x2068) + name + String.fromCodePoint(0x2069);
  return uiLocale.startsWith("zh-")
    ? displayName + "（" + autonym + "）"
    : displayName + " (" + autonym + ")";
}

export function t(key: MessageKey, values: MessageValues = {}): string {
  return messages[currentLocale()][key].replace(/\{(\w+)\}/g, (token, name: string) =>
    Object.hasOwn(values, name) ? String(values[name]) : token,
  );
}

const systemTheme = typeof matchMedia === "function" ? matchMedia("(prefers-color-scheme: dark)") : null;

export function observeSystemTheme() {
  systemTheme?.addEventListener("change", applyPreferences);
  return () => systemTheme?.removeEventListener("change", applyPreferences);
}

export function applyPreferences() {
  const locale = currentLocale();
  document.documentElement.dataset.theme = preferences.theme;
  document.documentElement.dataset.resolvedTheme = preferences.theme === "auto"
    ? (systemTheme?.matches ? "dark" : "light")
    : preferences.theme;
  document.documentElement.lang = locale;
}

export function savePreferences() {
  localStorage.setItem(storageKey, JSON.stringify(preferences));
}

export function localizedError(error: unknown, fallback: MessageKey = "operationFailed"): string {
  if (error instanceof Error && error.cause === "duplicateCategory") return t("duplicateCategory");
  const detail = friendlyError(error);
  if (currentLocale() === "zh-CN") return detail;
  console.error(error);

  if (detail.startsWith("已存在名为")) return t("duplicateCategory");
  if (detail.includes("启动参数") || detail.includes("自定义参数")) return t("invalidArgs");
  return t(fallback);
}
import { friendlyError } from "./detect";
import { messages, type Locale, type MessageKey, type MessageValues } from "./messages";

export const locales: Record<Locale, string> = {
  en: "English",
  zh: "简体中文",
  hi: "हिन्दी",
  es: "Español",
  ar: "العربية",
  fr: "Français",
  bn: "বাংলা",
  pt: "Português",
  id: "Bahasa Indonesia",
  ur: "اردو",
};

export type Theme = "light" | "dark" | "auto";
export type LocaleChoice = Locale | "system";

function isLocale(value: string): value is Locale {
  return Object.hasOwn(locales, value);
}

export function systemLocale(languages: readonly string[]): Locale {
  for (const language of languages) {
    const base = language.toLowerCase().split("-")[0];
    if (isLocale(base)) return base;
  }
  return "en";
}

const storageKey = "launchdock.preferences";

function readPreferences(): { theme: Theme; language: LocaleChoice } {
  try {
    const saved = JSON.parse(localStorage.getItem(storageKey) ?? "{}");
    return {
      theme: saved.theme === "light" || saved.theme === "dark" ? saved.theme : "auto",
      language: typeof saved.language === "string" && isLocale(saved.language) ? saved.language : "system",
    };
  } catch {
    return { theme: "auto", language: "system" };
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

export function t(key: MessageKey, values: MessageValues = {}): string {
  return messages[key][currentLocale()].replace(/\{(\w+)\}/g, (token, name: string) =>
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
  document.documentElement.lang = locale === "zh" ? "zh-Hans" : locale;
  document.documentElement.dir = locale === "ar" || locale === "ur" ? "rtl" : "ltr";
}

export function savePreferences() {
  localStorage.setItem(storageKey, JSON.stringify(preferences));
}

export function localizedError(error: unknown, fallback: MessageKey = "operationFailed"): string {
  if (error instanceof Error && error.cause === "duplicateCategory") return t("duplicateCategory");
  const detail = friendlyError(error);
  if (currentLocale() === "zh") return detail;
  console.error(error);

  if (detail.startsWith("已存在名为")) return t("duplicateCategory");
  if (detail.includes("启动参数") || detail.includes("自定义参数")) return t("invalidArgs");
  return t(fallback);
}
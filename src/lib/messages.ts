import en from "./locales/en";
import zhCN from "./locales/zh-CN";
import zhTW from "./locales/zh-TW";
import fr from "./locales/fr";
import de from "./locales/de";
import it from "./locales/it";
import es from "./locales/es";
import ja from "./locales/ja";
import ko from "./locales/ko";
import ru from "./locales/ru";
import ptBR from "./locales/pt-BR";
import tr from "./locales/tr";
import pl from "./locales/pl";
import cs from "./locales/cs";
import hu from "./locales/hu";

export const locales = {
  en: "English (US)",
  "zh-CN": "简体中文",
  "zh-TW": "繁體中文",
  fr: "Français",
  de: "Deutsch",
  it: "Italiano",
  es: "Español",
  ja: "日本語",
  ko: "한국어",
  ru: "Русский",
  "pt-BR": "Português (Brasil)",
  tr: "Türkçe",
  pl: "Polski",
  cs: "Čeština",
  hu: "Magyar",
} as const;

export type Locale = keyof typeof locales;
export type MessageKey = keyof typeof en;
export type MessageValues = Record<string, string | number>;

export const messages = {
  en,
  "zh-CN": zhCN,
  "zh-TW": zhTW,
  fr,
  de,
  it,
  es,
  ja,
  ko,
  ru,
  "pt-BR": ptBR,
  tr,
  pl,
  cs,
  hu,
} satisfies Record<Locale, Record<MessageKey, string>>;

export function matchLocale(language: string): Locale | undefined {
  const [base, ...subtags] = language.toLowerCase().split(/[-_]/);
  if (base === "zh") {
    if (subtags.includes("hans")) return "zh-CN";
    return subtags.some((tag) => ["hant", "tw", "hk", "mo"].includes(tag)) ? "zh-TW" : "zh-CN";
  }
  if (base === "pt") return "pt-BR";
  return Object.hasOwn(locales, base) ? (base as Locale) : undefined;
}

export function systemLocale(languages: readonly string[]): Locale {
  for (const language of languages) {
    const matched = matchLocale(language);
    if (matched) return matched;
  }
  return "en";
}
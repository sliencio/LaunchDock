import { describe, expect, it } from "vitest";
import { locales, matchLocale, messages, systemLocale } from "./messages";

describe("界面语言", () => {
  it("按 VS Code 官方文档列出的语言与顺序提供选项", () => {
    expect(Object.keys(locales)).toEqual([
      "en", "zh-CN", "zh-TW", "fr", "de", "it", "es", "ja", "ko", "ru",
      "pt-BR", "tr", "pl", "cs", "hu",
    ]);
  });

  it("兼容旧版保存的简体中文和葡萄牙语", () => {
    expect(matchLocale("zh")).toBe("zh-CN");
    expect(matchLocale("pt")).toBe("pt-BR");
    expect(matchLocale("hi")).toBeUndefined();
    expect(matchLocale("ur")).toBeUndefined();
  });

  it("按系统语言优先级匹配地区和文字变体", () => {
    expect(systemLocale(["zh-Hans-HK"])).toBe("zh-CN");
    expect(systemLocale(["zh-TW"])).toBe("zh-TW");
    expect(systemLocale(["zh-Hant-MO"])).toBe("zh-TW");
    expect(systemLocale(["zh_HK"])).toBe("zh-TW");
    expect(systemLocale(["pt-PT"])).toBe("pt-BR");
    expect(systemLocale(["ar-EG", "de-AT", "en-US"])).toBe("de");
    expect(systemLocale(["ar-EG"])).toBe("en");
  });

  it("各语言覆盖相同的文案键和插值参数", () => {
    const tokens = (value: string) => Array.from(value.matchAll(/\{\w+\}/g), ([token]) => token).sort();

    for (const [locale, catalog] of Object.entries(messages)) {
      expect(Object.keys(catalog).sort(), locale).toEqual(Object.keys(messages.en).sort());

      for (const [key, text] of Object.entries(messages.en)) {
        const translated = catalog[key as keyof typeof messages.en];
        expect(translated.trim(), locale + ": " + key).not.toBe("");
        expect(tokens(translated), locale + ": " + key).toEqual(tokens(text));
      }
    }
  });
});
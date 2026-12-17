import { describe, expect, it } from "vitest";
import { adjustDropIndex, baseName, guessKind, normalizeUrl, suggestName } from "./detect";

describe("normalizeUrl", () => {
  it("keeps full urls untouched", () => {
    expect(normalizeUrl("https://example.com/a?b=1")).toBe("https://example.com/a?b=1");
    expect(normalizeUrl("http://example.com")).toBe("http://example.com");
  });

  it("adds https to bare domains", () => {
    expect(normalizeUrl("example.com")).toBe("https://example.com");
    expect(normalizeUrl("www.example.com/docs")).toBe("https://www.example.com/docs");
    expect(normalizeUrl("  sub.example.co.uk  ")).toBe("https://sub.example.co.uk");
  });

  it("leaves unsupported values for the backend to reject", () => {
    expect(normalizeUrl("ftp://example.com")).toBe("ftp://example.com");
    expect(normalizeUrl("")).toBe("");
  });
});

describe("guessKind", () => {
  it("recognizes urls", () => {
    expect(guessKind("https://example.com")).toBe("url");
    expect(guessKind("example.com")).toBe("url");
    expect(guessKind("example.com/with/path?x=1")).toBe("url");
  });

  it("recognizes windows paths", () => {
    expect(guessKind("C:\\Users\\me\\note.txt")).toBe("file");
    expect(guessKind("C:\\Program Files\\App\\app.exe")).toBe("app");
    expect(guessKind("C:\\Users\\me\\Documents\\")).toBe("directory");
  });

  it("recognizes posix paths", () => {
    expect(guessKind("/home/me/note.txt")).toBe("file");
    expect(guessKind("/Applications/Safari.app")).toBe("app");
    expect(guessKind("/home/me/Documents/")).toBe("directory");
    expect(guessKind("./README.md")).toBe("file");
  });

  it("识别 PowerShell 和 macOS 命令脚本", () => {
    expect(guessKind("C:\\tools\\start.PS1")).toBe("app");
    expect(guessKind("/Users/me/Scripts/start.command")).toBe("app");
    expect(suggestName("C:\\tools\\start.ps1", "app")).toBe("start");
    expect(suggestName("/Users/me/Scripts/start.command", "app")).toBe("start");
  });

  it("ignores empty input and unsupported schemes", () => {
    expect(guessKind("   ")).toBeNull();
    expect(guessKind("ftp://example.com")).toBeNull();
    expect(guessKind("mailto:me@example.com")).toBeNull();
    expect(guessKind("not a path or url")).toBeNull();
  });
});

describe("baseName", () => {
  it("handles mixed separators", () => {
    expect(baseName("C:\\Users\\me\\note.txt")).toBe("note.txt");
    expect(baseName("/home/me/folder/")).toBe("folder");
    expect(baseName("https://example.com/docs")).toBe("docs");
  });
});

describe("adjustDropIndex", () => {
  it("keeps the index when the item moves downwards", () => {
    // [a, b, c], dragging a (from 0) to the end (raw 3) -> index 2 without a.
    expect(adjustDropIndex(0, 3)).toBe(2);
  });

  it("keeps the index when the item moves upwards", () => {
    // [a, b, c], dragging c (from 2) above a (raw 0) -> index 0.
    expect(adjustDropIndex(2, 0)).toBe(0);
  });

  it("handles the no-move slots", () => {
    expect(adjustDropIndex(1, 1)).toBe(1);
    expect(adjustDropIndex(1, 2)).toBe(1);
  });

  it("does not adjust when the dragged item is not in the list", () => {
    expect(adjustDropIndex(-1, 4)).toBe(4);
  });
});

describe("suggestName", () => {
  it("uses the host for urls", () => {
    expect(suggestName("https://www.example.com/docs", "url")).toBe("example.com");
    expect(suggestName("example.com", "url")).toBe("example.com");
  });

  it("为 GitHub 仓库链接使用仓库名", () => {
    expect(suggestName("github.com/sliencio/LaunchDock", "url")).toBe("LaunchDock");
    expect(suggestName("https://github.com/sliencio/LaunchDock.git", "url")).toBe("LaunchDock");
    expect(suggestName("https://github.com/sliencio/LaunchDock/issues/8", "url")).toBe("LaunchDock");
    expect(suggestName("https://github.com/sliencio/", "url")).toBe("github.com");
    expect(suggestName("https://github.com/topics/desktop", "url")).toBe("github.com");
    expect(suggestName("https://github.com/orgs/example/repositories", "url")).toBe("github.com");
  });

  it("uses the file name without launch extensions", () => {
    expect(suggestName("C:\\tools\\notepad.exe", "app")).toBe("notepad");
    expect(suggestName("/home/me/report.pdf", "file")).toBe("report.pdf");
    expect(suggestName("/home/me/Documents/", "directory")).toBe("Documents");
  });

  it("returns an empty string for empty input", () => {
    expect(suggestName("  ", "file")).toBe("");
  });
});

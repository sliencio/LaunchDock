import type { TargetKind } from "./types";

const HTTP_URL = /^https?:\/\//i;
const DOMAIN = /^[a-z0-9]([a-z0-9-]*[a-z0-9])?(\.[a-z0-9]([a-z0-9-]*[a-z0-9])?)+(:\d+)?([/?#].*)?$/i;
const WINDOWS_DRIVE = /^[a-zA-Z]:[\\/]/;
const APP_EXTENSION = /\.(exe|lnk|bat|cmd|com|ps1|desktop|app|command)$/i;

const GITHUB_SECTIONS = new Set([
  "about", "account", "apps", "codespaces", "collections", "contact", "enterprise", "events",
  "explore", "features", "issues", "login", "logout", "marketplace", "new", "notifications",
  "organizations", "orgs", "pricing", "pulls", "search", "security", "settings", "signup",
  "sponsors", "topics", "trending", "users",
]);

function githubRepository(url: URL, host: string): string | undefined {
  if (host !== "github.com") return;

  const [, owner, segment] = url.pathname.split("/");
  if (!owner || !segment || GITHUB_SECTIONS.has(owner.toLowerCase())) return;

  const repository = segment.replace(/\.git$/i, "");
  if (/^[\w-]+$/.test(owner) && /^[\w.-]+$/.test(repository)) return repository;
}

/** Adds https:// to bare domains so the backend always receives a full URL. */
export function normalizeUrl(value: string): string {
  const trimmed = value.trim();
  if (!trimmed) return trimmed;
  if (HTTP_URL.test(trimmed)) return trimmed;
  if (DOMAIN.test(trimmed)) return `https://${trimmed}`;
  return trimmed;
}

function looksLikePath(value: string): boolean {
  return (
    WINDOWS_DRIVE.test(value) ||
    value.startsWith("/") ||
    value.startsWith("\\") ||
    value.startsWith("~") ||
    value.startsWith("./") ||
    value.startsWith("../") ||
    value.includes("/") ||
    value.includes("\\")
  );
}

/**
 * Guesses the target kind while the user types or pastes. Returns null when
 * there is not enough information, in which case the current choice is kept.
 */
export function guessKind(value: string): TargetKind | null {
  const trimmed = value.trim();
  if (!trimmed) return null;

  if (HTTP_URL.test(trimmed)) return "url";

  const isWindowsPath = WINDOWS_DRIVE.test(trimmed);
  const hasOtherScheme = /^[a-z][a-z0-9+.-]*:/i.test(trimmed) && !isWindowsPath;
  if (hasOtherScheme) return null;

  // Bare domains win over path detection: "example.com/docs" is a URL, while
  // "docs/report.pdf" has no domain-shaped first segment and falls through.
  if (!isWindowsPath && DOMAIN.test(trimmed)) {
    return "url";
  }

  if (!looksLikePath(trimmed)) return null;
  if (APP_EXTENSION.test(trimmed)) return "app";
  if (/[\\/]$/.test(trimmed)) return "directory";
  return "file";
}

/** Last path segment, for Windows and POSIX paths alike. */
export function baseName(value: string): string {
  const trimmed = value.trim().replace(/[\\/]+$/, "");
  const parts = trimmed.split(/[\\/]/);
  return parts[parts.length - 1] || trimmed;
}

/** Display name used when the name field is left empty. */
export function suggestName(target: string, kind: TargetKind): string {
  const trimmed = target.trim();
  if (!trimmed) return "";

  if (kind === "url") {
    try {
      const url = new URL(HTTP_URL.test(trimmed) ? trimmed : `https://${trimmed}`);
      const host = url.hostname.replace(/^www\./i, "");
      return githubRepository(url, host) ?? (host || trimmed);
    } catch {
      return trimmed;
    }
  }

  return baseName(trimmed).replace(APP_EXTENSION, "");
}

export function friendlyError(error: unknown): string {
  if (typeof error === "string" && error) return error;
  if (error instanceof Error) return error.message;
  return String(error);
}

/**
 * Converts a raw drop slot (0..len in the current list) to the index that the
 * backend expects, where the dragged item is not part of the list.
 */
export function adjustDropIndex(from: number, raw: number): number {
  if (from < 0) return raw;
  return from < raw ? raw - 1 : raw;
}

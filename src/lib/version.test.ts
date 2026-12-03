import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

const read = (path: string) => readFileSync(new URL(path, import.meta.url), "utf8");

describe("application version", () => {
  it("keeps the desktop, npm, and Rust package versions in sync", () => {
    const config = JSON.parse(read("../../src-tauri/tauri.conf.json"));
    const npm = JSON.parse(read("../../package.json"));
    const lock = JSON.parse(read("../../package-lock.json"));
    const cargo = read("../../src-tauri/Cargo.toml").match(/^version\s*=\s*"([^"]+)"/m)?.[1];
    const cargoLock = read("../../src-tauri/Cargo.lock").match(/name = "launchdock"\r?\nversion = "([^"]+)"/)?.[1];
    expect([npm.version, lock.version, lock.packages[""].version, cargo, cargoLock]).toEqual(
      Array(5).fill(config.version),
    );
  });
});

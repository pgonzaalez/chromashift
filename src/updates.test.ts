import assert from "node:assert/strict";
import { describe, it } from "node:test";
import {
  isNewerVersion,
  parseGithubRelease,
  parseSemVer,
  pickWindowsInstaller,
  statusFromCheck,
} from "./updates.ts";

describe("semver", () => {
  it("parses tags with or without a v prefix", () => {
    assert.deepEqual(parseSemVer("v0.3.1"), { major: 0, minor: 3, patch: 1 });
    assert.deepEqual(parseSemVer("0.4.0"), { major: 0, minor: 4, patch: 0 });
    assert.equal(parseSemVer("nightly"), null);
  });

  it("detects newer GitHub release tags", () => {
    assert.equal(isNewerVersion("v0.3.1", "0.3.0"), true);
    assert.equal(isNewerVersion("v0.4.0", "v0.3.9"), true);
    assert.equal(isNewerVersion("v0.4.0", "0.4.0"), false);
    assert.equal(isNewerVersion("v0.4.1", "0.4.0"), true);
    assert.equal(isNewerVersion("v0.3.0", "0.3.0"), false);
    assert.equal(isNewerVersion("v0.2.9", "0.3.0"), false);
  });
});

describe("github release parsing", () => {
  it("marks a newer release as available and prefers the setup exe", () => {
    const parsed = parseGithubRelease(
      {
        tag_name: "v0.3.1",
        html_url: "https://github.com/pgonzaalez/chromashift/releases/tag/v0.3.1",
        published_at: "2026-12-20T10:00:00Z",
        body: "Per-display targeting\n\nConfirmation before apply.",
        assets: [
          {
            name: "ChromaShift_0.3.1_x64_en-US.msi",
            browser_download_url:
              "https://github.com/pgonzaalez/chromashift/releases/download/v0.3.1/ChromaShift_0.3.1_x64_en-US.msi",
          },
          {
            name: "ChromaShift_0.3.1_x64-setup.exe",
            browser_download_url:
              "https://github.com/pgonzaalez/chromashift/releases/download/v0.3.1/ChromaShift_0.3.1_x64-setup.exe",
          },
        ],
      },
      "0.3.0",
    );
    assert.equal(parsed.status, "available");
    assert.equal(parsed.latestVersion, "0.3.1");
    assert.equal(
      parsed.downloadUrl,
      "https://github.com/pgonzaalez/chromashift/releases/download/v0.3.1/ChromaShift_0.3.1_x64-setup.exe",
    );
    const status = statusFromCheck(parsed, 1);
    assert.equal(status.kind, "available");
  });

  it("treats the running version as current", () => {
    const parsed = parseGithubRelease(
      {
        tag_name: "v0.3.0",
        html_url: "https://github.com/pgonzaalez/chromashift/releases/tag/v0.3.0",
        published_at: "2026-12-19T12:00:00Z",
        body: "Current build",
        assets: [],
      },
      "0.3.0",
    );
    assert.equal(parsed.status, "current");
    assert.equal(statusFromCheck(parsed, 1).kind, "current");
  });

  it("picks a setup executable when present", () => {
    assert.equal(
      pickWindowsInstaller([
        { name: "notes.txt", browser_download_url: "https://example.invalid/notes.txt" },
        {
          name: "ChromaShift_0.3.0_x64-setup.exe",
          browser_download_url: "https://example.invalid/setup.exe",
        },
      ]),
      "https://example.invalid/setup.exe",
    );
  });
});

import { invoke } from "@tauri-apps/api/core";
import { isTauri } from "./api";

export const GITHUB_LATEST_RELEASE_URL =
  "https://api.github.com/repos/pgonzaalez/chromashift/releases/latest";
export const GITHUB_RELEASES_PAGE = "https://github.com/pgonzaalez/chromashift/releases/latest";

export type SemVer = { major: number; minor: number; patch: number };

export type GithubReleaseAsset = {
  name?: string;
  browser_download_url?: string;
};

export type GithubReleasePayload = {
  tag_name?: string;
  html_url?: string;
  published_at?: string;
  body?: string;
  assets?: GithubReleaseAsset[];
};

export type UpdateCheckResult = {
  status: "available" | "current" | "unavailable";
  currentVersion: string;
  latestVersion: string | null;
  releaseDate: string | null;
  notes: string | null;
  downloadUrl: string | null;
  releaseUrl: string | null;
  reason: "offline" | "rateLimit" | "notFound" | null;
};

export type UpdateStatus =
  | { kind: "idle" }
  | { kind: "checking" }
  | { kind: "current"; version: string; checkedAt: number }
  | {
      kind: "available";
      currentVersion: string;
      version: string;
      notes: string;
      releaseDate: string | null;
      downloadUrl: string;
      releaseUrl: string;
      checkedAt: number;
    }
  | { kind: "unavailable"; reason: "offline" | "rateLimit" | "notFound"; checkedAt: number };

export function parseSemVer(value: string): SemVer | null {
  const trimmed = value.trim().replace(/^[vV]/, "");
  const core = trimmed.split(/[-+]/)[0] ?? trimmed;
  const parts = core.split(".");
  if (parts.length < 1 || parts.length > 3) return null;
  const major = Number(parts[0]);
  const minor = Number(parts[1] ?? "0");
  const patch = Number(parts[2] ?? "0");
  if (![major, minor, patch].every((part) => Number.isInteger(part) && part >= 0)) {
    return null;
  }
  return { major, minor, patch };
}

export function compareSemVer(a: SemVer, b: SemVer): number {
  if (a.major !== b.major) return a.major - b.major;
  if (a.minor !== b.minor) return a.minor - b.minor;
  return a.patch - b.patch;
}

export function isNewerVersion(latest: string, current: string): boolean {
  const left = parseSemVer(latest);
  const right = parseSemVer(current);
  if (!left || !right) return false;
  return compareSemVer(left, right) > 0;
}

export function summarizeNotes(body: string): string {
  const cleaned = body
    .split("\n")
    .map((line) => line.trim())
    .filter(Boolean)
    .slice(0, 6)
    .join(" ");
  return cleaned.length > 280 ? `${cleaned.slice(0, 277)}…` : cleaned;
}

export function pickWindowsInstaller(assets: GithubReleaseAsset[] | undefined): string | null {
  const list = assets ?? [];
  const setup = list.find((asset) => {
    const name = asset.name?.toLowerCase() ?? "";
    return name.endsWith(".exe") && (name.includes("setup") || name.includes("chromashift"));
  });
  if (setup?.browser_download_url) return setup.browser_download_url;
  return list.find((asset) => asset.name?.toLowerCase().endsWith(".exe"))?.browser_download_url ?? null;
}

export function parseGithubRelease(
  payload: GithubReleasePayload,
  currentVersion: string,
): UpdateCheckResult {
  const tag = payload.tag_name?.trim() ?? "";
  if (!tag) {
    return unavailable(currentVersion, "offline");
  }
  const latestVersion = tag.replace(/^[vV]/, "");
  const downloadUrl = pickWindowsInstaller(payload.assets) ?? payload.html_url ?? GITHUB_RELEASES_PAGE;
  const notes = payload.body ? summarizeNotes(payload.body) : "";
  return {
    status: isNewerVersion(tag, currentVersion) ? "available" : "current",
    currentVersion: currentVersion.replace(/^[vV]/, ""),
    latestVersion,
    releaseDate: payload.published_at ?? null,
    notes: notes || null,
    downloadUrl,
    releaseUrl: payload.html_url ?? GITHUB_RELEASES_PAGE,
    reason: null,
  };
}

export function statusFromCheck(result: UpdateCheckResult, checkedAt = Date.now()): UpdateStatus {
  if (result.status === "available" && result.latestVersion) {
    return {
      kind: "available",
      currentVersion: result.currentVersion,
      version: result.latestVersion,
      notes: result.notes ?? "",
      releaseDate: result.releaseDate,
      downloadUrl: result.downloadUrl ?? result.releaseUrl ?? GITHUB_RELEASES_PAGE,
      releaseUrl: result.releaseUrl ?? GITHUB_RELEASES_PAGE,
      checkedAt,
    };
  }
  if (result.status === "current") {
    return { kind: "current", version: result.currentVersion, checkedAt };
  }
  return {
    kind: "unavailable",
    reason: result.reason ?? "offline",
    checkedAt,
  };
}

function unavailable(
  currentVersion: string,
  reason: "offline" | "rateLimit" | "notFound",
): UpdateCheckResult {
  return {
    status: "unavailable",
    currentVersion: currentVersion.replace(/^[vV]/, ""),
    latestVersion: null,
    releaseDate: null,
    notes: null,
    downloadUrl: null,
    releaseUrl: GITHUB_RELEASES_PAGE,
    reason,
  };
}

export async function checkForAppUpdate(currentVersion: string): Promise<UpdateStatus> {
  try {
    if (isTauri()) {
      const result = await invoke<UpdateCheckResult>("check_github_update");
      return statusFromCheck(result);
    }
    const response = await fetch(GITHUB_LATEST_RELEASE_URL, {
      headers: {
        Accept: "application/vnd.github+json",
      },
    });
    if (!response.ok) {
      const reason =
        response.status === 404 ? "notFound" : response.status === 403 || response.status === 429 ? "rateLimit" : "offline";
      return statusFromCheck(unavailable(currentVersion, reason));
    }
    const payload = (await response.json()) as GithubReleasePayload;
    return statusFromCheck(parseGithubRelease(payload, currentVersion));
  } catch {
    return statusFromCheck(unavailable(currentVersion, "offline"));
  }
}

export async function openUpdateDownload(url: string): Promise<void> {
  if (isTauri()) {
    await invoke("open_external_url", { url });
    return;
  }
  window.open(url, "_blank", "noopener,noreferrer");
}

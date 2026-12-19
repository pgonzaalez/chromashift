import { check, type Update } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";
import { updaterConfigured } from "./api";

export type UpdateErrorCode =
  | "updates.notConfigured"
  | "updates.checkFailed"
  | "updates.installFailed";

export type UpdateStatus =
  | { kind: "idle" }
  | { kind: "checking" }
  | { kind: "none" }
  | { kind: "available"; version: string; notes: string; update: Update }
  | { kind: "downloading"; version: string; progress: number }
  | { kind: "installing"; version: string }
  | { kind: "error"; code: UpdateErrorCode; silent: boolean };

export async function checkForAppUpdate(silent: boolean): Promise<UpdateStatus> {
  try {
    const configured = await updaterConfigured();
    if (!configured) {
      return silent
        ? { kind: "idle" }
        : { kind: "error", silent: false, code: "updates.notConfigured" };
    }

    const update = await check();
    if (!update) {
      return silent ? { kind: "idle" } : { kind: "none" };
    }

    return {
      kind: "available",
      version: update.version,
      notes: update.body ?? "",
      update,
    };
  } catch {
    return silent
      ? { kind: "idle" }
      : { kind: "error", silent: false, code: "updates.checkFailed" };
  }
}

export async function installAppUpdate(
  update: Update,
  onProgress: (progress: number) => void,
): Promise<void> {
  let downloaded = 0;
  let total = 0;
  await update.downloadAndInstall((event) => {
    if (event.event === "Started") {
      total = event.data.contentLength ?? 0;
      onProgress(0);
    } else if (event.event === "Progress") {
      downloaded += event.data.chunkLength;
      if (total > 0) {
        onProgress(Math.min(99, Math.round((downloaded / total) * 100)));
      }
    } else if (event.event === "Finished") {
      onProgress(100);
    }
  });
  await relaunch();
}

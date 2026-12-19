import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type {
  AppConfig,
  BackendStatus,
  ColorAdjustments,
  ProcessInfo,
  RuntimeState,
} from "./types";

export function isTauri(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export async function getState(): Promise<RuntimeState> {
  return invoke("get_state");
}

export async function saveConfig(config: AppConfig): Promise<RuntimeState> {
  return invoke("save_config", { config });
}

export async function applyProfile(profileId: string): Promise<RuntimeState> {
  return invoke("apply_profile", { profileId });
}

export async function previewAdjustments(
  adjustments: ColorAdjustments,
): Promise<RuntimeState> {
  return invoke("preview_adjustments", { adjustments });
}

export async function endPreview(): Promise<RuntimeState> {
  return invoke("end_preview");
}

export async function resetDefault(): Promise<RuntimeState> {
  return invoke("reset_default");
}

export async function setAutoSwitch(enabled: boolean): Promise<RuntimeState> {
  return invoke("set_auto_switch", { enabled });
}

export async function listProcesses(): Promise<ProcessInfo[]> {
  return invoke("list_processes");
}

export async function getBackendStatus(): Promise<BackendStatus> {
  return invoke("get_backend_status");
}

export async function curvePreview(
  adjustments: ColorAdjustments,
): Promise<[number, number, number][]> {
  return invoke("curve_preview", { adjustments });
}

export async function quitApp(): Promise<void> {
  return invoke("quit_app");
}

export async function updaterConfigured(): Promise<boolean> {
  return invoke("updater_configured");
}

export async function appVersion(): Promise<string> {
  return invoke("app_version");
}

export async function onState(
  handler: (state: RuntimeState) => void,
): Promise<UnlistenFn> {
  return listen<RuntimeState>("chromashift://state", (event) => {
    handler(event.payload);
  });
}

import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { resolveForeground } from "./matching";
import {
  DEFAULT_ADJUSTMENTS,
  type AppConfig,
  type BackendStatus,
  type ColorAdjustments,
  type ForegroundApp,
  type ProcessInfo,
  type RuntimeState,
} from "./types";

export function isTauri(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

let preview = createPreviewState();

export async function getState(): Promise<RuntimeState> {
  if (!isTauri()) return cloneState();
  return invoke("get_state");
}

export async function saveConfig(config: AppConfig): Promise<RuntimeState> {
  if (!isTauri()) {
    preview.config = structuredClone(config);
    preview.autoSwitch = config.settings.autoSwitch;
    if (preview.autoSwitch) {
      applyResolved(preview);
    } else if (
      preview.activeSource !== "custom" &&
      !preview.config.profiles.some((profile) => profile.id === preview.activeProfileId)
    ) {
      preview.activeProfileId = config.settings.defaultProfileId;
      preview.activeRuleId = null;
      preview.activeSource = "desktop";
    }
    return cloneState();
  }
  return invoke("save_config", { config });
}

export async function applyProfile(profileId: string): Promise<RuntimeState> {
  if (!isTauri()) {
    preview.activeProfileId = profileId;
    preview.activeRuleId = null;
    preview.activeSource = "manual";
    return cloneState();
  }
  return invoke("apply_profile", { profileId });
}

export async function previewAdjustments(
  adjustments: ColorAdjustments,
): Promise<RuntimeState> {
  if (!isTauri()) {
    void adjustments;
    return cloneState();
  }
  return invoke("preview_adjustments", { adjustments });
}

export async function endPreview(): Promise<RuntimeState> {
  if (!isTauri()) return cloneState();
  return invoke("end_preview");
}

export async function resetDefault(): Promise<RuntimeState> {
  if (!isTauri()) {
    preview.activeProfileId = preview.config.settings.defaultProfileId;
    preview.activeRuleId = null;
    preview.activeSource = "desktop";
    return cloneState();
  }
  return invoke("reset_default");
}

export async function setAutoSwitch(enabled: boolean): Promise<RuntimeState> {
  if (!isTauri()) {
    preview.autoSwitch = enabled;
    preview.config.settings.autoSwitch = enabled;
    if (enabled) applyResolved(preview);
    return cloneState();
  }
  return invoke("set_auto_switch", { enabled });
}

export async function listProcesses(): Promise<ProcessInfo[]> {
  if (!isTauri()) return previewProcesses();
  return invoke("list_processes");
}

export async function getBackendStatus(): Promise<BackendStatus> {
  if (!isTauri()) return preview.backend;
  return invoke("get_backend_status");
}

export async function curvePreview(
  adjustments: ColorAdjustments,
): Promise<[number, number, number][]> {
  if (!isTauri()) return fallbackCurve(adjustments);
  return invoke("curve_preview", { adjustments });
}

export async function quitApp(): Promise<void> {
  if (!isTauri()) return;
  return invoke("quit_app");
}

export async function updaterConfigured(): Promise<boolean> {
  if (!isTauri()) return false;
  return invoke("updater_configured");
}

export async function appVersion(): Promise<string> {
  if (!isTauri()) return "0.3.0";
  return invoke("app_version");
}

export async function confirmColor(
  adjustments: ColorAdjustments,
  displayId: string,
): Promise<RuntimeState> {
  if (!isTauri()) {
    const resolved =
      preview.backend.displays.find((display) => display.id === displayId)?.id ??
      preview.backend.displays.find((display) => display.primary)?.id ??
      displayId;
    preview.config.settings.targetDisplayId = resolved;
    preview.appliedDisplayId = resolved;
    preview.appliedAdjustments = { ...adjustments };
    preview.activeSource = "manual";
    preview.activeRuleId = null;
    return cloneState();
  }
  return invoke("confirm_color", { adjustments, displayId });
}

export async function setPreviewForeground(app: ForegroundApp): Promise<RuntimeState> {
  if (isTauri()) return getState();
  preview.foreground = app;
  if (preview.autoSwitch) applyResolved(preview);
  return cloneState();
}

export async function onState(handler: (state: RuntimeState) => void): Promise<UnlistenFn> {
  if (!isTauri()) {
    void handler;
    return () => undefined;
  }
  return listen<RuntimeState>("chromashift://state", (event) => {
    handler(event.payload);
  });
}

function cloneState(): RuntimeState {
  return structuredClone(preview);
}

function applyResolved(state: RuntimeState) {
  const path = state.foreground?.path || state.foreground?.name || "";
  const resolved = resolveForeground(path, state.config.appRules, state.config.settings.defaultProfileId);
  if (resolved.kind === "custom") {
    state.activeSource = "custom";
    state.activeRuleId = resolved.ruleId;
    state.activeProfileId = "";
  } else if (resolved.kind === "profile") {
    state.activeSource = "profile";
    state.activeRuleId = resolved.ruleId;
    state.activeProfileId = resolved.profileId;
  } else {
    state.activeSource = "desktop";
    state.activeRuleId = null;
    state.activeProfileId = resolved.profileId;
  }
}

function createPreviewState(): RuntimeState {
  const state: RuntimeState = {
    config: {
      profiles: [
        { id: "default", name: "Default", ...DEFAULT_ADJUSTMENTS },
        {
          id: "gaming",
          name: "Gaming / FPS",
          ...DEFAULT_ADJUSTMENTS,
          contrast: 1.12,
          gamma: 1.05,
          vibrance: 70,
        },
        {
          id: "night",
          name: "Night / Reading",
          ...DEFAULT_ADJUSTMENTS,
          brightness: 0.86,
          temperature: 4200,
          vibrance: 8,
        },
        {
          id: "cinema",
          name: "Cinema",
          ...DEFAULT_ADJUSTMENTS,
          contrast: 1.08,
          temperature: 5600,
          vibrance: 42,
        },
      ],
      appRules: [],
      hotkeys: [
        { id: "hk-reset", accelerator: "Ctrl+Alt+0", action: { type: "resetDefault" } },
        {
          id: "hk-gaming",
          accelerator: "Ctrl+Alt+1",
          action: { type: "activateProfile", profileId: "gaming" },
        },
        {
          id: "hk-night",
          accelerator: "Ctrl+Alt+2",
          action: { type: "activateProfile", profileId: "night" },
        },
        {
          id: "hk-cinema",
          accelerator: "Ctrl+Alt+3",
          action: { type: "activateProfile", profileId: "cinema" },
        },
        { id: "hk-toggle-auto", accelerator: "Ctrl+Alt+P", action: { type: "toggleAutoSwitch" } },
      ],
      settings: {
        autoSwitch: true,
        startWithWindows: false,
        restoreOnExit: true,
        minimizeToTray: true,
        defaultProfileId: "default",
        language: "es",
        theme: "dark",
        targetDisplayId: "\\\\.\\DISPLAY1",
      },
    },
    activeProfileId: "default",
    activeRuleId: null,
    activeSource: "desktop",
    autoSwitch: true,
    foreground: {
      pid: 1002,
      name: "Code.exe",
      path: "C:\\Users\\demo\\AppData\\Local\\Programs\\Microsoft VS Code\\Code.exe",
    },
    backend: {
      platform: "linux",
      gammaAvailable: false,
      gammaDetail:
        "Gamma ramp control is available on Windows via SetDeviceGammaRamp. This build is using the development stub.",
      displays: [
        {
          id: "\\\\.\\DISPLAY1",
          name: "Mock display (non-Windows stub)",
          deviceName: "\\\\.\\DISPLAY1",
          primary: true,
          isPrimary: true,
          x: 0,
          y: 0,
          width: 1920,
          height: 1080,
        },
        {
          id: "\\\\.\\DISPLAY2",
          name: "Mock display 2",
          deviceName: "\\\\.\\DISPLAY2",
          primary: false,
          isPrimary: false,
          x: 1920,
          y: 0,
          width: 2560,
          height: 1440,
        },
      ],
      gpuBackends: [
        {
          vendor: "NVIDIA",
          available: false,
          library: "nvapi64.dll",
          detail: "NVAPI is loaded dynamically on Windows. Unavailable in this environment.",
        },
        {
          vendor: "AMD ADL",
          available: false,
          library: "atiadlxx.dll",
          detail: "AMD ADL is loaded dynamically on Windows. Unavailable in this environment.",
        },
      ],
    },
    lastError: null,
    appliedAdjustments: { ...DEFAULT_ADJUSTMENTS },
    appliedDisplayId: "\\\\.\\DISPLAY1",
  };
  return state;
}

function previewProcesses(): ProcessInfo[] {
  return [
    {
      pid: 1002,
      name: "Code.exe",
      path: "C:\\Users\\demo\\AppData\\Local\\Programs\\Microsoft VS Code\\Code.exe",
      title: "Visual Studio Code",
    },
    {
      pid: 1001,
      name: "cs2.exe",
      path: "C:\\Games\\cs2.exe",
      title: "Counter-Strike 2",
    },
    {
      pid: 1004,
      name: "chrome.exe",
      path: "C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe",
      title: "Google Chrome",
    },
    {
      pid: 1005,
      name: "notepad.exe",
      path: "C:\\Windows\\System32\\notepad.exe",
      title: "Notepad",
    },
  ];
}

function fallbackCurve(adjustments: ColorAdjustments): [number, number, number][] {
  return Array.from({ length: 256 }, (_, index) => {
    const x = index / 255;
    const y = Math.min(1, Math.max(0, ((x - 0.5) * adjustments.contrast + 0.5) * adjustments.brightness));
    const channels = adjustments.perChannelGamma
      ? [adjustments.gammaR, adjustments.gammaG, adjustments.gammaB]
      : [adjustments.gamma, adjustments.gamma, adjustments.gamma];
    return channels.map((gamma) => Math.pow(y, 1 / Math.max(gamma, 0.05))) as [
      number,
      number,
      number,
    ];
  });
}

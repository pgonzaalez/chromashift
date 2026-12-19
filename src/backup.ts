import {
  BUILTIN_PROFILE_IDS,
  DEFAULT_ADJUSTMENTS,
  DEFAULT_SCHEDULE,
  type AppConfig,
  type ColorAdjustments,
  type ColorProfile,
} from "./types";

export const BACKUP_SCHEMA_VERSION = 1;
export const BACKUP_APP_NAME = "ChromaShift";

export type ConfigBackup = {
  schemaVersion: number;
  app: string;
  exportedAt: string;
  config: AppConfig;
};

export function exportBackup(config: AppConfig, exportedAt = new Date().toISOString()): ConfigBackup {
  return {
    schemaVersion: BACKUP_SCHEMA_VERSION,
    app: BACKUP_APP_NAME,
    exportedAt,
    config: structuredClone(config),
  };
}

export function serializeBackup(config: AppConfig): string {
  return `${JSON.stringify(exportBackup(config), null, 2)}\n`;
}

export function parseBackup(raw: string): AppConfig {
  let value: unknown;
  try {
    value = JSON.parse(raw) as unknown;
  } catch {
    throw new Error("invalid JSON");
  }
  if (!isRecord(value)) {
    throw new Error("backup schema is invalid");
  }
  if ("schemaVersion" in value || "app" in value) {
    if (value.app !== BACKUP_APP_NAME) {
      throw new Error("this file is not a ChromaShift backup");
    }
    if (value.schemaVersion !== BACKUP_SCHEMA_VERSION) {
      throw new Error(`unsupported backup schema version ${String(value.schemaVersion)}`);
    }
    return validateConfig(value.config);
  }
  return validateConfig(value);
}

function validateConfig(value: unknown): AppConfig {
  if (!isRecord(value)) throw new Error("config JSON is invalid");
  if (!Array.isArray(value.profiles) || value.profiles.length === 0) {
    throw new Error("backup is missing profiles");
  }
  if (!Array.isArray(value.appRules) || !Array.isArray(value.hotkeys) || !isRecord(value.settings)) {
    throw new Error("config JSON is invalid");
  }
  const profiles = value.profiles.map((profile, index) => validateProfile(profile, index));
  const settings = value.settings;
  if (typeof settings.defaultProfileId !== "string") {
    throw new Error("config JSON is invalid");
  }
  return {
    profiles,
    appRules: value.appRules as AppConfig["appRules"],
    hotkeys: value.hotkeys as AppConfig["hotkeys"],
    settings: {
      autoSwitch: Boolean(settings.autoSwitch),
      startWithWindows: Boolean(settings.startWithWindows),
      restoreOnExit: settings.restoreOnExit !== false,
      minimizeToTray: settings.minimizeToTray !== false,
      defaultProfileId: settings.defaultProfileId,
      language: settings.language === "en" ? "en" : "es",
      theme: settings.theme === "light" ? "light" : "dark",
      targetDisplayId: typeof settings.targetDisplayId === "string" ? settings.targetDisplayId : "",
      bypass: Boolean(settings.bypass),
    },
    monitorAssignments: Array.isArray(value.monitorAssignments)
      ? (value.monitorAssignments as AppConfig["monitorAssignments"])
      : [],
    schedule: isRecord(value.schedule)
      ? {
          enabled: Boolean(value.schedule.enabled),
          dayProfileId:
            typeof value.schedule.dayProfileId === "string"
              ? value.schedule.dayProfileId
              : DEFAULT_SCHEDULE.dayProfileId,
          nightProfileId:
            typeof value.schedule.nightProfileId === "string"
              ? value.schedule.nightProfileId
              : DEFAULT_SCHEDULE.nightProfileId,
          nightStart:
            typeof value.schedule.nightStart === "string"
              ? value.schedule.nightStart
              : DEFAULT_SCHEDULE.nightStart,
          nightEnd:
            typeof value.schedule.nightEnd === "string" ? value.schedule.nightEnd : DEFAULT_SCHEDULE.nightEnd,
          displayIds: Array.isArray(value.schedule.displayIds)
            ? value.schedule.displayIds.filter((id): id is string => typeof id === "string")
            : [],
        }
      : { ...DEFAULT_SCHEDULE },
  };
}

function validateProfile(value: unknown, index: number): ColorProfile {
  if (!isRecord(value) || typeof value.id !== "string" || typeof value.name !== "string") {
    throw new Error(`profile ${index} is invalid`);
  }
  const adjustments = validateAdjustments(value);
  const builtin = (BUILTIN_PROFILE_IDS as readonly string[]).includes(value.id);
  return {
    id: value.id,
    name: value.name,
    builtin,
    accent: typeof value.accent === "string" && value.accent ? value.accent : "#0a84ff",
    icon: typeof value.icon === "string" && value.icon ? value.icon : "spark",
    ...adjustments,
  };
}

function validateAdjustments(value: Record<string, unknown>): ColorAdjustments {
  return {
    brightness: numberOr(value.brightness, DEFAULT_ADJUSTMENTS.brightness),
    contrast: numberOr(value.contrast, DEFAULT_ADJUSTMENTS.contrast),
    gamma: numberOr(value.gamma, DEFAULT_ADJUSTMENTS.gamma),
    gammaR: numberOr(value.gammaR, DEFAULT_ADJUSTMENTS.gammaR),
    gammaG: numberOr(value.gammaG, DEFAULT_ADJUSTMENTS.gammaG),
    gammaB: numberOr(value.gammaB, DEFAULT_ADJUSTMENTS.gammaB),
    perChannelGamma: Boolean(value.perChannelGamma),
    temperature: numberOr(value.temperature, DEFAULT_ADJUSTMENTS.temperature),
    vibrance: numberOr(value.vibrance, DEFAULT_ADJUSTMENTS.vibrance),
    gainR: numberOr(value.gainR, DEFAULT_ADJUSTMENTS.gainR),
    gainG: numberOr(value.gainG, DEFAULT_ADJUSTMENTS.gainG),
    gainB: numberOr(value.gainB, DEFAULT_ADJUSTMENTS.gainB),
  };
}

function numberOr(value: unknown, fallback: number): number {
  return typeof value === "number" && Number.isFinite(value) ? value : fallback;
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null;
}

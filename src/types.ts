export type ColorAdjustments = {
  brightness: number;
  contrast: number;
  gamma: number;
  gammaR: number;
  gammaG: number;
  gammaB: number;
  perChannelGamma: boolean;
  temperature: number;
  vibrance: number;
  gainR: number;
  gainG: number;
  gainB: number;
};

export type ColorProfile = ColorAdjustments & {
  id: string;
  name: string;
  builtin: boolean;
  accent: string;
  icon: string;
};

export type AppColorMode = "profile" | "custom";

export type AppRule = {
  id: string;
  executable: string;
  label: string;
  enabled: boolean;
  colorMode: AppColorMode;
  profileId: string;
  adjustments: ColorAdjustments;
};

export type HotkeyAction =
  | { type: "activateProfile"; profileId: string }
  | { type: "resetDefault" }
  | { type: "toggleAutoSwitch" };

export type HotkeyBinding = {
  id: string;
  accelerator: string;
  action: HotkeyAction;
};

export type AppLanguage = "es" | "en";
export type AppTheme = "dark" | "light";

export type Settings = {
  autoSwitch: boolean;
  startWithWindows: boolean;
  restoreOnExit: boolean;
  minimizeToTray: boolean;
  defaultProfileId: string;
  language: AppLanguage;
  theme: AppTheme;
  targetDisplayId: string;
  bypass: boolean;
};

export type MonitorAssignment = {
  displayId: string;
  profileId: string;
  adjustments: ColorAdjustments;
  source: ActiveColorSource;
};

export type ScheduleSettings = {
  enabled: boolean;
  dayProfileId: string;
  nightProfileId: string;
  nightStart: string;
  nightEnd: string;
  displayIds: string[];
};

export type AppConfig = {
  profiles: ColorProfile[];
  appRules: AppRule[];
  hotkeys: HotkeyBinding[];
  settings: Settings;
  monitorAssignments: MonitorAssignment[];
  schedule: ScheduleSettings;
};

export type DisplayInfo = {
  id: string;
  name: string;
  deviceName: string;
  primary: boolean;
  isPrimary: boolean;
  x: number;
  y: number;
  width: number;
  height: number;
};

export type GpuBackendStatus = {
  vendor: string;
  available: boolean;
  library: string;
  detail: string;
};

export type BackendStatus = {
  platform: string;
  gammaAvailable: boolean;
  gammaDetail: string;
  displays: DisplayInfo[];
  gpuBackends: GpuBackendStatus[];
};

export type ProcessInfo = {
  pid: number;
  name: string;
  path: string;
  title: string;
};

export type ForegroundApp = {
  pid: number;
  name: string;
  path: string;
};

export type ActiveColorSource = "desktop" | "profile" | "custom" | "manual";

export type RuntimeState = {
  config: AppConfig;
  activeProfileId: string;
  activeRuleId: string | null;
  activeSource: ActiveColorSource;
  autoSwitch: boolean;
  foreground: ForegroundApp | null;
  backend: BackendStatus;
  lastError: string | null;
  appliedAdjustments: ColorAdjustments;
  appliedDisplayId: string;
  bypass: boolean;
  schedulePeriod: "day" | "night" | null;
  scheduleNextSwitch: string | null;
};

export const DEFAULT_ADJUSTMENTS: ColorAdjustments = {
  brightness: 1,
  contrast: 1,
  gamma: 1,
  gammaR: 1,
  gammaG: 1,
  gammaB: 1,
  perChannelGamma: false,
  temperature: 6500,
  vibrance: 0,
  gainR: 1,
  gainG: 1,
  gainB: 1,
};

export const DEFAULT_SCHEDULE: ScheduleSettings = {
  enabled: false,
  dayProfileId: "default",
  nightProfileId: "night",
  nightStart: "21:00",
  nightEnd: "07:00",
  displayIds: [],
};

export const BUILTIN_PROFILE_IDS = ["default", "gaming", "night", "cinema"] as const;

export const PROFILE_ACCENTS = [
  "#0a84ff",
  "#32d74b",
  "#ff9f0a",
  "#bf5af2",
  "#ff375f",
  "#64d2ff",
  "#ffd60a",
  "#8e8e93",
] as const;

export const PROFILE_ICONS = ["spark", "moon", "game", "film", "circle", "sun", "eye", "star"] as const;

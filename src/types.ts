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
};

export type ColorProfile = ColorAdjustments & {
  id: string;
  name: string;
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
};

export type AppConfig = {
  profiles: ColorProfile[];
  appRules: AppRule[];
  hotkeys: HotkeyBinding[];
  settings: Settings;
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
};

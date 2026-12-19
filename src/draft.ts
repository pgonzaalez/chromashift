import { DEFAULT_ADJUSTMENTS, type ColorAdjustments, type DisplayInfo } from "./types";

export function cloneAdjustments(value: ColorAdjustments): ColorAdjustments {
  return {
    ...DEFAULT_ADJUSTMENTS,
    ...value,
    gainR: value.gainR ?? DEFAULT_ADJUSTMENTS.gainR,
    gainG: value.gainG ?? DEFAULT_ADJUSTMENTS.gainG,
    gainB: value.gainB ?? DEFAULT_ADJUSTMENTS.gainB,
  };
}

export function adjustmentsEqual(a: ColorAdjustments, b: ColorAdjustments): boolean {
  return (
    a.brightness === b.brightness &&
    a.contrast === b.contrast &&
    a.gamma === b.gamma &&
    a.gammaR === b.gammaR &&
    a.gammaG === b.gammaG &&
    a.gammaB === b.gammaB &&
    a.perChannelGamma === b.perChannelGamma &&
    a.temperature === b.temperature &&
    a.vibrance === b.vibrance &&
    a.gainR === b.gainR &&
    a.gainG === b.gainG &&
    a.gainB === b.gainB
  );
}

export function hasPendingChanges(
  draftAdjustments: ColorAdjustments,
  appliedAdjustments: ColorAdjustments,
  draftDisplayId: string,
  appliedDisplayId: string,
): boolean {
  return (
    !adjustmentsEqual(draftAdjustments, appliedAdjustments) || draftDisplayId !== appliedDisplayId
  );
}

export function resolveDisplayId(displays: DisplayInfo[], preferred: string): string {
  if (preferred && displays.some((display) => display.id === preferred || display.deviceName === preferred)) {
    return displays.find((display) => display.id === preferred || display.deviceName === preferred)?.id ?? preferred;
  }
  return displays.find((display) => display.primary || display.isPrimary)?.id ?? displays[0]?.id ?? "";
}

export function displayTitle(
  display: DisplayInfo,
  index: number,
  language: "es" | "en",
): string {
  const name = display.name.trim();
  if (
    !name ||
    name === display.id ||
    name === display.deviceName ||
    name.startsWith("\\\\.\\DISPLAY") ||
    name.startsWith("Mock display")
  ) {
    return language === "es" ? `Pantalla ${index}` : `Display ${index}`;
  }
  return name;
}

export function displayResolution(display: DisplayInfo): string {
  const width = display.width || 0;
  const height = display.height || 0;
  return `${width}×${height}`;
}

export const NEUTRAL_ADJUSTMENTS: ColorAdjustments = { ...DEFAULT_ADJUSTMENTS };

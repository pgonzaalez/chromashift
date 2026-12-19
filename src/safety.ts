import type { ColorAdjustments } from "./types";

export const SAFETY_COUNTDOWN_SECONDS = 15;

export function isExtremeAdjustments(adjustments: ColorAdjustments): boolean {
  if (adjustments.brightness <= 0.55) return true;
  if (adjustments.contrast <= 0.55 || adjustments.contrast >= 1.65) return true;
  if (adjustments.gamma <= 0.55 || adjustments.gamma >= 2.4) return true;
  if (
    adjustments.perChannelGamma &&
    (channelGammaExtreme(adjustments.gammaR) ||
      channelGammaExtreme(adjustments.gammaG) ||
      channelGammaExtreme(adjustments.gammaB))
  ) {
    return true;
  }
  if (gainExtreme(adjustments.gainR) || gainExtreme(adjustments.gainG) || gainExtreme(adjustments.gainB)) {
    return true;
  }
  if (adjustments.temperature <= 2000 || adjustments.temperature >= 9500) return true;
  return false;
}

function channelGammaExtreme(value: number): boolean {
  return value <= 0.55 || value >= 2.4;
}

function gainExtreme(value: number): boolean {
  return value <= 0.58 || value >= 1.18;
}

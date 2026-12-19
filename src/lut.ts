import type { ColorAdjustments } from "./types";
import { temperatureMultipliers } from "./colorPreview";

export const WINDOWS_GAMMA_MAX_DEVIATION = 32768;

export type RampChannel = number[];
export type GammaRamp = [RampChannel, RampChannel, RampChannel];

function applyCurve(
  sample: number,
  brightness: number,
  contrast: number,
  gamma: number,
  tint: number,
  gain: number,
): number {
  let y = sample;
  y = (y - 0.5) * contrast + 0.5;
  y *= brightness;
  y = Math.min(1, Math.max(0, y));
  const safeGamma = Math.max(gamma, 0.05);
  y = y ** (1 / safeGamma);
  y *= tint;
  y *= gain;
  return Math.min(1, Math.max(0, y));
}

function clampAdjustments(adjustments: ColorAdjustments): ColorAdjustments {
  return {
    ...adjustments,
    brightness: Math.min(1.6, Math.max(0.4, adjustments.brightness)),
    contrast: Math.min(1.8, Math.max(0.4, adjustments.contrast)),
    gamma: Math.min(2.8, Math.max(0.4, adjustments.gamma)),
    gammaR: Math.min(2.8, Math.max(0.4, adjustments.gammaR)),
    gammaG: Math.min(2.8, Math.max(0.4, adjustments.gammaG)),
    gammaB: Math.min(2.8, Math.max(0.4, adjustments.gammaB)),
    temperature: Math.min(10000, Math.max(1000, Math.round(adjustments.temperature))),
    vibrance: Math.min(100, Math.max(0, adjustments.vibrance)),
    gainR: Math.min(1.2, Math.max(0.5, adjustments.gainR)),
    gainG: Math.min(1.2, Math.max(0.5, adjustments.gainG)),
    gainB: Math.min(1.2, Math.max(0.5, adjustments.gainB)),
  };
}

export function clampWindowsGammaValue(index: number, value: number): number {
  const identity = index * 257;
  const min = Math.max(0, identity - WINDOWS_GAMMA_MAX_DEVIATION);
  const max = Math.min(65535, identity + WINDOWS_GAMMA_MAX_DEVIATION);
  return Math.min(max, Math.max(min, value));
}

export function identityRamp(): GammaRamp {
  const channel = Array.from({ length: 256 }, (_, i) => Math.min(65535, i * 257));
  return [[...channel], [...channel], [...channel]];
}

export function buildGammaRamp(adjustments: ColorAdjustments): GammaRamp {
  const adj = clampAdjustments(adjustments);
  const tint = temperatureMultipliers(adj.temperature);
  const gammaR = adj.perChannelGamma ? adj.gamma * adj.gammaR : adj.gamma;
  const gammaG = adj.perChannelGamma ? adj.gamma * adj.gammaG : adj.gamma;
  const gammaB = adj.perChannelGamma ? adj.gamma * adj.gammaB : adj.gamma;
  const gammas = [gammaR, gammaG, gammaB];
  const tints = [tint.r, tint.g, tint.b];
  const gains = [adj.gainR, adj.gainG, adj.gainB];
  const ramp: GammaRamp = [
    Array.from({ length: 256 }, () => 0),
    Array.from({ length: 256 }, () => 0),
    Array.from({ length: 256 }, () => 0),
  ];
  for (let channel = 0; channel < 3; channel += 1) {
    for (let i = 0; i < 256; i += 1) {
      const x = i / 255;
      const value = applyCurve(x, adj.brightness, adj.contrast, gammas[channel], tints[channel], gains[channel]);
      const raw = Math.round(value * 65535);
      ramp[channel][i] = clampWindowsGammaValue(i, raw);
    }
    for (let i = 1; i < 256; i += 1) {
      if (ramp[channel][i] < ramp[channel][i - 1]) {
        ramp[channel][i] = ramp[channel][i - 1];
      }
    }
  }
  return ramp;
}

export function rampToPreviewPoints(ramp: GammaRamp): [number, number, number][] {
  return Array.from({ length: 256 }, (_, i) => [
    ramp[0][i] / 65535,
    ramp[1][i] / 65535,
    ramp[2][i] / 65535,
  ]);
}

export function curvePoints(adjustments: ColorAdjustments): [number, number, number][] {
  return rampToPreviewPoints(buildGammaRamp(adjustments));
}

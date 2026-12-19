import type { ColorAdjustments } from "./types";

export type PreviewTint = {
  r: number;
  g: number;
  b: number;
};

function kelvinToRgb(kelvin: number): PreviewTint {
  const temp = Math.min(40000, Math.max(1000, kelvin)) / 100;
  const red =
    temp <= 66 ? 255 : Math.min(255, Math.max(0, 329.698727446 * (temp - 60) ** -0.1332047592));
  const green =
    temp <= 66
      ? Math.min(255, Math.max(0, 99.4708025861 * Math.log(temp) - 161.1195681661))
      : Math.min(255, Math.max(0, 288.1221695283 * (temp - 60) ** -0.0755148492));
  const blue =
    temp >= 66
      ? 255
      : temp <= 19
        ? 0
        : Math.min(255, Math.max(0, 138.5177312231 * Math.log(temp - 10) - 305.0447927307));
  return { r: red, g: green, b: blue };
}

export function temperatureMultipliers(kelvin: number): PreviewTint {
  const current = kelvinToRgb(kelvin);
  const daylight = kelvinToRgb(6500);
  return {
    r: Math.min(1.35, Math.max(0, current.r / daylight.r)),
    g: Math.min(1.35, Math.max(0, current.g / daylight.g)),
    b: Math.min(1.35, Math.max(0, current.b / daylight.b)),
  };
}

export function previewCssFilter(adjustments: ColorAdjustments): string {
  const brightness = Math.min(1.6, Math.max(0.4, adjustments.brightness));
  const contrast = Math.min(1.8, Math.max(0.4, adjustments.contrast));
  const saturate = 1 + Math.min(100, Math.max(0, adjustments.vibrance)) / 180;
  return `brightness(${brightness}) contrast(${contrast}) saturate(${saturate})`;
}

export function previewOverlay(adjustments: ColorAdjustments): string {
  const tint = temperatureMultipliers(adjustments.temperature);
  const gamma = adjustments.perChannelGamma
    ? (adjustments.gammaR + adjustments.gammaG + adjustments.gammaB) / 3
    : adjustments.gamma;
  const warmth = Math.max(0, tint.r - tint.b);
  const cool = Math.max(0, tint.b - tint.r);
  const gammaLift = Math.min(0.28, Math.max(-0.22, (gamma - 1) * 0.18));
  const alpha = Math.min(0.42, 0.08 + warmth * 0.28 + cool * 0.22 + Math.abs(gammaLift));
  const r = Math.round(255 * Math.min(1, tint.r * (adjustments.gainR ?? 1)));
  const g = Math.round(255 * Math.min(1, (tint.g + gammaLift) * (adjustments.gainG ?? 1)));
  const b = Math.round(255 * Math.min(1, tint.b * (adjustments.gainB ?? 1)));
  return `rgba(${r}, ${g}, ${b}, ${alpha.toFixed(3)})`;
}

export function ambientAura(adjustments: ColorAdjustments, theme: "dark" | "light"): {
  a: string;
  b: string;
  c: string;
} {
  const tint = temperatureMultipliers(adjustments.temperature);
  const lift = theme === "light" ? 0.22 : 0.34;
  const warm = Math.round(80 + tint.r * 140);
  const cool = Math.round(90 + tint.b * 140);
  const mid = Math.round(70 + adjustments.brightness * 80);
  return {
    a: `rgba(${warm}, ${Math.round(90 + tint.g * 70)}, ${Math.round(40 + tint.b * 40)}, ${lift})`,
    b: `rgba(${Math.round(40 + tint.r * 50)}, ${mid}, ${cool}, ${lift * 0.85})`,
    c: `rgba(${Math.round(120 + adjustments.vibrance)}, ${Math.round(70 + tint.g * 40)}, ${Math.round(160 - adjustments.temperature / 80)}, ${lift * 0.55})`,
  };
}

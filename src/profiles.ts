import type { ColorProfile } from "./types";
import type { MessageKey } from "./i18n/messages";

const CANONICAL_NAMES: Record<string, string> = {
  default: "Default",
  gaming: "Gaming / FPS",
  night: "Night / Reading",
  cinema: "Cinema",
};

const BUILTIN_KEYS: Record<string, MessageKey> = {
  default: "profiles.builtin.default",
  gaming: "profiles.builtin.gaming",
  night: "profiles.builtin.night",
  cinema: "profiles.builtin.cinema",
};

export function localizedProfileName(
  profile: Pick<ColorProfile, "id" | "name">,
  t: (key: MessageKey) => string,
): string {
  const key = builtinKey(profile);
  return key ? t(key) : profile.name;
}

/** Keep built-in profiles on their canonical stored name unless the user types a custom one. */
export function profileNameFromEditor(
  id: string,
  typed: string,
  t: (key: MessageKey) => string,
): string {
  const canonical = CANONICAL_NAMES[id];
  const key = BUILTIN_KEYS[id];
  if (!canonical || !key) return typed;
  if (typed === canonical || typed === t(key)) return canonical;
  return typed;
}

export function builtinKey(profile: Pick<ColorProfile, "id" | "name">): MessageKey | null {
  const canonical = CANONICAL_NAMES[profile.id];
  if (!canonical || profile.name !== canonical) return null;
  return BUILTIN_KEYS[profile.id] ?? null;
}

export function isNeutralAdjustments(value: {
  brightness: number;
  contrast: number;
  gamma: number;
  temperature: number;
  vibrance: number;
  perChannelGamma: boolean;
  gainR?: number;
  gainG?: number;
  gainB?: number;
}): boolean {
  return (
    value.brightness === 1 &&
    value.contrast === 1 &&
    value.gamma === 1 &&
    value.temperature === 6500 &&
    value.vibrance === 0 &&
    !value.perChannelGamma &&
    (value.gainR ?? 1) === 1 &&
    (value.gainG ?? 1) === 1 &&
    (value.gainB ?? 1) === 1
  );
}

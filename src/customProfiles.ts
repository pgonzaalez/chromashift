import {
  BUILTIN_PROFILE_IDS,
  DEFAULT_ADJUSTMENTS,
  PROFILE_ACCENTS,
  type ColorAdjustments,
  type ColorProfile,
} from "./types";

export function isBuiltinProfile(profile: Pick<ColorProfile, "id" | "builtin">): boolean {
  return profile.builtin || (BUILTIN_PROFILE_IDS as readonly string[]).includes(profile.id);
}

export function createCustomProfile(
  name: string,
  adjustments: ColorAdjustments,
  accent: string = PROFILE_ACCENTS[0],
  icon = "spark",
): ColorProfile {
  return {
    id: `profile-${crypto.randomUUID()}`,
    name: name.trim() || "Custom",
    builtin: false,
    accent,
    icon,
    ...adjustments,
  };
}

export function duplicateProfile(profile: ColorProfile, name: string): ColorProfile {
  return {
    ...profile,
    id: `profile-${crypto.randomUUID()}`,
    name,
    builtin: false,
  };
}

export function renameProfile(profiles: ColorProfile[], id: string, name: string): ColorProfile[] {
  return profiles.map((profile) => {
    if (profile.id !== id || isBuiltinProfile(profile)) return profile;
    return { ...profile, name: name.trim() || profile.name };
  });
}

export function updateProfile(
  profiles: ColorProfile[],
  id: string,
  patch: Partial<ColorProfile>,
): ColorProfile[] {
  return profiles.map((profile) => (profile.id === id ? { ...profile, ...patch, id: profile.id } : profile));
}

export function deleteCustomProfile(profiles: ColorProfile[], id: string): ColorProfile[] {
  const target = profiles.find((profile) => profile.id === id);
  if (!target || isBuiltinProfile(target)) return profiles;
  return profiles.filter((profile) => profile.id !== id);
}

export function adjustmentsFromProfile(profile: ColorProfile): ColorAdjustments {
  return {
    brightness: profile.brightness,
    contrast: profile.contrast,
    gamma: profile.gamma,
    gammaR: profile.gammaR,
    gammaG: profile.gammaG,
    gammaB: profile.gammaB,
    perChannelGamma: profile.perChannelGamma,
    temperature: profile.temperature,
    vibrance: profile.vibrance,
    gainR: profile.gainR ?? DEFAULT_ADJUSTMENTS.gainR,
    gainG: profile.gainG ?? DEFAULT_ADJUSTMENTS.gainG,
    gainB: profile.gainB ?? DEFAULT_ADJUSTMENTS.gainB,
  };
}

import type { AppRule, ColorAdjustments } from "./types";

export type ResolvedColor =
  | { kind: "profile"; ruleId: string; profileId: string }
  | { kind: "custom"; ruleId: string; adjustments: ColorAdjustments }
  | { kind: "desktop"; profileId: string };

function normalizeSeparators(value: string): string {
  return value.replace(/\//g, "\\");
}

export function executableName(value: string): string {
  const normalized = normalizeSeparators(value);
  const parts = normalized.split("\\");
  return (parts[parts.length - 1] ?? normalized).trim().toLowerCase();
}

function looksLikePath(value: string): boolean {
  return value.includes("\\") || value.includes("/") || value.includes(":");
}

/**
 * Mirrors the Rust watcher: an enabled rule applies only for that executable.
 * Full paths beat bare names. Anything else restores the desktop profile.
 */
export function resolveForeground(
  exePathOrName: string,
  rules: AppRule[],
  defaultProfileId: string,
): ResolvedColor {
  const rule = findRule(exePathOrName, rules);
  if (!rule) return { kind: "desktop", profileId: defaultProfileId };
  if (rule.colorMode === "custom") {
    return { kind: "custom", ruleId: rule.id, adjustments: rule.adjustments };
  }
  return { kind: "profile", ruleId: rule.id, profileId: rule.profileId };
}

function findRule(exePathOrName: string, rules: AppRule[]): AppRule | undefined {
  if (exePathOrName.trim() === "") return undefined;
  const path = normalizeSeparators(exePathOrName).toLowerCase();
  const name = executableName(exePathOrName);
  const enabled = rules.filter((rule) => rule.enabled);
  return (
    enabled.find(
      (rule) =>
        looksLikePath(rule.executable) &&
        normalizeSeparators(rule.executable).toLowerCase() === path,
    ) ?? enabled.find((rule) => executableName(rule.executable) === name)
  );
}

import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { resolveForeground } from "./matching";
import { DEFAULT_ADJUSTMENTS, type AppRule } from "./types";

function profileRule(executable: string, profileId: string, enabled = true): AppRule {
  return {
    id: executable,
    executable,
    label: executable,
    enabled,
    colorMode: "profile",
    profileId,
    adjustments: { ...DEFAULT_ADJUSTMENTS },
  };
}

function customRule(executable: string, vibrance: number, enabled = true): AppRule {
  return {
    id: `custom-${executable}`,
    executable,
    label: executable,
    enabled,
    colorMode: "custom",
    profileId: "",
    adjustments: { ...DEFAULT_ADJUSTMENTS, vibrance },
  };
}

describe("resolveForeground", () => {
  it("matches a bare executable name without caring about case", () => {
    const rules = [profileRule("cs2.exe", "gaming")];
    assert.partialDeepStrictEqual(resolveForeground("C:\\Games\\cs2.exe", rules, "default"), {
      kind: "profile",
      profileId: "gaming",
    });
    assert.partialDeepStrictEqual(resolveForeground("CS2.EXE", rules, "default"), {
      kind: "profile",
      profileId: "gaming",
    });
  });

  it("restores the desktop profile when the app has no rule", () => {
    const rules = [profileRule("cs2.exe", "gaming")];
    assert.deepEqual(resolveForeground("Code.exe", rules, "default"), {
      kind: "desktop",
      profileId: "default",
    });
  });

  it("lets a full path beat a name rule", () => {
    const rules = [profileRule("Code.exe", "night"), profileRule("C:\\Tools\\Code.exe", "cinema")];
    assert.partialDeepStrictEqual(resolveForeground("C:\\Tools\\Code.exe", rules, "default"), {
      profileId: "cinema",
    });
    assert.partialDeepStrictEqual(resolveForeground("C:\\Other\\Code.exe", rules, "default"), {
      profileId: "night",
    });
  });

  it("applies custom colors only while that app is foreground", () => {
    const rules = [customRule("cs2.exe", 80)];
    const active = resolveForeground("C:\\Games\\cs2.exe", rules, "default");
    assert.equal(active.kind, "custom");
    if (active.kind === "custom") {
      assert.equal(active.ruleId, "custom-cs2.exe");
      assert.equal(active.adjustments.vibrance, 80);
    }
    assert.deepEqual(resolveForeground("notepad.exe", rules, "default"), {
      kind: "desktop",
      profileId: "default",
    });
  });

  it("ignores a disabled rule and uses another app's own rule", () => {
    const rules = [customRule("cs2.exe", 80, false), profileRule("Code.exe", "night")];
    assert.deepEqual(resolveForeground("cs2.exe", rules, "default"), {
      kind: "desktop",
      profileId: "default",
    });
    assert.partialDeepStrictEqual(resolveForeground("C:\\Apps\\Code.exe", rules, "default"), {
      kind: "profile",
      profileId: "night",
    });
  });
});

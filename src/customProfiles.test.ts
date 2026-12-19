import assert from "node:assert/strict";
import { describe, it } from "node:test";
import {
  createCustomProfile,
  deleteCustomProfile,
  duplicateProfile,
  isBuiltinProfile,
  renameProfile,
  updateProfile,
} from "./customProfiles.ts";
import { DEFAULT_ADJUSTMENTS, type ColorProfile } from "./types.ts";

const builtin: ColorProfile = {
  id: "default",
  name: "Default",
  builtin: true,
  accent: "#8e8e93",
  icon: "circle",
  ...DEFAULT_ADJUSTMENTS,
};

describe("custom profiles", () => {
  it("creates, renames, duplicates, updates, and deletes custom profiles", () => {
    const created = createCustomProfile("Studio", { ...DEFAULT_ADJUSTMENTS, gainR: 0.9 }, "#32d74b", "eye");
    assert.equal(created.builtin, false);
    assert.equal(created.gainR, 0.9);
    let profiles = [builtin, created];
    profiles = renameProfile(profiles, created.id, "Calibrated");
    assert.equal(profiles[1]?.name, "Calibrated");
    const copy = duplicateProfile(profiles[1]!, "Calibrated copy");
    profiles = [...profiles, copy];
    profiles = updateProfile(profiles, copy.id, { brightness: 0.9 });
    assert.equal(profiles.find((profile) => profile.id === copy.id)?.brightness, 0.9);
    profiles = deleteCustomProfile(profiles, created.id);
    assert.equal(profiles.some((profile) => profile.id === created.id), false);
  });

  it("protects built-in profiles from rename and delete", () => {
    assert.equal(isBuiltinProfile(builtin), true);
    const renamed = renameProfile([builtin], "default", "Nope");
    assert.equal(renamed[0]?.name, "Default");
    const deleted = deleteCustomProfile([builtin], "default");
    assert.equal(deleted.length, 1);
  });
});

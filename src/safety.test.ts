import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { isExtremeAdjustments } from "./safety.ts";
import { DEFAULT_ADJUSTMENTS } from "./types.ts";

describe("safety thresholds", () => {
  it("treats neutral settings as safe", () => {
    assert.equal(isExtremeAdjustments(DEFAULT_ADJUSTMENTS), false);
  });

  it("flags very low brightness and extreme contrast or gamma", () => {
    assert.equal(isExtremeAdjustments({ ...DEFAULT_ADJUSTMENTS, brightness: 0.45 }), true);
    assert.equal(isExtremeAdjustments({ ...DEFAULT_ADJUSTMENTS, contrast: 1.75 }), true);
    assert.equal(isExtremeAdjustments({ ...DEFAULT_ADJUSTMENTS, gamma: 0.45 }), true);
    assert.equal(isExtremeAdjustments({ ...DEFAULT_ADJUSTMENTS, brightness: 0.7, contrast: 1.12 }), false);
  });

  it("flags RGB gain cuts and boosts", () => {
    assert.equal(isExtremeAdjustments({ ...DEFAULT_ADJUSTMENTS, gainR: 0.5 }), true);
    assert.equal(isExtremeAdjustments({ ...DEFAULT_ADJUSTMENTS, gainB: 1.2 }), true);
    assert.equal(isExtremeAdjustments({ ...DEFAULT_ADJUSTMENTS, gainG: 0.92 }), false);
  });
});

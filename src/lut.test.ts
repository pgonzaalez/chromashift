import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { buildGammaRamp, curvePoints, identityRamp } from "./lut.ts";
import { DEFAULT_ADJUSTMENTS } from "./types.ts";

describe("gamma LUT", () => {
  it("keeps identity adjustments near a linear ramp", () => {
    const ramp = buildGammaRamp(DEFAULT_ADJUSTMENTS);
    const identity = identityRamp();
    for (let channel = 0; channel < 3; channel += 1) {
      for (let i = 0; i < 256; i += 1) {
        const delta = Math.abs(ramp[channel][i] - identity[channel][i]);
        assert.ok(delta <= 400, `channel ${channel} index ${i} delta ${delta}`);
      }
    }
  });

  it("scales RGB channels independently with gain", () => {
    const ramp = buildGammaRamp({
      ...DEFAULT_ADJUSTMENTS,
      gainR: 1.2,
      gainG: 1,
      gainB: 0.5,
    });
    assert.ok(ramp[0][200] > ramp[1][200]);
    assert.ok(ramp[1][200] > ramp[2][200]);
  });

  it("returns 256 preview points in 0..1", () => {
    const points = curvePoints({ ...DEFAULT_ADJUSTMENTS, temperature: 4200, gainB: 0.8 });
    assert.equal(points.length, 256);
    for (const point of points) {
      for (const channel of point) {
        assert.ok(channel >= 0 && channel <= 1);
      }
    }
    assert.ok(points[200][2] < points[200][0]);
  });
});

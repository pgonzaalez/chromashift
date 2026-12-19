import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { isNightWindow, nextSwitchHhmm, parseHhmm, periodAt } from "./schedule.ts";
import { DEFAULT_SCHEDULE } from "./types.ts";

describe("day/night schedule", () => {
  it("parses clock times", () => {
    assert.equal(parseHhmm("21:00"), 21 * 60);
    assert.equal(parseHhmm("07:00"), 7 * 60);
    assert.equal(parseHhmm("24:00"), null);
    assert.equal(parseHhmm("9:00"), null);
  });

  it("wraps an overnight window from 21:00 to 07:00", () => {
    assert.equal(isNightWindow(21 * 60, "21:00", "07:00"), true);
    assert.equal(isNightWindow(0, "21:00", "07:00"), true);
    assert.equal(isNightWindow(6 * 60 + 59, "21:00", "07:00"), true);
    assert.equal(isNightWindow(7 * 60, "21:00", "07:00"), false);
    assert.equal(isNightWindow(12 * 60, "21:00", "07:00"), false);
  });

  it("reports the active period and next switch", () => {
    const schedule = { ...DEFAULT_SCHEDULE, enabled: true };
    assert.equal(periodAt(schedule, 22 * 60), "night");
    assert.equal(nextSwitchHhmm(schedule, 22 * 60), "07:00");
    assert.equal(periodAt(schedule, 10 * 60), "day");
    assert.equal(nextSwitchHhmm(schedule, 10 * 60), "21:00");
    assert.equal(periodAt({ ...schedule, enabled: false }, 22 * 60), null);
  });
});

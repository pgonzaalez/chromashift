import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { eventToAccelerator } from "./accelerators.ts";

const base = { ctrlKey: false, altKey: false, shiftKey: false, metaKey: false };

describe("eventToAccelerator", () => {
  it("ignores modifier keys pressed alone", () => {
    assert.equal(eventToAccelerator({ ...base, key: "Control", ctrlKey: true }), null);
    assert.equal(eventToAccelerator({ ...base, key: "Alt", altKey: true }), null);
    assert.equal(eventToAccelerator({ ...base, key: "Shift", shiftKey: true }), null);
  });

  it("records ctrl alt and a digit without naming the modifier as the key", () => {
    assert.equal(
      eventToAccelerator({ ...base, key: "8", ctrlKey: true, altKey: true }),
      "Ctrl+Alt+8",
    );
    assert.equal(
      eventToAccelerator({ ...base, key: "p", ctrlKey: true, altKey: true }),
      "Ctrl+Alt+P",
    );
  });
});

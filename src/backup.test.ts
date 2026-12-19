import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { parseBackup, serializeBackup } from "./backup.ts";
import { DEFAULT_ADJUSTMENTS, DEFAULT_SCHEDULE, type AppConfig } from "./types.ts";

function sampleConfig(): AppConfig {
  return {
    profiles: [
      {
        id: "default",
        name: "Default",
        builtin: true,
        accent: "#8e8e93",
        icon: "circle",
        ...DEFAULT_ADJUSTMENTS,
      },
      {
        id: "studio",
        name: "Studio",
        builtin: false,
        accent: "#0a84ff",
        icon: "spark",
        ...DEFAULT_ADJUSTMENTS,
        gainR: 0.92,
        temperature: 5600,
      },
    ],
    appRules: [],
    hotkeys: [],
    settings: {
      autoSwitch: true,
      startWithWindows: false,
      restoreOnExit: true,
      minimizeToTray: true,
      defaultProfileId: "default",
      language: "es",
      theme: "dark",
      targetDisplayId: "",
      bypass: false,
    },
    monitorAssignments: [],
    schedule: { ...DEFAULT_SCHEDULE, enabled: true, nightStart: "22:30" },
  };
}

describe("JSON backup", () => {
  it("round-trips custom profiles and schedule", () => {
    const loaded = parseBackup(serializeBackup(sampleConfig()));
    assert.equal(loaded.profiles.some((profile) => profile.id === "studio"), true);
    assert.equal(loaded.schedule.enabled, true);
    assert.equal(loaded.schedule.nightStart, "22:30");
    const studio = loaded.profiles.find((profile) => profile.id === "studio");
    assert.equal(studio?.gainR, 0.92);
  });

  it("rejects invalid or foreign backups", () => {
    assert.throws(() => parseBackup("not-json"));
    assert.throws(() => parseBackup('{"schemaVersion":1,"app":"Other","config":{}}'));
    assert.throws(() =>
      parseBackup('{"schemaVersion":99,"app":"ChromaShift","exportedAt":"","config":{"profiles":[]}}'),
    );
  });
});

import { useEffect, useRef, useState } from "react";
import { eventToAccelerator } from "../accelerators";
import { useI18n } from "../i18n/context";
import { localizedProfileName } from "../profiles";
import type { HotkeyAction, HotkeyBinding, RuntimeState } from "../types";
import ShortcutsCard from "./ShortcutsCard";

type Props = {
  state: RuntimeState;
  onSave: (hotkeys: HotkeyBinding[]) => Promise<void>;
};

export default function KeybindingsView({ state, onSave }: Props) {
  const { t } = useI18n();
  const [recordingId, setRecordingId] = useState<string | null>(null);
  const stateRef = useRef(state);
  const onSaveRef = useRef(onSave);
  stateRef.current = state;
  onSaveRef.current = onSave;

  useEffect(() => {
    if (!recordingId) return;
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.preventDefault();
        setRecordingId(null);
        return;
      }
      const accelerator = eventToAccelerator(event);
      if (!accelerator) return;
      event.preventDefault();
      const hotkeys = stateRef.current.config.hotkeys.map((binding) =>
        binding.id === recordingId ? { ...binding, accelerator } : binding,
      );
      void onSaveRef.current(hotkeys);
      setRecordingId(null);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [recordingId]);

  const update = async (id: string, patch: Partial<HotkeyBinding>) => {
    await onSave(
      state.config.hotkeys.map((binding) => (binding.id === id ? { ...binding, ...patch } : binding)),
    );
  };

  const addBinding = async () => {
    const binding: HotkeyBinding = {
      id: `hk-${crypto.randomUUID()}`,
      accelerator: "",
      action: { type: "resetDefault" },
    };
    await onSave([...state.config.hotkeys, binding]);
    setRecordingId(binding.id);
  };

  return (
    <div className="space-y-4">
      <ShortcutsCard />
      <div className="flex justify-end">
        <button type="button" className="ios-pill" onClick={() => void addBinding()}>
          {t("hotkeys.add")}
        </button>
      </div>
      <div className="space-y-3">
        {state.config.hotkeys.map((binding) => (
          <div key={binding.id} className="ios-card grid grid-cols-[180px_minmax(0,1fr)_auto_auto] items-center gap-3 px-4 py-3">
            <button
              type="button"
              className={`rounded-xl border px-3 py-2 text-left font-mono text-[14px] ${
                recordingId === binding.id
                  ? "border-[var(--tint)] text-[var(--tint)]"
                  : "border-transparent bg-[var(--fill)]"
              }`}
              onClick={() => setRecordingId(binding.id)}
            >
              {recordingId === binding.id ? t("hotkeys.press") : binding.accelerator || t("hotkeys.unassigned")}
            </button>
            <select
              className="ios-field"
              value={actionValue(binding.action)}
              onChange={(event) => void update(binding.id, { action: parseAction(event.target.value) })}
            >
              <option value="resetDefault">{t("hotkeys.reset")}</option>
              <option value="toggleAutoSwitch">{t("hotkeys.toggle")}</option>
              {state.config.profiles.map((profile) => (
                <option key={profile.id} value={`profile:${profile.id}`}>
                  {t("hotkeys.activate", { name: localizedProfileName(profile, t) })}
                </option>
              ))}
            </select>
            <button type="button" className="ios-text-button" onClick={() => setRecordingId(binding.id)}>
              {t("hotkeys.record")}
            </button>
            <button
              type="button"
              className="ios-text-button danger"
              onClick={() => void onSave(state.config.hotkeys.filter((item) => item.id !== binding.id))}
            >
              {t("hotkeys.remove")}
            </button>
          </div>
        ))}
      </div>
    </div>
  );
}

function actionValue(action: HotkeyAction): string {
  if (action.type === "activateProfile") return `profile:${action.profileId}`;
  return action.type;
}

function parseAction(value: string): HotkeyAction {
  if (value.startsWith("profile:")) {
    return { type: "activateProfile", profileId: value.slice("profile:".length) };
  }
  if (value === "toggleAutoSwitch") return { type: "toggleAutoSwitch" };
  return { type: "resetDefault" };
}

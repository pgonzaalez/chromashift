import { useState } from "react";
import type { HotkeyAction, HotkeyBinding, RuntimeState } from "../types";

type Props = {
  state: RuntimeState;
  onSave: (hotkeys: HotkeyBinding[]) => Promise<void>;
};

export default function KeybindingsView({ state, onSave }: Props) {
  const [recordingId, setRecordingId] = useState<string | null>(null);

  const update = async (id: string, patch: Partial<HotkeyBinding>) => {
    await onSave(
      state.config.hotkeys.map((binding) =>
        binding.id === id ? { ...binding, ...patch } : binding,
      ),
    );
  };

  const addBinding = async () => {
    const binding: HotkeyBinding = {
      id: `hk-${Date.now()}`,
      accelerator: "",
      action: { type: "resetDefault" },
    };
    await onSave([...state.config.hotkeys, binding]);
    setRecordingId(binding.id);
  };

  return (
    <div className="space-y-4">
      <div className="flex items-center justify-between">
        <div>
          <h2 className="text-lg font-semibold">Global keybindings</h2>
          <p className="text-sm text-slate-400">
            Shortcuts work even when ChromaShift is in the tray. Click Record, then press the combo.
          </p>
        </div>
        <button
          className="rounded-xl bg-teal-400 px-3 py-2 text-sm font-medium text-slate-950"
          onClick={() => void addBinding()}
        >
          Add shortcut
        </button>
      </div>

      <div className="space-y-2">
        {state.config.hotkeys.map((binding) => (
          <div
            key={binding.id}
            className="grid grid-cols-[180px_1fr_auto_auto] items-center gap-3 rounded-2xl border border-[#232836] bg-[#10141c] px-4 py-3"
          >
            <button
              className={`rounded-xl border px-3 py-2 text-left font-mono text-sm ${
                recordingId === binding.id
                  ? "border-teal-400 text-teal-300"
                  : "border-[#232836] text-slate-200"
              }`}
              onClick={() => setRecordingId(binding.id)}
              onKeyDown={(event) => {
                if (recordingId !== binding.id) return;
                event.preventDefault();
                const accelerator = eventToAccelerator(event.nativeEvent);
                if (!accelerator) return;
                void update(binding.id, { accelerator });
                setRecordingId(null);
              }}
            >
              {recordingId === binding.id
                ? "Press keys…"
                : binding.accelerator || "Unassigned"}
            </button>
            <select
              className="rounded-xl border border-[#232836] bg-[#0b0d12] px-3 py-2 text-sm"
              value={actionValue(binding.action)}
              onChange={(event) =>
                void update(binding.id, { action: parseAction(event.target.value) })
              }
            >
              <option value="resetDefault">Reset to Default</option>
              <option value="toggleAutoSwitch">Pause / resume auto-switch</option>
              {state.config.profiles.map((profile) => (
                <option key={profile.id} value={`profile:${profile.id}`}>
                  Activate {profile.name}
                </option>
              ))}
            </select>
            <button
              className="text-xs text-teal-300"
              onClick={() => setRecordingId(binding.id)}
            >
              Record
            </button>
            <button
              className="text-xs text-rose-300"
              onClick={() =>
                void onSave(state.config.hotkeys.filter((item) => item.id !== binding.id))
              }
            >
              Remove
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

function eventToAccelerator(event: KeyboardEvent): string | null {
  const key = normalizeKey(event);
  if (!key) return null;
  const parts: string[] = [];
  if (event.ctrlKey) parts.push("Ctrl");
  if (event.altKey) parts.push("Alt");
  if (event.shiftKey) parts.push("Shift");
  if (event.metaKey) parts.push("Win");
  if (["Ctrl", "Alt", "Shift", "Win"].includes(key)) return null;
  parts.push(key);
  return parts.join("+");
}

function normalizeKey(event: KeyboardEvent): string | null {
  if (event.key === " ") return "Space";
  if (event.key.length === 1) return event.key.toUpperCase();
  if (/^F\d{1,2}$/.test(event.key)) return event.key;
  if (event.key.startsWith("Arrow")) return event.key.replace("Arrow", "");
  return event.key;
}

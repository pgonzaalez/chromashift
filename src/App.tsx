import { useEffect, useMemo, useState } from "react";
import {
  applyProfile,
  endPreview,
  getState,
  isTauri,
  onState,
  previewAdjustments,
  quitApp,
  resetDefault,
  saveConfig,
  setAutoSwitch,
} from "./api";
import AppRulesView from "./components/AppRulesView";
import KeybindingsView from "./components/KeybindingsView";
import ProfilesView from "./components/ProfilesView";
import SettingsView from "./components/SettingsView";
import type { AppConfig, ColorAdjustments, RuntimeState } from "./types";

type View = "profiles" | "rules" | "keys" | "settings";

export default function App() {
  const [view, setView] = useState<View>("profiles");
  const [state, setState] = useState<RuntimeState | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!isTauri()) {
      setError("ChromaShift is a desktop app. Launch it with npm run tauri dev.");
      return;
    }
    let unlisten: (() => void) | undefined;
    getState()
      .then(setState)
      .catch((err: unknown) => setError(String(err)));
    onState(setState).then((fn) => {
      unlisten = fn;
    });
    return () => {
      unlisten?.();
    };
  }, []);

  const activeProfile = useMemo(
    () => state?.config.profiles.find((profile) => profile.id === state.activeProfileId),
    [state],
  );

  const persist = async (config: AppConfig) => {
    setState(await saveConfig(config));
  };

  if (!state) {
    return (
      <div className="flex h-screen items-center justify-center bg-[#0b0d12] text-slate-300">
        {error ?? "Starting ChromaShift…"}
      </div>
    );
  }

  return (
    <div className="flex h-screen bg-[#0b0d12] text-slate-100">
      <aside className="flex w-56 flex-col border-r border-[#232836] bg-[#0e1118] p-4">
        <div className="mb-6">
          <div className="text-lg font-semibold tracking-tight">ChromaShift</div>
          <div className="text-xs text-slate-500">Desktop color profiles</div>
        </div>
        <nav className="space-y-1">
          {(
            [
              ["profiles", "Profiles"],
              ["rules", "App Rules"],
              ["keys", "Keybindings"],
              ["settings", "Settings"],
            ] as const
          ).map(([id, label]) => (
            <button
              key={id}
              className={`w-full rounded-xl px-3 py-2 text-left text-sm ${
                view === id ? "bg-[#1a2230] text-white" : "text-slate-400 hover:bg-[#161b26]"
              }`}
              onClick={() => setView(id)}
            >
              {label}
            </button>
          ))}
        </nav>
        <div className="mt-auto space-y-2 text-xs text-slate-500">
          <div>Active: {activeProfile?.name ?? "Default"}</div>
          <div>{state.autoSwitch ? "Auto-switch on" : "Auto-switch paused"}</div>
          <button
            className="w-full rounded-xl border border-[#232836] px-3 py-2 text-slate-300"
            onClick={() => void resetDefault().then(setState)}
          >
            Reset to Default
          </button>
          <button
            className="w-full rounded-xl border border-rose-500/20 px-3 py-2 text-rose-300"
            onClick={() => void quitApp()}
          >
            Quit
          </button>
        </div>
      </aside>

      <main className="flex min-w-0 flex-1 flex-col">
        <header className="flex items-center justify-between border-b border-[#232836] px-6 py-4">
          <div>
            <h1 className="text-base font-medium">
              {view === "profiles" && "Color profiles"}
              {view === "rules" && "Per-application rules"}
              {view === "keys" && "Global shortcuts"}
              {view === "settings" && "Application settings"}
            </h1>
            <p className="text-xs text-slate-500">
              {state.foreground
                ? `Foreground: ${state.foreground.name}`
                : "Waiting for a foreground window"}
            </p>
          </div>
          {state.lastError && (
            <div className="max-w-md truncate text-xs text-amber-300">{state.lastError}</div>
          )}
        </header>
        <div className="min-h-0 flex-1 overflow-auto p-6">
          {view === "profiles" && (
            <ProfilesView
              state={state}
              onSave={(profiles) => persist({ ...state.config, profiles })}
              onApply={async (profileId) => setState(await applyProfile(profileId))}
              onPreview={async (adjustments: ColorAdjustments) => {
                await previewAdjustments(adjustments);
              }}
              onEndPreview={async () => {
                setState(await endPreview());
              }}
            />
          )}
          {view === "rules" && (
            <AppRulesView
              state={state}
              onSaveRules={(appRules) => persist({ ...state.config, appRules })}
              onToggleAuto={async (enabled) => setState(await setAutoSwitch(enabled))}
            />
          )}
          {view === "keys" && (
            <KeybindingsView
              state={state}
              onSave={(hotkeys) => persist({ ...state.config, hotkeys })}
            />
          )}
          {view === "settings" && (
            <SettingsView
              state={state}
              onSaveSettings={(settings) => persist({ ...state.config, settings })}
            />
          )}
        </div>
      </main>
    </div>
  );
}

import { useEffect, useMemo, useState } from "react";
import {
  applyProfile,
  appVersion,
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
import UpdateBanner from "./components/UpdateBanner";
import type { AppConfig, ColorAdjustments, RuntimeState } from "./types";
import { checkForAppUpdate, installAppUpdate, type UpdateStatus } from "./updates";

type View = "profiles" | "rules" | "keys" | "settings";

export default function App() {
  const [view, setView] = useState<View>("profiles");
  const [state, setState] = useState<RuntimeState | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [version, setVersion] = useState("0.1.0");
  const [updateStatus, setUpdateStatus] = useState<UpdateStatus>({ kind: "idle" });

  useEffect(() => {
    if (!isTauri()) {
      setError("ChromaShift is a desktop app. Launch it with npm run tauri dev.");
      return;
    }
    let unlisten: (() => void) | undefined;
    getState()
      .then(setState)
      .catch((err: unknown) => setError(String(err)));
    appVersion()
      .then(setVersion)
      .catch(() => undefined);
    onState(setState).then((fn) => {
      unlisten = fn;
    });
    void checkForAppUpdate(true).then(setUpdateStatus);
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

  const runUpdateCheck = async (silent: boolean) => {
    setUpdateStatus({ kind: "checking" });
    setUpdateStatus(await checkForAppUpdate(silent));
  };

  const installUpdate = async () => {
    if (updateStatus.kind !== "available") return;
    const { update, version: nextVersion } = updateStatus;
    setUpdateStatus({ kind: "downloading", version: nextVersion, progress: 0 });
    try {
      await installAppUpdate(update, (progress) => {
        setUpdateStatus({ kind: "downloading", version: nextVersion, progress });
      });
      setUpdateStatus({ kind: "installing", version: nextVersion });
    } catch {
      setUpdateStatus({
        kind: "error",
        silent: false,
        message: "The update could not be installed. Try again from Settings.",
      });
    }
  };

  if (!state) {
    return (
      <div className="flex h-screen items-center justify-center bg-[#202020] text-slate-300">
        {error ?? "Starting ChromaShift…"}
      </div>
    );
  }

  return (
    <div className="flex h-screen bg-[#202020] text-slate-100">
      <aside className="flex w-56 flex-col border-r border-[#3a3a3a] bg-[#1b1b1b] p-4">
        <div className="mb-6">
          <div className="text-lg font-semibold tracking-tight">ChromaShift</div>
          <div className="text-xs text-slate-500">Version {version}</div>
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
              className={`w-full rounded-md px-3 py-2 text-left text-sm ${
                view === id ? "bg-[#323232] text-white" : "text-slate-400 hover:bg-[#2a2a2a]"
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
            className="w-full rounded-md border border-[#3a3a3a] px-3 py-2 text-slate-300"
            onClick={() => void resetDefault().then(setState)}
          >
            Reset to Default
          </button>
          <button
            className="w-full rounded-md border border-rose-500/20 px-3 py-2 text-rose-300"
            onClick={() => void quitApp()}
          >
            Quit
          </button>
        </div>
      </aside>

      <main className="flex min-w-0 flex-1 flex-col">
        <header className="flex items-center justify-between border-b border-[#3a3a3a] px-6 py-4">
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
        <UpdateBanner
          status={updateStatus}
          onInstall={() => void installUpdate()}
          onDismiss={() => setUpdateStatus({ kind: "idle" })}
        />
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
              version={version}
              updateStatus={updateStatus}
              onSaveSettings={(settings) => persist({ ...state.config, settings })}
              onCheckUpdates={() => runUpdateCheck(false)}
            />
          )}
        </div>
      </main>
    </div>
  );
}

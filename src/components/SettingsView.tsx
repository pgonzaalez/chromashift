import { useState } from "react";
import type { RuntimeState } from "../types";
import type { UpdateStatus } from "../updates";

type Props = {
  state: RuntimeState;
  version: string;
  updateStatus: UpdateStatus;
  onSaveSettings: (settings: RuntimeState["config"]["settings"]) => Promise<void>;
  onCheckUpdates: () => Promise<void>;
};

export default function SettingsView({
  state,
  version,
  updateStatus,
  onSaveSettings,
  onCheckUpdates,
}: Props) {
  const settings = state.config.settings;
  const [checking, setChecking] = useState(false);

  return (
    <div className="space-y-4">
      <div className="flex items-end justify-between">
        <h2 className="text-lg font-semibold">Settings</h2>
        <div className="text-xs text-slate-500">ChromaShift {version}</div>
      </div>
      <div className="space-y-3 rounded-lg border border-[#3a3a3a] bg-[#2b2b2b] p-4">
        <Toggle
          label="Start with Windows"
          description="Launch ChromaShift automatically after sign-in."
          checked={settings.startWithWindows}
          onChange={(startWithWindows) => void onSaveSettings({ ...settings, startWithWindows })}
        />
        <Toggle
          label="Minimize to tray when closing"
          description="Keep ChromaShift running in the notification area instead of quitting."
          checked={settings.minimizeToTray}
          onChange={(minimizeToTray) => void onSaveSettings({ ...settings, minimizeToTray })}
        />
        <Toggle
          label="Restore defaults on exit"
          description="Put gamma ramps and GPU vibrance back when the app quits."
          checked={settings.restoreOnExit}
          onChange={(restoreOnExit) => void onSaveSettings({ ...settings, restoreOnExit })}
        />
        <Toggle
          label="Automatic per-app switching"
          description="Watch the foreground window and apply matching profiles."
          checked={settings.autoSwitch}
          onChange={(autoSwitch) => void onSaveSettings({ ...settings, autoSwitch })}
        />
        <label className="block space-y-1 text-sm">
          <span className="text-slate-300">Default profile</span>
          <select
            className="w-full rounded-md border border-[#3a3a3a] bg-[#202020] px-3 py-2"
            value={settings.defaultProfileId}
            onChange={(event) =>
              void onSaveSettings({ ...settings, defaultProfileId: event.target.value })
            }
          >
            {state.config.profiles.map((profile) => (
              <option key={profile.id} value={profile.id}>
                {profile.name}
              </option>
            ))}
          </select>
        </label>
      </div>

      <div className="rounded-lg border border-[#3a3a3a] bg-[#2b2b2b] p-4">
        <div className="flex items-center justify-between gap-3">
          <div>
            <h3 className="text-sm font-medium">Updates</h3>
            <p className="text-xs text-slate-500">
              Installed version {version}. Checks GitHub Releases for a signed update.
            </p>
          </div>
          <button
            className="rounded-md bg-[#60cdff] px-3 py-1.5 text-sm font-medium text-[#003544] disabled:opacity-50"
            disabled={checking || updateStatus.kind === "downloading"}
            onClick={() => {
              setChecking(true);
              void onCheckUpdates().finally(() => setChecking(false));
            }}
          >
            {checking || updateStatus.kind === "checking" ? "Checking…" : "Check for updates"}
          </button>
        </div>
        {updateStatus.kind === "none" && (
          <p className="mt-3 text-sm text-slate-300">You are on the latest version.</p>
        )}
        {updateStatus.kind === "error" && !updateStatus.silent && (
          <p className="mt-3 text-sm text-amber-200">{updateStatus.message}</p>
        )}
      </div>

      <div className="rounded-lg border border-[#3a3a3a] bg-[#2b2b2b] p-4">
        <h3 className="mb-3 text-sm font-medium">Backend status</h3>
        <div className="space-y-2 text-sm">
          <StatusRow
            label="Platform"
            ok={state.backend.platform === "windows"}
            detail={state.backend.platform}
          />
          <StatusRow
            label="Win32 gamma ramp"
            ok={state.backend.gammaAvailable}
            detail={state.backend.gammaDetail}
          />
          {state.backend.gpuBackends.map((backend) => (
            <StatusRow
              key={backend.vendor}
              label={`${backend.vendor} (${backend.library})`}
              ok={backend.available}
              detail={backend.detail}
            />
          ))}
        </div>
        <div className="mt-4">
          <h4 className="mb-2 text-xs uppercase tracking-wide text-slate-500">Displays</h4>
          <ul className="space-y-1 text-sm text-slate-300">
            {state.backend.displays.map((display) => (
              <li key={display.id}>
                {display.name}
                {display.primary ? " · primary" : ""}
              </li>
            ))}
          </ul>
        </div>
      </div>
    </div>
  );
}

function Toggle({
  label,
  description,
  checked,
  onChange,
}: {
  label: string;
  description: string;
  checked: boolean;
  onChange: (value: boolean) => void;
}) {
  return (
    <label className="flex items-start justify-between gap-4 rounded-md bg-[#202020] px-3 py-3">
      <span>
        <span className="block text-sm text-slate-100">{label}</span>
        <span className="block text-xs text-slate-500">{description}</span>
      </span>
      <input
        type="checkbox"
        className="mt-1"
        checked={checked}
        onChange={(event) => onChange(event.target.checked)}
      />
    </label>
  );
}

function StatusRow({ label, ok, detail }: { label: string; ok: boolean; detail: string }) {
  return (
    <div className="rounded-md bg-[#202020] px-3 py-2">
      <div className="flex items-center justify-between">
        <span>{label}</span>
        <span className={ok ? "text-teal-300" : "text-amber-300"}>{ok ? "Ready" : "Unavailable"}</span>
      </div>
      <p className="mt-1 text-xs text-slate-500">{detail}</p>
    </div>
  );
}

import type { RuntimeState } from "../types";

type Props = {
  state: RuntimeState;
  onSaveSettings: (settings: RuntimeState["config"]["settings"]) => Promise<void>;
};

export default function SettingsView({ state, onSaveSettings }: Props) {
  const settings = state.config.settings;

  return (
    <div className="space-y-4">
      <h2 className="text-lg font-semibold">Settings</h2>
      <div className="space-y-3 rounded-2xl border border-[#232836] bg-[#10141c] p-4">
        <Toggle
          label="Start with Windows"
          description="Launch ChromaShift automatically after sign-in."
          checked={settings.startWithWindows}
          onChange={(startWithWindows) => void onSaveSettings({ ...settings, startWithWindows })}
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
            className="w-full rounded-xl border border-[#232836] bg-[#0b0d12] px-3 py-2"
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

      <div className="rounded-2xl border border-[#232836] bg-[#10141c] p-4">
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
    <label className="flex items-start justify-between gap-4 rounded-xl bg-[#0b0d12] px-3 py-3">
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
    <div className="rounded-xl bg-[#0b0d12] px-3 py-2">
      <div className="flex items-center justify-between">
        <span>{label}</span>
        <span className={ok ? "text-teal-300" : "text-amber-300"}>{ok ? "Ready" : "Unavailable"}</span>
      </div>
      <p className="mt-1 text-xs text-slate-500">{detail}</p>
    </div>
  );
}

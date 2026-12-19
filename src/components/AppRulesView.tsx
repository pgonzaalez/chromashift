import { useEffect, useState } from "react";
import { listProcesses } from "../api";
import type { AppRule, ProcessInfo, RuntimeState } from "../types";

type Props = {
  state: RuntimeState;
  onSaveRules: (rules: AppRule[]) => Promise<void>;
  onToggleAuto: (enabled: boolean) => Promise<void>;
};

export default function AppRulesView({ state, onSaveRules, onToggleAuto }: Props) {
  const [processes, setProcesses] = useState<ProcessInfo[]>([]);
  const [executable, setExecutable] = useState("");
  const [profileId, setProfileId] = useState(state.config.profiles[0]?.id ?? "default");
  const [filter, setFilter] = useState("");

  const refresh = async () => {
    setProcesses(await listProcesses());
  };

  useEffect(() => {
    void refresh();
  }, []);

  const addRule = async (exe = executable) => {
    const value = exe.trim();
    if (!value) return;
    const rule: AppRule = {
      id: `rule-${Date.now()}`,
      executable: value,
      profileId,
    };
    await onSaveRules([...state.config.appRules, rule]);
    setExecutable("");
  };

  const visible = processes.filter((process) => {
    const haystack = `${process.name} ${process.title} ${process.path}`.toLowerCase();
    return haystack.includes(filter.toLowerCase());
  });

  return (
    <div className="grid h-full grid-cols-[1.1fr_0.9fr] gap-5">
      <section className="space-y-4 overflow-auto">
        <div className="flex items-center justify-between rounded-2xl border border-[#232836] bg-[#10141c] px-4 py-3">
          <div>
            <h2 className="text-sm font-semibold">Automatic switching</h2>
            <p className="text-xs text-slate-400">
              Apply a bound profile when a matching executable is in the foreground.
            </p>
          </div>
          <button
            className={`rounded-full px-3 py-1 text-xs font-medium ${
              state.autoSwitch ? "bg-teal-400 text-slate-950" : "bg-[#232836] text-slate-300"
            }`}
            onClick={() => void onToggleAuto(!state.autoSwitch)}
          >
            {state.autoSwitch ? "Enabled" : "Paused"}
          </button>
        </div>

        <div className="rounded-2xl border border-[#232836] bg-[#10141c] p-4">
          <h3 className="mb-3 text-sm font-medium">App rules</h3>
          <div className="mb-3 grid grid-cols-[1fr_160px_auto] gap-2">
            <input
              className="rounded-xl border border-[#232836] bg-[#0b0d12] px-3 py-2 text-sm outline-none"
              placeholder="cs2.exe or full path"
              value={executable}
              onChange={(event) => setExecutable(event.target.value)}
            />
            <select
              className="rounded-xl border border-[#232836] bg-[#0b0d12] px-3 py-2 text-sm"
              value={profileId}
              onChange={(event) => setProfileId(event.target.value)}
            >
              {state.config.profiles.map((profile) => (
                <option key={profile.id} value={profile.id}>
                  {profile.name}
                </option>
              ))}
            </select>
            <button
              className="rounded-xl bg-teal-400 px-3 py-2 text-sm font-medium text-slate-950"
              onClick={() => void addRule()}
            >
              Bind
            </button>
          </div>
          <div className="space-y-2">
            {state.config.appRules.length === 0 && (
              <p className="text-sm text-slate-500">No executable bindings yet.</p>
            )}
            {state.config.appRules.map((rule) => (
              <div
                key={rule.id}
                className="flex items-center justify-between rounded-xl bg-[#0b0d12] px-3 py-2 text-sm"
              >
                <div>
                  <div className="font-mono text-teal-200">{rule.executable}</div>
                  <div className="text-xs text-slate-500">
                    {state.config.profiles.find((profile) => profile.id === rule.profileId)?.name}
                  </div>
                </div>
                <button
                  className="text-xs text-rose-300"
                  onClick={() =>
                    void onSaveRules(state.config.appRules.filter((item) => item.id !== rule.id))
                  }
                >
                  Remove
                </button>
              </div>
            ))}
          </div>
        </div>
      </section>

      <section className="flex min-h-0 flex-col rounded-2xl border border-[#232836] bg-[#10141c] p-4">
        <div className="mb-3 flex items-center justify-between">
          <h3 className="text-sm font-medium">Running apps</h3>
          <button className="text-xs text-teal-300" onClick={() => void refresh()}>
            Refresh
          </button>
        </div>
        <input
          className="mb-3 rounded-xl border border-[#232836] bg-[#0b0d12] px-3 py-2 text-sm outline-none"
          placeholder="Filter processes"
          value={filter}
          onChange={(event) => setFilter(event.target.value)}
        />
        <div className="space-y-2 overflow-auto">
          {visible.map((process) => (
            <button
              key={`${process.pid}-${process.path}`}
              className="w-full rounded-xl bg-[#0b0d12] px-3 py-2 text-left hover:bg-[#161b26]"
              onClick={() => {
                setExecutable(process.name);
                void addRule(process.name);
              }}
            >
              <div className="text-sm text-slate-100">{process.title || process.name}</div>
              <div className="font-mono text-[11px] text-slate-500">{process.path}</div>
            </button>
          ))}
        </div>
      </section>
    </div>
  );
}

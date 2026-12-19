import { useMemo, useState } from "react";
import type { ColorAdjustments, ColorProfile, RuntimeState } from "../types";
import { DEFAULT_ADJUSTMENTS } from "../types";
import CurvePreview from "./CurvePreview";
import SliderField from "./SliderField";

type Props = {
  state: RuntimeState;
  onSave: (profiles: ColorProfile[]) => Promise<void>;
  onApply: (profileId: string) => Promise<void>;
  onPreview: (adjustments: ColorAdjustments) => Promise<void>;
  onEndPreview: () => Promise<void>;
};

export default function ProfilesView({
  state,
  onSave,
  onApply,
  onPreview,
  onEndPreview,
}: Props) {
  const [selectedId, setSelectedId] = useState(state.activeProfileId);
  const selected = useMemo(
    () =>
      state.config.profiles.find((profile) => profile.id === selectedId) ??
      state.config.profiles[0],
    [selectedId, state.config.profiles],
  );
  const [draft, setDraft] = useState<ColorProfile | null>(null);
  const editing = draft && draft.id === selected?.id ? draft : selected;

  const selectProfile = (profile: ColorProfile) => {
    setSelectedId(profile.id);
    setDraft(profile);
  };

  const update = (patch: Partial<ColorProfile>) => {
    if (!editing) return;
    const next = { ...editing, ...patch };
    setDraft(next);
    void onPreview(next);
  };

  const resetDraft = () => {
    if (!editing) return;
    const next = { ...editing, ...DEFAULT_ADJUSTMENTS };
    setDraft(next);
    void onPreview(next);
  };

  const saveDraft = async () => {
    if (!editing) return;
    const profiles = state.config.profiles.map((profile) =>
      profile.id === editing.id ? editing : profile,
    );
    await onSave(profiles);
    await onEndPreview();
  };

  const addProfile = async () => {
    const id = `profile-${Date.now()}`;
    const profile: ColorProfile = {
      id,
      name: "New profile",
      ...DEFAULT_ADJUSTMENTS,
    };
    await onSave([...state.config.profiles, profile]);
    setSelectedId(id);
    setDraft(profile);
  };

  const deleteProfile = async () => {
    if (!editing || editing.id === state.config.settings.defaultProfileId) return;
    const profiles = state.config.profiles.filter((profile) => profile.id !== editing.id);
    await onSave(profiles);
    setSelectedId(profiles[0]?.id ?? "default");
    setDraft(null);
  };

  if (!editing) {
    return <div className="text-slate-400">No profiles available.</div>;
  }

  return (
    <div className="grid h-full grid-cols-[240px_1fr] gap-5">
      <aside className="flex flex-col rounded-2xl border border-[#232836] bg-[#10141c] p-3">
        <div className="mb-3 flex items-center justify-between px-1">
          <h2 className="text-sm font-semibold text-slate-200">Profiles</h2>
          <button
            className="rounded-lg bg-teal-400/15 px-2 py-1 text-xs text-teal-300 hover:bg-teal-400/25"
            onClick={() => void addProfile()}
          >
            Add
          </button>
        </div>
        <div className="space-y-1 overflow-auto">
          {state.config.profiles.map((profile) => {
            const active = profile.id === state.activeProfileId;
            const selectedRow = profile.id === editing.id;
            return (
              <button
                key={profile.id}
                onClick={() => selectProfile(profile)}
                className={`flex w-full items-center justify-between rounded-xl px-3 py-2 text-left text-sm ${
                  selectedRow ? "bg-[#1a2230] text-white" : "text-slate-300 hover:bg-[#161b26]"
                }`}
              >
                <span>{profile.name}</span>
                {active && <span className="text-[10px] uppercase tracking-wide text-teal-300">Live</span>}
              </button>
            );
          })}
        </div>
      </aside>

      <section className="space-y-4 overflow-auto pr-1">
        <div className="flex items-center gap-3">
          <input
            className="flex-1 rounded-xl border border-[#232836] bg-[#10141c] px-3 py-2 text-sm outline-none focus:border-teal-400/60"
            value={editing.name}
            onChange={(event) => update({ name: event.target.value })}
          />
          <button
            className="rounded-xl bg-teal-400 px-3 py-2 text-sm font-medium text-slate-950"
            onClick={() => void onApply(editing.id)}
          >
            Activate
          </button>
          <button
            className="rounded-xl border border-[#232836] px-3 py-2 text-sm text-slate-200"
            onClick={() => void saveDraft()}
          >
            Save
          </button>
        </div>

        <div className="grid grid-cols-2 gap-4">
          <div className="space-y-4 rounded-2xl border border-[#232836] bg-[#10141c] p-4">
            <SliderField
              label="Brightness"
              min={0.4}
              max={1.6}
              step={0.01}
              value={editing.brightness}
              onChange={(brightness) => update({ brightness })}
            />
            <SliderField
              label="Contrast"
              min={0.4}
              max={1.8}
              step={0.01}
              value={editing.contrast}
              onChange={(contrast) => update({ contrast })}
            />
            <SliderField
              label="Gamma"
              min={0.4}
              max={2.8}
              step={0.01}
              value={editing.gamma}
              onChange={(gamma) => update({ gamma })}
            />
            <SliderField
              label="Color temperature"
              min={1000}
              max={10000}
              step={50}
              value={editing.temperature}
              display={`${editing.temperature} K`}
              onChange={(temperature) => update({ temperature })}
            />
            <SliderField
              label="GPU vibrance"
              min={0}
              max={100}
              step={1}
              value={editing.vibrance}
              display={`${Math.round(editing.vibrance)}%`}
              onChange={(vibrance) => update({ vibrance })}
            />
            <label className="flex items-center gap-2 text-sm text-slate-300">
              <input
                type="checkbox"
                checked={editing.perChannelGamma}
                onChange={(event) => update({ perChannelGamma: event.target.checked })}
              />
              Per-channel gamma
            </label>
            {editing.perChannelGamma && (
              <div className="space-y-3">
                <SliderField
                  label="Red gamma"
                  min={0.4}
                  max={2.8}
                  step={0.01}
                  value={editing.gammaR}
                  onChange={(gammaR) => update({ gammaR })}
                />
                <SliderField
                  label="Green gamma"
                  min={0.4}
                  max={2.8}
                  step={0.01}
                  value={editing.gammaG}
                  onChange={(gammaG) => update({ gammaG })}
                />
                <SliderField
                  label="Blue gamma"
                  min={0.4}
                  max={2.8}
                  step={0.01}
                  value={editing.gammaB}
                  onChange={(gammaB) => update({ gammaB })}
                />
              </div>
            )}
            <div className="flex gap-2 pt-1">
              <button
                className="rounded-xl border border-[#232836] px-3 py-2 text-sm text-slate-200"
                onClick={resetDraft}
              >
                Reset to default
              </button>
              <button
                className="rounded-xl border border-rose-500/30 px-3 py-2 text-sm text-rose-300 disabled:opacity-40"
                disabled={editing.id === state.config.settings.defaultProfileId}
                onClick={() => void deleteProfile()}
              >
                Delete profile
              </button>
            </div>
          </div>
          <CurvePreview adjustments={editing} />
        </div>
      </section>
    </div>
  );
}

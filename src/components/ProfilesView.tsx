import { useMemo, useState } from "react";
import { useI18n } from "../i18n/context";
import { localizedProfileName, profileNameFromEditor } from "../profiles";
import { DEFAULT_ADJUSTMENTS, type ColorAdjustments, type ColorProfile, type RuntimeState } from "../types";
import ColorControls from "./ColorControls";
import CurvePreview from "./CurvePreview";
import LivePreview from "./LivePreview";
import PresetCards from "./PresetCards";

type Props = {
  state: RuntimeState;
  onSave: (profiles: ColorProfile[]) => Promise<void>;
  onApply: (profileId: string) => Promise<void>;
};

export default function ProfilesView({ state, onSave, onApply }: Props) {
  const { t } = useI18n();
  const [selectedId, setSelectedId] = useState(
    state.activeProfileId || state.config.profiles[0]?.id || "default",
  );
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
    setDraft({ ...editing, ...patch });
  };

  const saveDraft = async () => {
    if (!editing) return;
    const profiles = state.config.profiles.map((profile) =>
      profile.id === editing.id ? editing : profile,
    );
    await onSave(profiles);
    setDraft(null);
  };

  const addProfile = async () => {
    const profile: ColorProfile = {
      id: `profile-${crypto.randomUUID()}`,
      name: t("profiles.newName"),
      ...DEFAULT_ADJUSTMENTS,
    };
    await onSave([...state.config.profiles, profile]);
    setSelectedId(profile.id);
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
    return <div className="text-[var(--secondary)]">{t("profiles.empty")}</div>;
  }

  const adjustments: ColorAdjustments = editing;

  return (
    <div className="grid h-full grid-cols-[200px_minmax(0,1fr)] gap-4">
      <aside className="glass-card flex min-h-0 flex-col p-3">
        <div className="mb-2 flex items-center justify-between px-2 py-1">
          <h2 className="text-[13px] font-semibold uppercase tracking-[0.04em] text-[var(--secondary)]">
            {t("profiles.title")}
          </h2>
          <button type="button" className="ios-text-button" onClick={() => void addProfile()}>
            {t("profiles.add")}
          </button>
        </div>
        <div className="ios-scroll space-y-1">
          {state.config.profiles.map((profile) => {
            const active = profile.id === state.activeProfileId && state.activeSource !== "custom";
            const selectedRow = profile.id === editing.id;
            return (
              <button
                key={profile.id}
                type="button"
                onClick={() => selectProfile(profile)}
                className={`flex w-full items-center justify-between rounded-2xl px-3 py-2.5 text-left text-[15px] ${
                  selectedRow ? "bg-[var(--fill)]" : "hover:bg-[var(--hover)]"
                }`}
              >
                <span className="truncate">{localizedProfileName(profile, t)}</span>
                {active && (
                  <span className="text-[11px] font-semibold uppercase tracking-wide text-[#34C759]">
                    {t("profiles.live")}
                  </span>
                )}
              </button>
            );
          })}
        </div>
      </aside>

      <section className="ios-scroll space-y-4 pr-1">
        <div className="flex items-center gap-2">
          <input
            className="ios-field text-[17px] font-semibold"
            value={localizedProfileName(editing, t)}
            onChange={(event) =>
              update({ name: profileNameFromEditor(editing.id, event.target.value, t) })
            }
          />
          <button type="button" className="ios-pill" onClick={() => void onApply(editing.id)}>
            {t("profiles.activate")}
          </button>
          <button type="button" className="ios-pill secondary" onClick={() => void saveDraft()}>
            {t("profiles.save")}
          </button>
        </div>
        <PresetCards
          value={adjustments}
          onSelect={(next) => update(next)}
        />
        <div className="glass-card space-y-4 p-4">
          <ColorControls value={adjustments} onChange={(patch) => update(patch)} />
          <div className="flex flex-wrap gap-2">
            <button
              type="button"
              className="ios-pill secondary whitespace-nowrap"
              onClick={() => update(DEFAULT_ADJUSTMENTS)}
            >
              {t("color.resetNeutral")}
            </button>
            <button
              type="button"
              className="ios-pill danger whitespace-nowrap"
              disabled={editing.id === state.config.settings.defaultProfileId}
              onClick={() => void deleteProfile()}
            >
              {t("profiles.delete")}
            </button>
          </div>
        </div>
        <LivePreview adjustments={adjustments} />
        <CurvePreview adjustments={adjustments} theme={state.config.settings.theme} />
      </section>
    </div>
  );
}

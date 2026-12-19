import { useMemo, useState } from "react";
import {
  adjustmentsFromProfile,
  createCustomProfile,
  deleteCustomProfile,
  duplicateProfile,
  isBuiltinProfile,
} from "../customProfiles";
import { useI18n } from "../i18n/context";
import { localizedProfileName, profileNameFromEditor } from "../profiles";
import {
  DEFAULT_ADJUSTMENTS,
  PROFILE_ACCENTS,
  PROFILE_ICONS,
  type ColorAdjustments,
  type ColorProfile,
  type RuntimeState,
} from "../types";
import ColorControls from "./ColorControls";
import CurvePreview from "./CurvePreview";
import LivePreview from "./LivePreview";
import PresetCards from "./PresetCards";

type Props = {
  state: RuntimeState;
  draftAdjustments: ColorAdjustments;
  onSave: (profiles: ColorProfile[]) => Promise<void>;
  onApply: (profileId: string) => Promise<void>;
  onToast: (message: string, tone?: "ok" | "error") => void;
};

export default function ProfilesView({
  state,
  draftAdjustments,
  onSave,
  onApply,
  onToast,
}: Props) {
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
    setDraft({ ...profile, ...adjustmentsFromProfile(profile) });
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
    onToast(t("toast.profileSaved"));
  };

  const addProfile = async () => {
    const profile = createCustomProfile(t("profiles.newName"), { ...DEFAULT_ADJUSTMENTS });
    await onSave([...state.config.profiles, profile]);
    setSelectedId(profile.id);
    setDraft(profile);
    onToast(t("toast.profileSaved"));
  };

  const saveCurrent = async () => {
    const profile = createCustomProfile(t("profiles.newName"), draftAdjustments);
    await onSave([...state.config.profiles, profile]);
    setSelectedId(profile.id);
    setDraft(profile);
    onToast(t("toast.profileSaved"));
  };

  const duplicate = async () => {
    if (!editing) return;
    const copy = duplicateProfile(editing, t("profiles.copyName", { name: localizedProfileName(editing, t) }));
    await onSave([...state.config.profiles, copy]);
    setSelectedId(copy.id);
    setDraft(copy);
    onToast(t("toast.profileSaved"));
  };

  const updateFromDraft = async () => {
    if (!editing || isBuiltinProfile(editing)) return;
    const next = { ...editing, ...draftAdjustments };
    const profiles = state.config.profiles.map((profile) => (profile.id === next.id ? next : profile));
    await onSave(profiles);
    setDraft(next);
    onToast(t("toast.profileSaved"));
  };

  const deleteProfile = async () => {
    if (!editing || isBuiltinProfile(editing) || editing.id === state.config.settings.defaultProfileId) {
      onToast(t("profiles.protected"), "error");
      return;
    }
    const profiles = deleteCustomProfile(state.config.profiles, editing.id);
    await onSave(profiles);
    setSelectedId(profiles[0]?.id ?? "default");
    setDraft(null);
    onToast(t("toast.profileDeleted"));
  };

  if (!editing) {
    return <div className="text-[var(--secondary)]">{t("profiles.empty")}</div>;
  }

  const builtin = isBuiltinProfile(editing);
  const adjustments: ColorAdjustments = editing;

  return (
    <div className="grid h-full grid-cols-[260px_minmax(0,1fr)] gap-4">
      <aside className="glass-card flex min-h-0 flex-col p-3">
        <div className="mb-2 flex items-center justify-between px-2 py-1">
          <h2 className="text-[13px] font-semibold uppercase tracking-[0.04em] text-[var(--secondary)]">
            {t("profiles.title")}
          </h2>
          <button type="button" className="ios-text-button" onClick={() => void addProfile()}>
            {t("profiles.add")}
          </button>
        </div>
        <button type="button" className="ios-pill secondary mb-2 w-full" onClick={() => void saveCurrent()}>
          {t("profiles.saveCurrent")}
        </button>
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
                <span className="flex min-w-0 items-center gap-2">
                  <span className="profile-dot" style={{ background: profile.accent }} />
                  <span className="truncate">{localizedProfileName(profile, t)}</span>
                </span>
                <span className="flex shrink-0 flex-col items-end">
                  <span className="text-[10px] font-semibold uppercase tracking-wide text-[var(--secondary)]">
                    {isBuiltinProfile(profile) ? t("profiles.builtin") : t("profiles.custom")}
                  </span>
                  {active && (
                    <span className="text-[11px] font-semibold uppercase tracking-wide text-[#34C759]">
                      {t("profiles.live")}
                    </span>
                  )}
                </span>
              </button>
            );
          })}
        </div>
      </aside>

      <section className="ios-scroll space-y-4 pr-1">
        <div className="flex flex-wrap items-center gap-2">
          <input
            className="ios-field text-[17px] font-semibold"
            value={localizedProfileName(editing, t)}
            disabled={builtin}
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
        {!builtin && (
          <div className="glass-card space-y-3 p-4">
            <div>
              <div className="mb-2 text-[13px] font-semibold">{t("profiles.accent")}</div>
              <div className="flex flex-wrap gap-2">
                {PROFILE_ACCENTS.map((accent) => (
                  <button
                    key={accent}
                    type="button"
                    className={`accent-swatch ${editing.accent === accent ? "is-active" : ""}`}
                    style={{ background: accent }}
                    aria-label={accent}
                    onClick={() => update({ accent })}
                  />
                ))}
              </div>
            </div>
            <div>
              <div className="mb-2 text-[13px] font-semibold">{t("profiles.icon")}</div>
              <div className="flex flex-wrap gap-2">
                {PROFILE_ICONS.map((icon) => (
                  <button
                    key={icon}
                    type="button"
                    className={`ios-pill secondary ${editing.icon === icon ? "is-active-icon" : ""}`}
                    onClick={() => update({ icon })}
                  >
                    {icon}
                  </button>
                ))}
              </div>
            </div>
          </div>
        )}
        <PresetCards value={adjustments} onSelect={(next) => update(next)} />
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
            <button type="button" className="ios-pill secondary whitespace-nowrap" onClick={() => void duplicate()}>
              {t("profiles.duplicate")}
            </button>
            {!builtin && (
              <button
                type="button"
                className="ios-pill secondary whitespace-nowrap"
                onClick={() => void updateFromDraft()}
              >
                {t("profiles.update")}
              </button>
            )}
            <button
              type="button"
              className="ios-pill danger whitespace-nowrap"
              disabled={builtin || editing.id === state.config.settings.defaultProfileId}
              onClick={() => void deleteProfile()}
            >
              {t("profiles.delete")}
            </button>
          </div>
          {builtin && <p className="text-[12px] text-[var(--secondary)]">{t("profiles.protected")}</p>}
        </div>
        <LivePreview adjustments={adjustments} />
        <CurvePreview adjustments={adjustments} theme={state.config.settings.theme} />
      </section>
    </div>
  );
}

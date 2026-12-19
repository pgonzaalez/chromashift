import ColorControls from "./ColorControls";
import CurvePreview from "./CurvePreview";
import LivePreview from "./LivePreview";
import MonitorPicker from "./MonitorPicker";
import PresetCards from "./PresetCards";
import { useI18n } from "../i18n/context";
import type { ColorAdjustments, RuntimeState } from "../types";
import { NEUTRAL_ADJUSTMENTS } from "../draft";

type Props = {
  state: RuntimeState;
  draftAdjustments: ColorAdjustments;
  draftDisplayId: string;
  pending: boolean;
  canUndo: boolean;
  canRedo: boolean;
  onDraftAdjustments: (next: ColorAdjustments) => void;
  onDraftDisplay: (id: string) => void;
  onUndo: () => void;
  onRedo: () => void;
  onResetAll: () => void;
};

export default function ColorStudio({
  state,
  draftAdjustments,
  draftDisplayId,
  pending,
  canUndo,
  canRedo,
  onDraftAdjustments,
  onDraftDisplay,
  onUndo,
  onRedo,
  onResetAll,
}: Props) {
  const { t } = useI18n();
  return (
    <div className="studio-grid">
      <div className="space-y-4">
        <section className="glass-card p-4">
          <div className="mb-3 flex items-start justify-between gap-3">
            <div>
              <h2 className="text-[15px] font-semibold">{t("display.picker")}</h2>
              <p className="text-[12px] text-[var(--secondary)]">{t("display.pickerHint")}</p>
            </div>
            <button type="button" className="ios-text-button" onClick={onResetAll}>
              {t("display.resetAll")}
            </button>
          </div>
          <MonitorPicker
            displays={state.backend.displays}
            selectedId={draftDisplayId}
            appliedId={state.appliedDisplayId}
            pending={pending}
            assignments={state.config.monitorAssignments}
            profiles={state.config.profiles}
            onSelect={onDraftDisplay}
          />
        </section>
        <LivePreview adjustments={draftAdjustments} />
        <CurvePreview adjustments={draftAdjustments} theme={state.config.settings.theme} />
      </div>
      <div className="space-y-4">
        <section className="glass-card p-4">
          <div className="mb-3 flex items-center justify-between gap-2">
            <h2 className="text-[15px] font-semibold">{t("preset.title")}</h2>
            <div className="flex gap-1">
              <button type="button" className="ios-text-button" disabled={!canUndo} onClick={onUndo}>
                {t("history.undo")}
              </button>
              <button type="button" className="ios-text-button" disabled={!canRedo} onClick={onRedo}>
                {t("history.redo")}
              </button>
            </div>
          </div>
          <PresetCards
            value={draftAdjustments}
            onSelect={(adjustments) => onDraftAdjustments(adjustments)}
          />
        </section>
        <section className="glass-card space-y-4 p-4">
          <ColorControls
            value={draftAdjustments}
            onChange={(patch) => onDraftAdjustments({ ...draftAdjustments, ...patch })}
          />
          <button
            type="button"
            className="ios-pill secondary"
            onClick={() => onDraftAdjustments({ ...NEUTRAL_ADJUSTMENTS })}
          >
            {t("color.resetNeutral")}
          </button>
        </section>
      </div>
    </div>
  );
}

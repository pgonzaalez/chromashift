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
  onDraftAdjustments: (next: ColorAdjustments) => void;
  onDraftDisplay: (id: string) => void;
};

export default function ColorStudio({
  state,
  draftAdjustments,
  draftDisplayId,
  onDraftAdjustments,
  onDraftDisplay,
}: Props) {
  const { t } = useI18n();
  return (
    <div className="studio-grid">
      <div className="space-y-4">
        <section className="glass-card p-4">
          <div className="mb-3">
            <h2 className="text-[15px] font-semibold">{t("display.picker")}</h2>
            <p className="text-[12px] text-[var(--secondary)]">{t("display.pickerHint")}</p>
          </div>
          <MonitorPicker
            displays={state.backend.displays}
            selectedId={draftDisplayId}
            appliedId={state.appliedDisplayId}
            onSelect={onDraftDisplay}
          />
        </section>
        <LivePreview adjustments={draftAdjustments} />
        <CurvePreview adjustments={draftAdjustments} theme={state.config.settings.theme} />
      </div>
      <div className="space-y-4">
        <section className="glass-card p-4">
          <h2 className="mb-3 text-[15px] font-semibold">{t("preset.title")}</h2>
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

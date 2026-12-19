import { useI18n } from "../i18n/context";
import type { MessageKey } from "../i18n/messages";
import { DEFAULT_ADJUSTMENTS, type ColorAdjustments } from "../types";

export type VisualPreset = {
  id: string;
  label: MessageKey;
  adjustments: ColorAdjustments;
  swatch: string;
};

export const VISUAL_PRESETS: VisualPreset[] = [
  {
    id: "neutral",
    label: "preset.neutral",
    adjustments: { ...DEFAULT_ADJUSTMENTS },
    swatch: "linear-gradient(135deg, #f5f5f7, #d2d2d7 55%, #8e8e93)",
  },
  {
    id: "night",
    label: "preset.night",
    adjustments: { ...DEFAULT_ADJUSTMENTS, brightness: 0.86, temperature: 4200, vibrance: 8 },
    swatch: "linear-gradient(135deg, #ffb347, #ff7a18 50%, #7a2e0e)",
  },
  {
    id: "gaming",
    label: "preset.gaming",
    adjustments: { ...DEFAULT_ADJUSTMENTS, contrast: 1.12, gamma: 1.05, vibrance: 70 },
    swatch: "linear-gradient(135deg, #32d74b, #0a84ff 55%, #bf5af2)",
  },
  {
    id: "cinema",
    label: "preset.cinema",
    adjustments: { ...DEFAULT_ADJUSTMENTS, contrast: 1.08, temperature: 5600, vibrance: 42 },
    swatch: "linear-gradient(135deg, #1c1c1e, #5e5ce6 50%, #ffd60a)",
  },
  {
    id: "reading",
    label: "preset.reading",
    adjustments: { ...DEFAULT_ADJUSTMENTS, brightness: 0.92, contrast: 1.04, temperature: 4800 },
    swatch: "linear-gradient(135deg, #f3e6c8, #d7b98a 60%, #8c6a3d)",
  },
  {
    id: "editing",
    label: "preset.editing",
    adjustments: { ...DEFAULT_ADJUSTMENTS, contrast: 1.06, gamma: 1.02, temperature: 6500, vibrance: 12 },
    swatch: "linear-gradient(135deg, #64d2ff, #ffffff 48%, #ff9f0a)",
  },
];

type Props = {
  value: ColorAdjustments;
  onSelect: (adjustments: ColorAdjustments) => void;
};

export default function PresetCards({ value, onSelect }: Props) {
  const { t } = useI18n();
  return (
    <div className="preset-grid">
      {VISUAL_PRESETS.map((preset) => {
        const active =
          preset.adjustments.brightness === value.brightness &&
          preset.adjustments.contrast === value.contrast &&
          preset.adjustments.gamma === value.gamma &&
          preset.adjustments.temperature === value.temperature &&
          preset.adjustments.vibrance === value.vibrance &&
          preset.adjustments.gainR === value.gainR &&
          preset.adjustments.gainG === value.gainG &&
          preset.adjustments.gainB === value.gainB;
        return (
          <button
            key={preset.id}
            type="button"
            className={`preset-card ${active ? "is-active" : ""}`}
            onClick={() => onSelect({ ...preset.adjustments })}
          >
            <span className="preset-swatch" style={{ background: preset.swatch }} />
            <span>{t(preset.label)}</span>
          </button>
        );
      })}
    </div>
  );
}

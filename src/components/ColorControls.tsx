import type { ColorAdjustments } from "../types";
import { useI18n } from "../i18n/context";
import { IosSlider, IosSwitch } from "./IosControls";

type Props = {
  value: ColorAdjustments;
  onChange: (patch: Partial<ColorAdjustments>) => void;
};

export function formatColorValue(
  kind: "ratio" | "kelvin" | "percent",
  value: number,
): string {
  if (kind === "kelvin") return `${Math.round(value)} K`;
  if (kind === "percent") return `${Math.round(value)}%`;
  return value.toFixed(2);
}

export default function ColorControls({ value, onChange }: Props) {
  const { t } = useI18n();
  return (
    <div className="space-y-4">
      <IosSlider
        label={t("color.brightness")}
        min={0.4}
        max={1.6}
        step={0.01}
        value={value.brightness}
        display={formatColorValue("ratio", value.brightness)}
        accent="#ffd60a"
        track="linear-gradient(90deg, #1c1c1e 0%, #8e8e93 42%, #fff4c2 100%)"
        onChange={(brightness) => onChange({ brightness })}
      />
      <IosSlider
        label={t("color.contrast")}
        min={0.4}
        max={1.8}
        step={0.01}
        value={value.contrast}
        display={formatColorValue("ratio", value.contrast)}
        accent="#8e8e93"
        track="linear-gradient(90deg, #d1d1d6 0%, #8e8e93 50%, #1c1c1e 100%)"
        onChange={(contrast) => onChange({ contrast })}
      />
      <IosSlider
        label={t("color.gamma")}
        min={0.4}
        max={2.8}
        step={0.01}
        value={value.gamma}
        display={formatColorValue("ratio", value.gamma)}
        accent="#bf5af2"
        track="linear-gradient(90deg, #3a2060 0%, #bf5af2 48%, #f4d9ff 100%)"
        onChange={(gamma) => onChange({ gamma })}
      />
      <IosSlider
        label={t("color.temperature")}
        min={1000}
        max={10000}
        step={50}
        value={value.temperature}
        display={formatColorValue("kelvin", value.temperature)}
        accent="#ff9f0a"
        track="linear-gradient(90deg, #ff9f0a 0%, #ffe7b0 38%, #f5f7ff 62%, #64d2ff 100%)"
        onChange={(temperature) => onChange({ temperature })}
      />
      <div className="pt-1">
        <div className="mb-3 text-[13px] font-semibold uppercase tracking-[0.04em] text-[var(--secondary)]">
          {t("color.gain")}
        </div>
        <div className="space-y-4">
          <IosSlider
            label={t("color.gainR")}
            min={0.5}
            max={1.2}
            step={0.01}
            value={value.gainR ?? 1}
            display={formatColorValue("percent", (value.gainR ?? 1) * 100)}
            accent="#ff453a"
            track="linear-gradient(90deg, #4a1210 0%, #ff453a 100%)"
            onChange={(gainR) => onChange({ gainR })}
          />
          <IosSlider
            label={t("color.gainG")}
            min={0.5}
            max={1.2}
            step={0.01}
            value={value.gainG ?? 1}
            display={formatColorValue("percent", (value.gainG ?? 1) * 100)}
            accent="#32d74b"
            track="linear-gradient(90deg, #0f3d1c 0%, #32d74b 100%)"
            onChange={(gainG) => onChange({ gainG })}
          />
          <IosSlider
            label={t("color.gainB")}
            min={0.5}
            max={1.2}
            step={0.01}
            value={value.gainB ?? 1}
            display={formatColorValue("percent", (value.gainB ?? 1) * 100)}
            accent="#0a84ff"
            track="linear-gradient(90deg, #0a2540 0%, #0a84ff 100%)"
            onChange={(gainB) => onChange({ gainB })}
          />
        </div>
      </div>
      <IosSlider
        label={t("color.vibrance")}
        min={0}
        max={100}
        step={1}
        value={value.vibrance}
        display={formatColorValue("percent", value.vibrance)}
        accent="#ff375f"
        track="linear-gradient(90deg, #8e8e93 0%, #ff9f0a 45%, #ff375f 100%)"
        onChange={(vibrance) => onChange({ vibrance })}
      />
      <div className="flex items-center justify-between gap-4 pt-1">
        <span className="text-[15px] font-medium">{t("color.perChannel")}</span>
        <IosSwitch
          checked={value.perChannelGamma}
          label={t("color.perChannel")}
          onChange={(perChannelGamma) => onChange({ perChannelGamma })}
        />
      </div>
      {value.perChannelGamma && (
        <div className="space-y-4">
          <IosSlider
            label={t("color.red")}
            min={0.4}
            max={2.8}
            step={0.01}
            value={value.gammaR}
            display={formatColorValue("ratio", value.gammaR)}
            accent="#ff453a"
            track="linear-gradient(90deg, #4a1210 0%, #ff453a 100%)"
            onChange={(gammaR) => onChange({ gammaR })}
          />
          <IosSlider
            label={t("color.green")}
            min={0.4}
            max={2.8}
            step={0.01}
            value={value.gammaG}
            display={formatColorValue("ratio", value.gammaG)}
            accent="#32d74b"
            track="linear-gradient(90deg, #0f3d1c 0%, #32d74b 100%)"
            onChange={(gammaG) => onChange({ gammaG })}
          />
          <IosSlider
            label={t("color.blue")}
            min={0.4}
            max={2.8}
            step={0.01}
            value={value.gammaB}
            display={formatColorValue("ratio", value.gammaB)}
            accent="#0a84ff"
            track="linear-gradient(90deg, #0a2540 0%, #0a84ff 100%)"
            onChange={(gammaB) => onChange({ gammaB })}
          />
        </div>
      )}
    </div>
  );
}

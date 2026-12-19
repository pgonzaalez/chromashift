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
        onChange={(temperature) => onChange({ temperature })}
      />
      <IosSlider
        label={t("color.vibrance")}
        min={0}
        max={100}
        step={1}
        value={value.vibrance}
        display={formatColorValue("percent", value.vibrance)}
        accent="#ff375f"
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
            onChange={(gammaB) => onChange({ gammaB })}
          />
        </div>
      )}
    </div>
  );
}

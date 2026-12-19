import { useMemo } from "react";
import { curvePoints } from "../lut";
import { useI18n } from "../i18n/context";
import type { ColorAdjustments } from "../types";

type Props = {
  adjustments: ColorAdjustments;
  theme: "dark" | "light";
};

const WIDTH = 560;
const HEIGHT = 196;
const PAD = 10;

export default function CurvePreview({ adjustments, theme }: Props) {
  const { t } = useI18n();
  const points = useMemo(() => curvePoints(adjustments), [adjustments]);
  const plotW = WIDTH - PAD * 2;
  const plotH = HEIGHT - PAD * 2;
  const grid = theme === "light" ? "rgba(60,60,67,0.16)" : "rgba(84,84,88,0.45)";
  const canvas = theme === "light" ? "#ffffff" : "#141416";
  const neutral = theme === "light" ? "rgba(60,60,67,0.28)" : "rgba(235,235,245,0.22)";

  const pathFor = (channel: 0 | 1 | 2) =>
    points
      .map((point, index) => {
        const x = PAD + (index / 255) * plotW;
        const y = PAD + (1 - point[channel]) * plotH;
        return `${index === 0 ? "M" : "L"}${x.toFixed(2)} ${y.toFixed(2)}`;
      })
      .join(" ");

  return (
    <div className="glass-card p-4">
      <div className="mb-2 flex items-center justify-between gap-3">
        <div>
          <h3 className="text-[15px] font-semibold">{t("color.curve")}</h3>
          <p className="text-[12px] text-[var(--secondary)]">{t("color.curveHint")}</p>
        </div>
        <div className="flex gap-3 text-[11px] font-semibold text-[var(--secondary)]">
          <span className="text-[#ff453a]">R</span>
          <span className="text-[#32d74b]">G</span>
          <span className="text-[#0a84ff]">B</span>
          <span>{t("color.neutralRef")}</span>
        </div>
      </div>
      <svg
        className="curve-svg h-[196px] w-full rounded-2xl"
        viewBox={`0 0 ${WIDTH} ${HEIGHT}`}
        role="img"
        aria-label={t("color.curve")}
      >
        <rect width={WIDTH} height={HEIGHT} rx="16" fill={canvas} />
        {[1, 2, 3].map((step) => {
          const x = PAD + (plotW / 4) * step;
          const y = PAD + (plotH / 4) * step;
          return (
            <g key={step} stroke={grid} strokeWidth="1">
              <line x1={x} y1={PAD} x2={x} y2={HEIGHT - PAD} />
              <line x1={PAD} y1={y} x2={WIDTH - PAD} y2={y} />
            </g>
          );
        })}
        <line
          x1={PAD}
          y1={HEIGHT - PAD}
          x2={WIDTH - PAD}
          y2={PAD}
          stroke={neutral}
          strokeWidth="1.4"
          strokeDasharray="4 5"
        />
        <path d={pathFor(0)} fill="none" stroke="#ff453a" strokeWidth="2.4" strokeLinejoin="round" />
        <path d={pathFor(1)} fill="none" stroke="#32d74b" strokeWidth="2.4" strokeLinejoin="round" />
        <path d={pathFor(2)} fill="none" stroke="#0a84ff" strokeWidth="2.4" strokeLinejoin="round" />
      </svg>
    </div>
  );
}

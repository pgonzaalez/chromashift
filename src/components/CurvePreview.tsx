import { useEffect, useRef } from "react";
import type { ColorAdjustments } from "../types";
import { curvePreview } from "../api";
import { useI18n } from "../i18n/context";

type Props = {
  adjustments: ColorAdjustments;
  theme: "dark" | "light";
};

export default function CurvePreview({ adjustments, theme }: Props) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const { t } = useI18n();

  useEffect(() => {
    let cancelled = false;
    const canvas = canvasRef.current;
    if (!canvas) return;

    const draw = (points: [number, number, number][]) => {
      const ctx = canvas.getContext("2d");
      if (!ctx) return;
      const width = canvas.width;
      const height = canvas.height;
      ctx.clearRect(0, 0, width, height);
      ctx.fillStyle = theme === "light" ? "#ffffff" : "#141416";
      ctx.fillRect(0, 0, width, height);
      ctx.strokeStyle = theme === "light" ? "rgba(60,60,67,0.16)" : "rgba(84,84,88,0.45)";
      ctx.lineWidth = 1;
      for (let i = 1; i < 4; i += 1) {
        const x = (width / 4) * i;
        const y = (height / 4) * i;
        ctx.beginPath();
        ctx.moveTo(x, 0);
        ctx.lineTo(x, height);
        ctx.stroke();
        ctx.beginPath();
        ctx.moveTo(0, y);
        ctx.lineTo(width, y);
        ctx.stroke();
      }
      const colors = ["#ff453a", "#32d74b", "#0a84ff"];
      colors.forEach((color, channel) => {
        ctx.strokeStyle = color;
        ctx.lineWidth = 2.4;
        ctx.lineJoin = "round";
        ctx.beginPath();
        points.forEach((point, index) => {
          const x = (index / 255) * width;
          const y = height - point[channel] * height;
          if (index === 0) ctx.moveTo(x, y);
          else ctx.lineTo(x, y);
        });
        ctx.stroke();
      });
    };

    curvePreview(adjustments)
      .then((points) => {
        if (!cancelled) draw(points);
      })
      .catch(() => {
        if (!cancelled) draw(fallbackCurve(adjustments));
      });

    return () => {
      cancelled = true;
    };
  }, [adjustments, theme]);

  return (
    <div className="glass-card p-4">
      <div className="mb-3 flex items-center justify-between">
        <h3 className="text-[15px] font-semibold">{t("color.curve")}</h3>
        <div className="flex gap-3 text-[11px] font-semibold text-[var(--secondary)]">
          <span className="text-[#ff453a]">R</span>
          <span className="text-[#32d74b]">G</span>
          <span className="text-[#0a84ff]">B</span>
        </div>
      </div>
      <canvas ref={canvasRef} width={560} height={180} className="h-[180px] w-full rounded-2xl" />
    </div>
  );
}

function fallbackCurve(adjustments: ColorAdjustments): [number, number, number][] {
  return Array.from({ length: 256 }, (_, index) => {
    const x = index / 255;
    const y = Math.min(1, Math.max(0, ((x - 0.5) * adjustments.contrast + 0.5) * adjustments.brightness));
    const g = Math.pow(y, 1 / Math.max(adjustments.gamma, 0.05));
    return [g, g, g];
  });
}

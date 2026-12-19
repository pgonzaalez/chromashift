import { useEffect, useRef } from "react";
import type { ColorAdjustments } from "../types";
import { curvePreview } from "../api";

type Props = {
  adjustments: ColorAdjustments;
};

export default function CurvePreview({ adjustments }: Props) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);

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
      ctx.fillStyle = "#0f131b";
      ctx.fillRect(0, 0, width, height);

      ctx.strokeStyle = "#232836";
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

      const colors = ["#fb7185", "#3ee0c4", "#60a5fa"];
      colors.forEach((color, channel) => {
        ctx.strokeStyle = color;
        ctx.lineWidth = 2;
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
  }, [adjustments]);

  return (
    <div className="rounded-2xl border border-[#232836] bg-[#10141c] p-4">
      <div className="mb-3 flex items-center justify-between">
        <h3 className="text-sm font-medium text-slate-200">LUT curve preview</h3>
        <div className="flex gap-3 text-[11px] text-slate-400">
          <span className="text-rose-400">R</span>
          <span className="text-teal-300">G</span>
          <span className="text-blue-400">B</span>
        </div>
      </div>
      <canvas ref={canvasRef} width={520} height={220} className="h-[220px] w-full rounded-xl" />
      <div className="mt-3 grid grid-cols-8 gap-1">
        {swatches(adjustments).map((color) => (
          <div
            key={color}
            className="h-7 rounded-md border border-white/5"
            style={{ background: color }}
          />
        ))}
      </div>
    </div>
  );
}

function fallbackCurve(adjustments: ColorAdjustments): [number, number, number][] {
  return Array.from({ length: 256 }, (_, index) => {
    const x = index / 255;
    const y = Math.min(
      1,
      Math.max(0, ((x - 0.5) * adjustments.contrast + 0.5) * adjustments.brightness),
    );
    const g = Math.pow(y, 1 / Math.max(adjustments.gamma, 0.05));
    return [g, g, g];
  });
}

function swatches(adjustments: ColorAdjustments): string[] {
  const warmth = (6500 - adjustments.temperature) / 5500;
  return Array.from({ length: 8 }, (_, index) => {
    const base = 30 + index * 28;
    const r = Math.min(255, Math.max(0, base + warmth * 40));
    const g = Math.min(255, Math.max(0, base * adjustments.brightness));
    const b = Math.min(255, Math.max(0, base - warmth * 50));
    return `rgb(${r}, ${g}, ${b})`;
  });
}

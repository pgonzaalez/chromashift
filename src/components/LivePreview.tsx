import { useState } from "react";
import { previewCssFilter, previewOverlay } from "../colorPreview";
import { useI18n } from "../i18n/context";
import type { ColorAdjustments } from "../types";
import { Segmented } from "./IosControls";

type Props = {
  adjustments: ColorAdjustments;
};

export default function LivePreview({ adjustments }: Props) {
  const { t } = useI18n();
  const [mode, setMode] = useState<"after" | "split">("split");
  const [split, setSplit] = useState(52);
  const filter = previewCssFilter(adjustments);
  const overlay = previewOverlay(adjustments);

  return (
    <section className="glass-card overflow-hidden p-4">
      <div className="mb-3 flex items-center justify-between gap-3">
        <div>
          <h3 className="text-[15px] font-semibold">{t("preview.title")}</h3>
          <p className="text-[12px] text-[var(--secondary)]">{t("preview.subtitle")}</p>
        </div>
        <div className="w-[210px]">
          <Segmented
            ariaLabel={t("preview.compare")}
            value={mode}
            onChange={setMode}
            options={[
              { id: "after", label: t("preview.after") },
              { id: "split", label: t("preview.split") },
            ]}
          />
        </div>
      </div>
      <div className="preview-frame">
        <PreviewScene />
        <div
          className="preview-after"
          style={{
            clipPath: mode === "split" ? `inset(0 0 0 ${split}%)` : undefined,
          }}
        >
          <div className="preview-filtered" style={{ filter }}>
            <PreviewScene />
            <div className="preview-tint" style={{ background: overlay }} />
          </div>
        </div>
        {mode === "split" && (
          <>
            <div className="preview-split-line" style={{ left: `${split}%` }} />
            <input
              className="preview-split-range"
              type="range"
              min={8}
              max={92}
              value={split}
              aria-label={t("preview.split")}
              onChange={(event) => setSplit(Number(event.target.value))}
            />
            <span className="preview-tag preview-tag-before">{t("preview.before")}</span>
            <span className="preview-tag preview-tag-after">{t("preview.after")}</span>
          </>
        )}
      </div>
      <div className="spectrum-bar" aria-hidden="true" />
    </section>
  );
}

function PreviewScene() {
  return (
    <div className="preview-scene">
      <div className="preview-wallpaper" />
      <div className="preview-window">
        <div className="preview-window-bar">
          <span />
          <span />
          <span />
        </div>
        <div className="preview-window-body">
          <div className="preview-swatch swatch-a" />
          <div className="preview-swatch swatch-b" />
          <div className="preview-swatch swatch-c" />
          <div className="preview-lines">
            <i />
            <i />
            <i />
          </div>
        </div>
      </div>
    </div>
  );
}

import { displayResolution, displayTitle } from "../draft";
import { useI18n } from "../i18n/context";
import type { DisplayInfo } from "../types";

type Props = {
  displays: DisplayInfo[];
  selectedId: string;
  appliedId: string;
  onSelect: (id: string) => void;
};

export default function MonitorPicker({ displays, selectedId, appliedId, onSelect }: Props) {
  const { t, language } = useI18n();
  if (displays.length === 0) {
    return <p className="text-[13px] text-[var(--secondary)]">{t("display.none")}</p>;
  }

  const minX = Math.min(...displays.map((display) => display.x));
  const minY = Math.min(...displays.map((display) => display.y));
  const maxX = Math.max(...displays.map((display) => display.x + Math.max(display.width, 1)));
  const maxY = Math.max(...displays.map((display) => display.y + Math.max(display.height, 1)));
  const spanX = Math.max(maxX - minX, 1);
  const spanY = Math.max(maxY - minY, 1);

  return (
    <div className="monitor-stage" role="listbox" aria-label={t("display.picker")}>
      {displays.map((display, index) => {
        const selected = display.id === selectedId;
        const applied = display.id === appliedId;
        const width = Math.max(display.width, 1);
        const height = Math.max(display.height, 1);
        const left = ((display.x - minX) / spanX) * 100;
        const top = ((display.y - minY) / spanY) * 100;
        const w = (width / spanX) * 100;
        const h = (height / spanY) * 100;
        return (
          <button
            key={display.id}
            type="button"
            role="option"
            aria-selected={selected}
            className={`monitor-tile ${selected ? "is-selected" : ""} ${applied ? "is-applied" : ""}`}
            style={{
              left: `${left}%`,
              top: `${top}%`,
              width: `${Math.max(w - 2.4, 18)}%`,
              height: `${Math.max(h - 4, 42)}%`,
            }}
            onClick={() => onSelect(display.id)}
          >
            <span className="monitor-screen">
              <span className="monitor-name">{displayTitle(display, index + 1, language)}</span>
              <span className="monitor-meta">{displayResolution(display)}</span>
              {(display.primary || display.isPrimary) && (
                <span className="monitor-badge">{t("backend.primary")}</span>
              )}
            </span>
            <span className="monitor-stand" />
          </button>
        );
      })}
    </div>
  );
}

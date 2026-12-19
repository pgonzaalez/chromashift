import { displayResolution, displayTitle } from "../draft";
import { useI18n } from "../i18n/context";
import { isNeutralAdjustments, localizedProfileName } from "../profiles";
import type { ColorProfile, DisplayInfo, MonitorAssignment } from "../types";

type Props = {
  displays: DisplayInfo[];
  selectedId: string;
  appliedId: string;
  pending: boolean;
  assignments: MonitorAssignment[];
  profiles: ColorProfile[];
  onSelect: (id: string) => void;
};

export default function MonitorPicker({
  displays,
  selectedId,
  appliedId,
  pending,
  assignments,
  profiles,
  onSelect,
}: Props) {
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
        const assignment = assignments.find((item) => item.displayId === display.id);
        const profile = profiles.find((item) => item.id === assignment?.profileId);
        const neutral = !assignment || isNeutralAdjustments(assignment.adjustments);
        const status =
          selected && pending
            ? t("display.statusDraft")
            : neutral
              ? t("display.statusNeutral")
              : t("display.statusActive");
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
              <span className={`monitor-pill ${selected && pending ? "is-draft" : neutral ? "is-neutral" : "is-active"}`}>
                {status}
              </span>
              <span className="monitor-name">{displayTitle(display, index + 1, language)}</span>
              <span className="monitor-meta">
                {profile ? localizedProfileName(profile, t) : t("app.manual")} · {displayResolution(display)}
              </span>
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

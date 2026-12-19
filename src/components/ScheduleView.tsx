import { displayTitle } from "../draft";
import { useI18n } from "../i18n/context";
import { localizedProfileName } from "../profiles";
import type { RuntimeState, ScheduleSettings } from "../types";
import { IosSwitch } from "./IosControls";

type Props = {
  state: RuntimeState;
  onSave: (schedule: ScheduleSettings) => Promise<void>;
};

export default function ScheduleView({ state, onSave }: Props) {
  const { t, language } = useI18n();
  const schedule = state.config.schedule;

  const save = (patch: Partial<ScheduleSettings>) => {
    void onSave({ ...schedule, ...patch });
  };

  const toggleDisplay = (displayId: string) => {
    const current = schedule.displayIds;
    const next =
      current.length === 0
        ? state.backend.displays.map((display) => display.id).filter((id) => id !== displayId)
        : current.includes(displayId)
          ? current.filter((id) => id !== displayId)
          : [...current, displayId];
    const allSelected = next.length === state.backend.displays.length;
    save({ displayIds: allSelected ? [] : next });
  };

  const periodLabel =
    state.schedulePeriod === "night"
      ? t("schedule.periodNight")
      : state.schedulePeriod === "day"
        ? t("schedule.periodDay")
        : t("schedule.periodOff");

  return (
    <div className="mx-auto max-w-3xl space-y-4">
      <section className="glass-card p-4">
        <div className="flex items-center justify-between gap-4">
          <div>
            <h2 className="text-[15px] font-semibold">{t("schedule.enable")}</h2>
            <p className="text-[12px] text-[var(--secondary)]">{t("schedule.subtitle")}</p>
          </div>
          <IosSwitch
            checked={schedule.enabled}
            label={t("schedule.enable")}
            onChange={(enabled) => save({ enabled })}
          />
        </div>
        <div className="mt-4 rounded-2xl bg-[var(--fill)] px-4 py-3 text-[13px]">
          <div className="font-semibold">{periodLabel}</div>
          {state.scheduleNextSwitch && (
            <div className="text-[var(--secondary)]">
              {t("schedule.nextSwitch", { time: state.scheduleNextSwitch })}
            </div>
          )}
        </div>
      </section>

      <section className="glass-card space-y-4 p-4">
        <label className="block space-y-2">
          <span className="text-[15px] font-semibold">{t("schedule.dayProfile")}</span>
          <select
            className="ios-field"
            value={schedule.dayProfileId}
            onChange={(event) => save({ dayProfileId: event.target.value })}
          >
            {state.config.profiles.map((profile) => (
              <option key={profile.id} value={profile.id}>
                {localizedProfileName(profile, t)}
              </option>
            ))}
          </select>
        </label>
        <label className="block space-y-2">
          <span className="text-[15px] font-semibold">{t("schedule.nightProfile")}</span>
          <select
            className="ios-field"
            value={schedule.nightProfileId}
            onChange={(event) => save({ nightProfileId: event.target.value })}
          >
            {state.config.profiles.map((profile) => (
              <option key={profile.id} value={profile.id}>
                {localizedProfileName(profile, t)}
              </option>
            ))}
          </select>
        </label>
        <div className="grid grid-cols-2 gap-3">
          <label className="block space-y-2">
            <span className="text-[15px] font-semibold">{t("schedule.nightStart")}</span>
            <input
              className="ios-field"
              type="time"
              value={schedule.nightStart}
              onChange={(event) => save({ nightStart: event.target.value })}
            />
          </label>
          <label className="block space-y-2">
            <span className="text-[15px] font-semibold">{t("schedule.nightEnd")}</span>
            <input
              className="ios-field"
              type="time"
              value={schedule.nightEnd}
              onChange={(event) => save({ nightEnd: event.target.value })}
            />
          </label>
        </div>
      </section>

      <section className="glass-card p-4">
        <h3 className="mb-3 text-[15px] font-semibold">{t("schedule.targets")}</h3>
        <label className="mb-2 flex items-center gap-2 text-[14px]">
          <input
            type="checkbox"
            checked={schedule.displayIds.length === 0}
            onChange={() => save({ displayIds: [] })}
          />
          {t("schedule.allDisplays")}
        </label>
        <div className="space-y-2">
          {state.backend.displays.map((display, index) => {
            const checked =
              schedule.displayIds.length === 0 || schedule.displayIds.includes(display.id);
            return (
              <label key={display.id} className="flex items-center gap-2 text-[14px]">
                <input
                  type="checkbox"
                  checked={checked}
                  onChange={() => toggleDisplay(display.id)}
                />
                {displayTitle(display, index + 1, language)}
              </label>
            );
          })}
        </div>
      </section>
    </div>
  );
}

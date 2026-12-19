import { useEffect } from "react";
import { useI18n } from "../i18n/context";
import { SAFETY_COUNTDOWN_SECONDS } from "../safety";

type Props = {
  secondsLeft: number;
  onKeep: () => void;
  onRevert: () => void;
};

export default function SafetyModal({ secondsLeft, onKeep, onRevert }: Props) {
  const { t } = useI18n();

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.preventDefault();
        onRevert();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onRevert]);

  const progress = Math.max(0, Math.min(1, secondsLeft / SAFETY_COUNTDOWN_SECONDS));

  return (
    <div className="ios-backdrop safety-backdrop">
      <div role="dialog" aria-modal="true" aria-label={t("safety.title")} className="ios-sheet safety-sheet">
        <div className="px-5 pb-2 pt-5">
          <h2 className="text-[22px] font-semibold tracking-[-0.02em]">{t("safety.title")}</h2>
          <p className="mt-2 text-[14px] leading-5 text-[var(--secondary)]">{t("safety.body")}</p>
          <div className="safety-meter mt-4">
            <div className="safety-meter-fill" style={{ width: `${progress * 100}%` }} />
          </div>
          <p className="mt-2 text-[13px] font-semibold tabular-nums">
            {t("safety.countdown", { seconds: secondsLeft })}
          </p>
        </div>
        <div className="flex items-center justify-end gap-2 border-t border-[var(--separator)] px-5 py-3">
          <button type="button" className="ios-pill secondary" onClick={onRevert}>
            {t("safety.revert")}
          </button>
          <button type="button" className="ios-pill" onClick={onKeep}>
            {t("safety.keep")}
          </button>
        </div>
      </div>
    </div>
  );
}

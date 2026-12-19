import { displayResolution, displayTitle } from "../draft";
import { useI18n } from "../i18n/context";
import type { DisplayInfo } from "../types";

type Props = {
  display: DisplayInfo | undefined;
  displayIndex: number;
  onConfirm: () => void;
  onDiscard: () => void;
};

export default function PendingBar({ display, displayIndex, onConfirm, onDiscard }: Props) {
  const { t, language } = useI18n();
  const name = display ? displayTitle(display, displayIndex, language) : t("display.unknown");
  const resolution = display ? displayResolution(display) : "";
  return (
    <div className="pending-bar" role="status">
      <div className="min-w-0">
        <div className="text-[14px] font-semibold">{t("pending.title")}</div>
        <div className="truncate text-[12px] text-[var(--secondary)]">
          {t("pending.target", { name, resolution })}
        </div>
      </div>
      <div className="flex shrink-0 gap-2">
        <button type="button" className="ios-pill secondary" onClick={onDiscard}>
          {t("pending.discard")}
        </button>
        <button type="button" className="ios-pill" onClick={onConfirm}>
          {t("pending.confirm")}
        </button>
      </div>
    </div>
  );
}

import { useI18n } from "../i18n/context";
import type { UpdateStatus } from "../updates";

type Props = {
  status: UpdateStatus;
  onInstall: () => void;
  onDismiss: () => void;
};

export default function UpdateBanner({ status, onInstall, onDismiss }: Props) {
  const { t } = useI18n();
  if (status.kind === "idle" || status.kind === "checking" || status.kind === "none") {
    return null;
  }
  if (status.kind === "error" && status.silent) return null;

  return (
    <div className="px-8 pt-4">
      <div className="ios-card flex items-start justify-between gap-4 px-4 py-3">
        <div className="min-w-0">
          {status.kind === "available" && (
            <>
              <div className="text-[15px] font-semibold">
                {t("updates.ready", { version: status.version })}
              </div>
              <p className="mt-1 line-clamp-2 text-[12px] text-[var(--secondary)]">
                {status.notes || t("updates.notesFallback")}
              </p>
            </>
          )}
          {status.kind === "downloading" && (
            <>
              <div className="text-[15px] font-semibold">
                {t("updates.downloading", { version: status.version })}
              </div>
              <div className="mt-2 h-1.5 overflow-hidden rounded-full bg-[var(--fill)]">
                <div
                  className="h-full rounded-full bg-[var(--tint)] transition-all"
                  style={{ width: `${status.progress}%` }}
                />
              </div>
              <p className="mt-1 text-[12px] text-[var(--secondary)]">{status.progress}%</p>
            </>
          )}
          {status.kind === "installing" && (
            <div className="text-[15px] font-semibold">{t("updates.installing")}</div>
          )}
          {status.kind === "error" && <div className="text-[14px] text-[var(--orange)]">{t(status.code)}</div>}
        </div>
        <div className="flex shrink-0 gap-2">
          {status.kind === "available" && (
            <button type="button" className="ios-pill" onClick={onInstall}>
              {t("updates.install")}
            </button>
          )}
          {status.kind !== "downloading" && status.kind !== "installing" && (
            <button type="button" className="ios-pill secondary" onClick={onDismiss}>
              {t("updates.later")}
            </button>
          )}
        </div>
      </div>
    </div>
  );
}

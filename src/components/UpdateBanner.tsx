import type { UpdateStatus } from "../updates";

type Props = {
  status: UpdateStatus;
  onInstall: () => void;
  onDismiss: () => void;
};

export default function UpdateBanner({ status, onInstall, onDismiss }: Props) {
  if (status.kind === "idle" || status.kind === "checking" || status.kind === "none") {
    return null;
  }

  if (status.kind === "error" && status.silent) {
    return null;
  }

  return (
    <div className="border-b border-[#3a3a3a] bg-[#2b2b2b] px-6 py-3">
      <div className="flex items-start justify-between gap-4">
        <div className="min-w-0">
          {status.kind === "available" && (
            <>
              <div className="text-sm font-medium text-white">
                ChromaShift {status.version} is ready to install
              </div>
              <p className="mt-1 line-clamp-2 text-xs text-slate-400">
                {status.notes || "A new signed release is available."}
              </p>
            </>
          )}
          {status.kind === "downloading" && (
            <>
              <div className="text-sm font-medium text-white">
                Downloading ChromaShift {status.version}…
              </div>
              <div className="mt-2 h-1.5 overflow-hidden rounded-full bg-[#1a1a1a]">
                <div
                  className="h-full rounded-full bg-[#60cdff] transition-all"
                  style={{ width: `${status.progress}%` }}
                />
              </div>
              <p className="mt-1 text-xs text-slate-400">{status.progress}%</p>
            </>
          )}
          {status.kind === "installing" && (
            <div className="text-sm font-medium text-white">
              Installing the update and restarting…
            </div>
          )}
          {status.kind === "error" && (
            <div className="text-sm text-amber-200">{status.message}</div>
          )}
        </div>
        <div className="flex shrink-0 gap-2">
          {status.kind === "available" && (
            <button
              className="rounded-md bg-[#60cdff] px-3 py-1.5 text-sm font-medium text-[#003544]"
              onClick={onInstall}
            >
              Install and restart
            </button>
          )}
          {status.kind !== "downloading" && status.kind !== "installing" && (
            <button
              className="rounded-md border border-[#4a4a4a] px-3 py-1.5 text-sm text-slate-200"
              onClick={onDismiss}
            >
              Later
            </button>
          )}
        </div>
      </div>
    </div>
  );
}

import { useEffect, useMemo, useState } from "react";
import {
  applyProfile,
  appVersion,
  endPreview,
  getState,
  isTauri,
  listProcesses,
  onState,
  previewAdjustments,
  quitApp,
  resetDefault,
  saveConfig,
  setAutoSwitch,
  setPreviewForeground,
} from "./api";
import KeybindingsView from "./components/KeybindingsView";
import PerAppView from "./components/PerAppView";
import ProfilesView from "./components/ProfilesView";
import SettingsView from "./components/SettingsView";
import UpdateBanner from "./components/UpdateBanner";
import { Segmented } from "./components/IosControls";
import { I18nProvider, useI18n } from "./i18n/context";
import { localizedProfileName } from "./profiles";
import type { AppConfig, AppLanguage, ColorAdjustments, ProcessInfo, RuntimeState } from "./types";
import { checkForAppUpdate, installAppUpdate, type UpdateStatus } from "./updates";

type View = "perApp" | "profiles" | "keys" | "settings";

export default function App() {
  const [state, setState] = useState<RuntimeState | null>(null);
  const language = state?.config.settings.language ?? "es";
  return (
    <I18nProvider language={language}>
      <AppShell state={state} setState={setState} />
    </I18nProvider>
  );
}

function AppShell({
  state,
  setState,
}: {
  state: RuntimeState | null;
  setState: (state: RuntimeState | null) => void;
}) {
  const { t } = useI18n();
  const [view, setView] = useState<View>("perApp");
  const [error, setError] = useState<string | null>(null);
  const [version, setVersion] = useState("0.2.0");
  const [updateStatus, setUpdateStatus] = useState<UpdateStatus>({ kind: "idle" });
  const [processes, setProcesses] = useState<ProcessInfo[]>([]);

  useEffect(() => {
    const theme = state?.config.settings.theme ?? "dark";
    const language = state?.config.settings.language ?? "es";
    document.documentElement.dataset.theme = theme;
    document.documentElement.lang = language;
  }, [state?.config.settings.theme, state?.config.settings.language]);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    getState()
      .then(setState)
      .catch((err: unknown) => setError(String(err)));
    appVersion()
      .then(setVersion)
      .catch(() => undefined);
    onState(setState).then((fn) => {
      unlisten = fn;
    });
    if (!isTauri()) {
      void listProcesses().then(setProcesses);
    }
    void checkForAppUpdate(true).then(setUpdateStatus);
    return () => {
      unlisten?.();
    };
  }, [setState]);

  const activeLabel = useMemo(() => {
    if (!state) return "";
    if (state.activeSource === "custom") {
      const rule = state.config.appRules.find((item) => item.id === state.activeRuleId);
      return rule?.label || rule?.executable || t("app.custom");
    }
    const profile = state.config.profiles.find((item) => item.id === state.activeProfileId);
    if (!profile) return t("app.desktopColor");
    return localizedProfileName(profile, t);
  }, [state, t]);

  const persist = async (config: AppConfig) => {
    setState(await saveConfig(config));
  };

  const runUpdateCheck = async (silent: boolean) => {
    setUpdateStatus({ kind: "checking" });
    setUpdateStatus(await checkForAppUpdate(silent));
  };

  const installUpdate = async () => {
    if (updateStatus.kind !== "available") return;
    const { update, version: nextVersion } = updateStatus;
    setUpdateStatus({ kind: "downloading", version: nextVersion, progress: 0 });
    try {
      await installAppUpdate(update, (progress) => {
        setUpdateStatus({ kind: "downloading", version: nextVersion, progress });
      });
      setUpdateStatus({ kind: "installing", version: nextVersion });
    } catch {
      setUpdateStatus({ kind: "error", silent: false, code: "updates.installFailed" });
    }
  };

  if (!state) {
    return (
      <div className="grid h-screen place-items-center bg-black text-[15px] text-white/70">
        {error ?? t("app.starting")}
      </div>
    );
  }

  const titles: Record<View, { title: "perApp.title" | "profiles.title" | "hotkeys.title" | "settings.title"; subtitle: "perApp.subtitle" | "profiles.subtitle" | "hotkeys.subtitle" | "settings.subtitle" }> = {
    perApp: { title: "perApp.title", subtitle: "perApp.subtitle" },
    profiles: { title: "profiles.title", subtitle: "profiles.subtitle" },
    keys: { title: "hotkeys.title", subtitle: "hotkeys.subtitle" },
    settings: { title: "settings.title", subtitle: "settings.subtitle" },
  };

  const nav: { id: View; label: "nav.perApp" | "nav.profiles" | "nav.hotkeys" | "nav.settings" }[] = [
    { id: "perApp", label: "nav.perApp" },
    { id: "profiles", label: "nav.profiles" },
    { id: "keys", label: "nav.hotkeys" },
    { id: "settings", label: "nav.settings" },
  ];

  return (
    <div data-theme={state.config.settings.theme} className="flex h-screen bg-[var(--bg)] text-[var(--label)]">
      <aside className="ios-sidebar flex w-[232px] shrink-0 flex-col px-3 py-4">
        <div className="px-3 pb-5">
          <div className="text-[20px] font-semibold tracking-[-0.03em]">{t("app.name")}</div>
          <div className="text-[12px] text-[var(--secondary)]">{t("app.version", { version })}</div>
        </div>
        <nav className="space-y-1">
          {nav.map((item) => (
            <button
              key={item.id}
              type="button"
              className={`ios-nav-item ${view === item.id ? "is-active" : ""}`}
              onClick={() => setView(item.id)}
            >
              <NavIcon id={item.id} />
              {t(item.label)}
            </button>
          ))}
        </nav>
        <div className="mt-auto space-y-3 px-2 pt-4">
          <div className="rounded-2xl bg-[var(--fill)] px-3 py-3 text-[12px]">
            <div className="text-[var(--secondary)]">{t("app.active")}</div>
            <div className="mt-0.5 truncate text-[14px] font-semibold">{activeLabel}</div>
            <div className="mt-1 text-[var(--secondary)]">
              {state.autoSwitch ? t("app.autoOn") : t("app.autoOff")}
            </div>
          </div>
          <button type="button" className="ios-pill secondary w-full" onClick={() => void resetDefault().then(setState)}>
            {t("app.desktopColor")}
          </button>
          <button type="button" className="ios-pill danger w-full" onClick={() => void quitApp()}>
            {t("app.quit")}
          </button>
        </div>
      </aside>

      <main className="flex min-w-0 flex-1 flex-col">
        <header className="flex items-start justify-between gap-4 px-8 pb-2 pt-6">
          <div className="min-w-0">
            <h1 className="ios-large-title">{t(titles[view].title)}</h1>
            <p className="ios-subtitle">{t(titles[view].subtitle)}</p>
          </div>
          <div className="flex shrink-0 flex-col items-end gap-2">
            <div className="w-[210px]">
              <Segmented<AppLanguage>
                ariaLabel={t("settings.language")}
                value={state.config.settings.language}
                onChange={(language) =>
                  void persist({ ...state.config, settings: { ...state.config.settings, language } })
                }
                options={[
                  { id: "es", label: t("settings.spanish") },
                  { id: "en", label: t("settings.english") },
                ]}
              />
            </div>
            <div className="ios-status">
              <span className="h-2 w-2 rounded-full bg-[#34C759]" />
              <span>
                {t("app.foreground")}: {state.foreground?.name ?? t("app.waiting")}
              </span>
            </div>
          </div>
        </header>
        {!isTauri() && (
          <div className="mx-8 mt-3 flex flex-wrap items-center justify-between gap-x-4 gap-y-2 rounded-2xl bg-[var(--fill)] px-4 py-2 text-[12px] leading-5 text-[var(--secondary)]">
            <p className="min-w-[280px] flex-1">{t("app.previewBanner")}</p>
            <label className="flex shrink-0 items-center gap-2 whitespace-nowrap">
              <span>{t("app.simulate")}</span>
              <select
                className="ios-field w-52 py-1"
                value={state.foreground?.name ?? ""}
                onChange={(event) => {
                  const process = processes.find((item) => item.name === event.target.value);
                  if (!process) return;
                  void setPreviewForeground({
                    pid: process.pid,
                    name: process.name,
                    path: process.path,
                  }).then(setState);
                }}
              >
                {processes.map((process) => (
                  <option key={process.pid} value={process.name}>
                    {process.title || process.name}
                  </option>
                ))}
              </select>
            </label>
          </div>
        )}
        {state.lastError && (
          <p className="mx-8 mt-3 truncate text-[12px] text-[var(--orange)]">{state.lastError}</p>
        )}
        <UpdateBanner
          status={updateStatus}
          onInstall={() => void installUpdate()}
          onDismiss={() => setUpdateStatus({ kind: "idle" })}
        />
        <div className="ios-scroll min-h-0 flex-1 px-8 py-4">
          {view === "perApp" && (
            <PerAppView
              state={state}
              onSaveRules={(appRules) => persist({ ...state.config, appRules })}
              onToggleAuto={async (enabled) => setState(await setAutoSwitch(enabled))}
              onPreview={async (adjustments: ColorAdjustments) => {
                await previewAdjustments(adjustments);
              }}
              onEndPreview={async () => {
                setState(await endPreview());
              }}
            />
          )}
          {view === "profiles" && (
            <ProfilesView
              state={state}
              onSave={(profiles) => persist({ ...state.config, profiles })}
              onApply={async (profileId) => setState(await applyProfile(profileId))}
              onPreview={async (adjustments) => {
                await previewAdjustments(adjustments);
              }}
              onEndPreview={async () => setState(await endPreview())}
            />
          )}
          {view === "keys" && (
            <KeybindingsView
              state={state}
              onSave={(hotkeys) => persist({ ...state.config, hotkeys })}
            />
          )}
          {view === "settings" && (
            <SettingsView
              state={state}
              version={version}
              updateStatus={updateStatus}
              onSaveSettings={(settings) => persist({ ...state.config, settings })}
              onCheckUpdates={() => runUpdateCheck(false)}
            />
          )}
        </div>
      </main>
    </div>
  );
}

function NavIcon({ id }: { id: View }) {
  const common = {
    width: 18,
    height: 18,
    viewBox: "0 0 24 24",
    fill: "none",
    stroke: "currentColor",
    strokeWidth: 1.8,
    strokeLinecap: "round" as const,
    strokeLinejoin: "round" as const,
    "aria-hidden": true,
  };
  if (id === "perApp") {
    return (
      <svg {...common}>
        <rect x="3" y="3" width="7" height="7" rx="2" />
        <rect x="14" y="3" width="7" height="7" rx="2" />
        <rect x="3" y="14" width="7" height="7" rx="2" />
        <rect x="14" y="14" width="7" height="7" rx="2" />
      </svg>
    );
  }
  if (id === "profiles") {
    return (
      <svg {...common}>
        <circle cx="12" cy="12" r="8" />
        <path d="M12 8v4l2.5 1.5" />
      </svg>
    );
  }
  if (id === "keys") {
    return (
      <svg {...common}>
        <rect x="3" y="6" width="18" height="12" rx="2" />
        <path d="M7 10h.01M12 10h.01M17 10h.01M8 14h8" />
      </svg>
    );
  }
  return (
    <svg {...common}>
      <circle cx="12" cy="12" r="3" />
      <path d="M12 3v2M12 19v2M3 12h2M19 12h2M5.6 5.6l1.4 1.4M17 17l1.4 1.4M18.4 5.6 17 7M7 17l-1.4 1.4" />
    </svg>
  );
}

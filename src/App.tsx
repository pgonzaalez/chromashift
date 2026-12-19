import { useEffect, useMemo, useRef, useState } from "react";
import {
  appVersion,
  confirmColor,
  getState,
  isTauri,
  listProcesses,
  onState,
  quitApp,
  resetDefault,
  saveConfig,
  setAutoSwitch,
  setPreviewForeground,
} from "./api";
import ColorStudio from "./components/ColorStudio";
import KeybindingsView from "./components/KeybindingsView";
import PendingBar from "./components/PendingBar";
import PerAppView from "./components/PerAppView";
import ProfilesView from "./components/ProfilesView";
import SettingsView from "./components/SettingsView";
import { Segmented } from "./components/IosControls";
import { ambientAura } from "./colorPreview";
import {
  cloneAdjustments,
  hasPendingChanges,
  resolveDisplayId,
} from "./draft";
import { I18nProvider, useI18n } from "./i18n/context";
import { localizedProfileName } from "./profiles";
import type { AppConfig, AppLanguage, ColorAdjustments, ProcessInfo, RuntimeState } from "./types";
import { checkForAppUpdate, type UpdateStatus } from "./updates";

type View = "color" | "perApp" | "profiles" | "keys" | "settings";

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
  const [view, setView] = useState<View>("color");
  const [error, setError] = useState<string | null>(null);
  const [version, setVersion] = useState("0.3.0");
  const [updateStatus, setUpdateStatus] = useState<UpdateStatus>({ kind: "idle" });
  const [processes, setProcesses] = useState<ProcessInfo[]>([]);
  const [draftAdjustments, setDraftAdjustments] = useState<ColorAdjustments | null>(null);
  const [draftDisplayId, setDraftDisplayId] = useState<string>("");
  const lastApplied = useRef<{ adjustments: ColorAdjustments; displayId: string } | null>(null);

  useEffect(() => {
    const theme = state?.config.settings.theme ?? "dark";
    const language = state?.config.settings.language ?? "es";
    document.documentElement.dataset.theme = theme;
    document.documentElement.lang = language;
  }, [state?.config.settings.theme, state?.config.settings.language]);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    getState()
      .then((next) => {
        setState(next);
        lastApplied.current = {
          adjustments: cloneAdjustments(next.appliedAdjustments),
          displayId: next.appliedDisplayId,
        };
        setDraftAdjustments(cloneAdjustments(next.appliedAdjustments));
        setDraftDisplayId(resolveDisplayId(next.backend.displays, next.appliedDisplayId));
      })
      .catch((err: unknown) => setError(String(err)));
    appVersion()
      .then(setVersion)
      .catch(() => undefined);
    onState((next) => {
      setState(next);
    }).then((fn) => {
      unlisten = fn;
    });
    if (!isTauri()) {
      void listProcesses().then(setProcesses);
    }
    const timer = window.setTimeout(() => {
      void appVersion()
        .then((current) => checkForAppUpdate(current))
        .then(setUpdateStatus)
        .catch(() => undefined);
    }, 1200);
    return () => {
      unlisten?.();
      window.clearTimeout(timer);
    };
  }, [setState]);

  useEffect(() => {
    if (!state || !draftAdjustments) return;
    const previous = lastApplied.current;
    const appliedChanged =
      !previous ||
      previous.displayId !== state.appliedDisplayId ||
      JSON.stringify(previous.adjustments) !== JSON.stringify(state.appliedAdjustments);
    if (!appliedChanged) return;
    const draftWasClean =
      !previous ||
      !hasPendingChanges(
        draftAdjustments,
        previous.adjustments,
        draftDisplayId,
        previous.displayId,
      );
    lastApplied.current = {
      adjustments: cloneAdjustments(state.appliedAdjustments),
      displayId: state.appliedDisplayId,
    };
    if (draftWasClean) {
      setDraftAdjustments(cloneAdjustments(state.appliedAdjustments));
      setDraftDisplayId(resolveDisplayId(state.backend.displays, state.appliedDisplayId));
    }
  }, [state, draftAdjustments, draftDisplayId]);

  const appliedAdjustments = state?.appliedAdjustments;
  const appliedDisplayId = state?.appliedDisplayId;
  const pending = Boolean(
    state &&
      draftAdjustments &&
      appliedAdjustments &&
      hasPendingChanges(
        draftAdjustments,
        appliedAdjustments,
        draftDisplayId,
        appliedDisplayId ?? "",
      ),
  );

  useEffect(() => {
    if (!draftAdjustments || !state) return;
    const aura = ambientAura(draftAdjustments, state.config.settings.theme);
    document.documentElement.style.setProperty("--aura-a", aura.a);
    document.documentElement.style.setProperty("--aura-b", aura.b);
    document.documentElement.style.setProperty("--aura-c", aura.c);
  }, [draftAdjustments, state]);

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

  const runUpdateCheck = async () => {
    setUpdateStatus({ kind: "checking" });
    setUpdateStatus(await checkForAppUpdate(version));
  };

  const confirmDraft = async () => {
    if (!draftAdjustments) return;
    const next = await confirmColor(draftAdjustments, draftDisplayId);
    setState(next);
    setDraftAdjustments(cloneAdjustments(next.appliedAdjustments));
    setDraftDisplayId(resolveDisplayId(next.backend.displays, next.appliedDisplayId));
  };

  const discardDraft = () => {
    if (!state) return;
    setDraftAdjustments(cloneAdjustments(state.appliedAdjustments));
    setDraftDisplayId(resolveDisplayId(state.backend.displays, state.appliedDisplayId));
  };

  if (!state || !draftAdjustments) {
    return (
      <div className="grid h-screen place-items-center bg-black text-[15px] text-white/70">
        {error ?? t("app.starting")}
      </div>
    );
  }

  const titles: Record<
    View,
    {
      title: "color.title" | "perApp.title" | "profiles.title" | "hotkeys.title" | "settings.title";
      subtitle:
        | "color.subtitle"
        | "perApp.subtitle"
        | "profiles.subtitle"
        | "hotkeys.subtitle"
        | "settings.subtitle";
    }
  > = {
    color: { title: "color.title", subtitle: "color.subtitle" },
    perApp: { title: "perApp.title", subtitle: "perApp.subtitle" },
    profiles: { title: "profiles.title", subtitle: "profiles.subtitle" },
    keys: { title: "hotkeys.title", subtitle: "hotkeys.subtitle" },
    settings: { title: "settings.title", subtitle: "settings.subtitle" },
  };

  const nav: {
    id: View;
    label: "nav.color" | "nav.perApp" | "nav.profiles" | "nav.hotkeys" | "nav.settings";
  }[] = [
    { id: "color", label: "nav.color" },
    { id: "perApp", label: "nav.perApp" },
    { id: "profiles", label: "nav.profiles" },
    { id: "keys", label: "nav.hotkeys" },
    { id: "settings", label: "nav.settings" },
  ];

  const selectedDisplay =
    state.backend.displays.find((display) => display.id === draftDisplayId) ??
    state.backend.displays[0];
  const selectedIndex = Math.max(
    1,
    state.backend.displays.findIndex((display) => display.id === selectedDisplay?.id) + 1,
  );

  return (
    <div data-theme={state.config.settings.theme} className="app-shell flex h-screen text-[var(--label)]">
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
              {item.id === "settings" && updateStatus.kind === "available" && (
                <span className="update-dot" aria-label={t("updates.availableBadge")} />
              )}
            </button>
          ))}
        </nav>
        <div className="mt-auto space-y-3 px-2 pt-4">
          <div className="glass-card px-3 py-3 text-[12px]">
            <div className="text-[var(--secondary)]">{t("app.active")}</div>
            <div className="mt-0.5 truncate text-[14px] font-semibold">{activeLabel}</div>
            <div className="mt-1 text-[var(--secondary)]">
              {state.autoSwitch ? t("app.autoOn") : t("app.autoOff")}
            </div>
          </div>
          <button
            type="button"
            className="ios-pill secondary w-full"
            onClick={() =>
              void resetDefault().then((next) => {
                setState(next);
                setDraftAdjustments(cloneAdjustments(next.appliedAdjustments));
                setDraftDisplayId(resolveDisplayId(next.backend.displays, next.appliedDisplayId));
              })
            }
          >
            {t("app.desktopColor")}
          </button>
          <button type="button" className="ios-pill danger w-full" onClick={() => void quitApp()}>
            {t("app.quit")}
          </button>
        </div>
      </aside>

      <main className="relative flex min-w-0 flex-1 flex-col">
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
        <div className={`ios-scroll min-h-0 flex-1 px-8 py-4 ${pending ? "pb-28" : ""}`}>
          {view === "color" && (
            <ColorStudio
              state={state}
              draftAdjustments={draftAdjustments}
              draftDisplayId={draftDisplayId}
              onDraftAdjustments={setDraftAdjustments}
              onDraftDisplay={setDraftDisplayId}
            />
          )}
          {view === "perApp" && (
            <PerAppView
              state={state}
              onSaveRules={(appRules) => persist({ ...state.config, appRules })}
              onToggleAuto={async (enabled) => setState(await setAutoSwitch(enabled))}
            />
          )}
          {view === "profiles" && (
            <ProfilesView
              state={state}
              onSave={(profiles) => persist({ ...state.config, profiles })}
              onApply={async (profileId) => {
                const profile = state.config.profiles.find((item) => item.id === profileId);
                if (!profile) return;
                setDraftAdjustments({
                  brightness: profile.brightness,
                  contrast: profile.contrast,
                  gamma: profile.gamma,
                  gammaR: profile.gammaR,
                  gammaG: profile.gammaG,
                  gammaB: profile.gammaB,
                  perChannelGamma: profile.perChannelGamma,
                  temperature: profile.temperature,
                  vibrance: profile.vibrance,
                });
                setView("color");
              }}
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
              onCheckUpdates={() => runUpdateCheck()}
            />
          )}
        </div>
        {pending && (
          <PendingBar
            display={selectedDisplay}
            displayIndex={selectedIndex}
            onConfirm={() => void confirmDraft()}
            onDiscard={discardDraft}
          />
        )}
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
  if (id === "color") {
    return (
      <svg {...common}>
        <circle cx="12" cy="12" r="8" />
        <path d="M12 4a8 8 0 0 1 0 16" />
        <circle cx="12" cy="12" r="2.4" />
      </svg>
    );
  }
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

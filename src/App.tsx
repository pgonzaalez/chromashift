import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  appVersion,
  confirmColor,
  getState,
  isTauri,
  listProcesses,
  onState,
  quitApp,
  resetAllDisplays,
  resetDefault,
  revertDisplay,
  saveConfig,
  setAutoSwitch,
  setBypass,
  setPreviewForeground,
} from "./api";
import ColorStudio from "./components/ColorStudio";
import KeybindingsView from "./components/KeybindingsView";
import PendingBar from "./components/PendingBar";
import PerAppView from "./components/PerAppView";
import ProfilesView from "./components/ProfilesView";
import SafetyModal from "./components/SafetyModal";
import ScheduleView from "./components/ScheduleView";
import SettingsView from "./components/SettingsView";
import ToastHost, { type Toast } from "./components/ToastHost";
import { Segmented } from "./components/IosControls";
import { ambientAura } from "./colorPreview";
import { adjustmentsFromProfile } from "./customProfiles";
import {
  cloneAdjustments,
  hasPendingChanges,
  resolveDisplayId,
} from "./draft";
import { I18nProvider, useI18n } from "./i18n/context";
import { localizedProfileName } from "./profiles";
import { isExtremeAdjustments, SAFETY_COUNTDOWN_SECONDS } from "./safety";
import type { AppConfig, AppLanguage, ColorAdjustments, ProcessInfo, RuntimeState } from "./types";
import { DEFAULT_ADJUSTMENTS } from "./types";
import { checkForAppUpdate, type UpdateStatus } from "./updates";

type View = "color" | "perApp" | "profiles" | "schedule" | "keys" | "settings";

type HistoryEntry = {
  adjustments: ColorAdjustments;
  displayId: string;
};

type SafetySession = {
  displayId: string;
  previousAdjustments: ColorAdjustments;
  previousProfileId: string;
  secondsLeft: number;
};

export default function App() {
  const [state, setState] = useState<RuntimeState | null>(null);
  const language = state?.config.settings.language ?? "es";
  return (
    <I18nProvider language={language}>
      <AppShell state={state} setState={setState} />
    </I18nProvider>
  );
}

function assignmentFor(state: RuntimeState, displayId: string) {
  return state.config.monitorAssignments.find((item) => item.displayId === displayId);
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
  const [version, setVersion] = useState("0.4.0");
  const [updateStatus, setUpdateStatus] = useState<UpdateStatus>({ kind: "idle" });
  const [processes, setProcesses] = useState<ProcessInfo[]>([]);
  const [draftAdjustments, setDraftAdjustments] = useState<ColorAdjustments | null>(null);
  const [draftDisplayId, setDraftDisplayId] = useState<string>("");
  const [past, setPast] = useState<HistoryEntry[]>([]);
  const [future, setFuture] = useState<HistoryEntry[]>([]);
  const [toasts, setToasts] = useState<Toast[]>([]);
  const [safety, setSafety] = useState<SafetySession | null>(null);
  const lastApplied = useRef<{ adjustments: ColorAdjustments; displayId: string } | null>(null);
  const toastId = useRef(1);
  const draftRef = useRef({ adjustments: draftAdjustments, displayId: draftDisplayId });
  draftRef.current = { adjustments: draftAdjustments, displayId: draftDisplayId };

  const pushToast = useCallback((message: string, tone: "ok" | "error" = "ok") => {
    const id = toastId.current;
    toastId.current += 1;
    setToasts((current) => [...current, { id, message, tone }]);
    window.setTimeout(() => {
      setToasts((current) => current.filter((toast) => toast.id !== id));
    }, 2800);
  }, []);

  const recordHistory = (adjustments: ColorAdjustments, displayId: string) => {
    setPast((current) => [...current.slice(-49), { adjustments: cloneAdjustments(adjustments), displayId }]);
    setFuture([]);
  };

  const setDraftWithHistory = (next: ColorAdjustments) => {
    if (draftAdjustments) recordHistory(draftAdjustments, draftDisplayId);
    setDraftAdjustments(cloneAdjustments(next));
  };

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

  const appliedForDraftDisplay = useMemo(() => {
    if (!state) return DEFAULT_ADJUSTMENTS;
    const assignment = assignmentFor(state, draftDisplayId);
    if (assignment) return assignment.adjustments;
    if (draftDisplayId === state.appliedDisplayId) return state.appliedAdjustments;
    return DEFAULT_ADJUSTMENTS;
  }, [state, draftDisplayId]);

  const pending = Boolean(
    state &&
      draftAdjustments &&
      hasPendingChanges(
        draftAdjustments,
        appliedForDraftDisplay,
        draftDisplayId,
        state.appliedDisplayId ?? "",
      ),
  );

  useEffect(() => {
    if (!draftAdjustments || !state) return;
    const aura = ambientAura(draftAdjustments, state.config.settings.theme);
    document.documentElement.style.setProperty("--aura-a", aura.a);
    document.documentElement.style.setProperty("--aura-b", aura.b);
    document.documentElement.style.setProperty("--aura-c", aura.c);
  }, [draftAdjustments, state]);

  const revertSafety = useCallback(async () => {
    if (!safety) return;
    try {
      const next = await revertDisplay(
        safety.displayId,
        safety.previousAdjustments,
        safety.previousProfileId,
      );
      setState(next);
      setDraftAdjustments(cloneAdjustments(safety.previousAdjustments));
      setDraftDisplayId(resolveDisplayId(next.backend.displays, safety.displayId));
      setSafety(null);
      pushToast(t("toast.reverted"));
    } catch {
      pushToast(t("toast.error"), "error");
    }
  }, [safety, pushToast, setState, t]);

  useEffect(() => {
    if (!safety) return;
    if (safety.secondsLeft <= 0) {
      void revertSafety();
      return;
    }
    const timer = window.setTimeout(() => {
      setSafety((current) =>
        current ? { ...current, secondsLeft: current.secondsLeft - 1 } : current,
      );
    }, 1000);
    return () => window.clearTimeout(timer);
  }, [safety, revertSafety]);

  const confirmDraft = useCallback(async () => {
    if (!draftAdjustments || !state) return;
    const previousAssignment = assignmentFor(state, draftDisplayId);
    const previousAdjustments = cloneAdjustments(
      previousAssignment?.adjustments ??
        (draftDisplayId === state.appliedDisplayId ? state.appliedAdjustments : DEFAULT_ADJUSTMENTS),
    );
    const previousProfileId = previousAssignment?.profileId ?? "";
    try {
      const next = await confirmColor(draftAdjustments, draftDisplayId);
      setState(next);
      setDraftAdjustments(cloneAdjustments(next.appliedAdjustments));
      setDraftDisplayId(resolveDisplayId(next.backend.displays, next.appliedDisplayId));
      const display = next.backend.displays.find((item) => item.id === next.appliedDisplayId);
      pushToast(t("toast.applied", { name: display?.name || t("display.unknown") }));
      if (isExtremeAdjustments(draftAdjustments)) {
        setSafety({
          displayId: next.appliedDisplayId,
          previousAdjustments,
          previousProfileId,
          secondsLeft: SAFETY_COUNTDOWN_SECONDS,
        });
      }
    } catch {
      pushToast(t("toast.error"), "error");
    }
  }, [draftAdjustments, draftDisplayId, pushToast, setState, state, t]);

  const discardDraft = useCallback(() => {
    if (!state) return;
    const appliedId = resolveDisplayId(state.backend.displays, state.appliedDisplayId);
    const assignment = assignmentFor(state, appliedId);
    setDraftAdjustments(cloneAdjustments(assignment?.adjustments ?? state.appliedAdjustments));
    setDraftDisplayId(appliedId);
    pushToast(t("toast.discarded"));
  }, [draftDisplayId, pushToast, state, t]);

  const undo = useCallback(() => {
    setPast((current) => {
      const previous = current[current.length - 1];
      if (!previous || !draftRef.current.adjustments) return current;
      setFuture((items) => [
        {
          adjustments: cloneAdjustments(draftRef.current.adjustments as ColorAdjustments),
          displayId: draftRef.current.displayId,
        },
        ...items,
      ]);
      setDraftAdjustments(cloneAdjustments(previous.adjustments));
      setDraftDisplayId(previous.displayId);
      return current.slice(0, -1);
    });
  }, []);

  const redo = useCallback(() => {
    setFuture((current) => {
      const next = current[0];
      if (!next || !draftRef.current.adjustments) return current;
      setPast((items) => [
        ...items,
        {
          adjustments: cloneAdjustments(draftRef.current.adjustments as ColorAdjustments),
          displayId: draftRef.current.displayId,
        },
      ]);
      setDraftAdjustments(cloneAdjustments(next.adjustments));
      setDraftDisplayId(next.displayId);
      return current.slice(1);
    });
  }, []);

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      const target = event.target as HTMLElement | null;
      const typing =
        target && (target.tagName === "INPUT" || target.tagName === "TEXTAREA" || target.tagName === "SELECT");
      if (safety) return;
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "z" && !event.shiftKey) {
        event.preventDefault();
        undo();
        return;
      }
      if (
        (event.ctrlKey || event.metaKey) &&
        (event.key.toLowerCase() === "y" || (event.key.toLowerCase() === "z" && event.shiftKey))
      ) {
        event.preventDefault();
        redo();
        return;
      }
      if (typing) return;
      if (event.key === "Enter" && pending) {
        event.preventDefault();
        void confirmDraft();
      }
      if (event.key === "Escape" && pending) {
        event.preventDefault();
        discardDraft();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [confirmDraft, discardDraft, pending, redo, safety, undo]);

  const activeLabel = useMemo(() => {
    if (!state) return "";
    if (state.bypass) return t("tray.bypassOn");
    if (state.activeSource === "custom") {
      const rule = state.config.appRules.find((item) => item.id === state.activeRuleId);
      return rule?.label || rule?.executable || t("app.custom");
    }
    if (state.activeSource === "manual") {
      const profile = state.config.profiles.find((item) => item.id === state.activeProfileId);
      return profile ? localizedProfileName(profile, t) : t("app.manual");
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

  const selectDisplay = (id: string) => {
    if (!state || !draftAdjustments) {
      setDraftDisplayId(id);
      return;
    }
    if (!pending) {
      const assignment = assignmentFor(state, id);
      recordHistory(draftAdjustments, draftDisplayId);
      setDraftAdjustments(cloneAdjustments(assignment?.adjustments ?? DEFAULT_ADJUSTMENTS));
    }
    setDraftDisplayId(id);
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
      title:
        | "color.title"
        | "perApp.title"
        | "profiles.title"
        | "schedule.title"
        | "hotkeys.title"
        | "settings.title";
      subtitle:
        | "color.subtitle"
        | "perApp.subtitle"
        | "profiles.subtitle"
        | "schedule.subtitle"
        | "hotkeys.subtitle"
        | "settings.subtitle";
    }
  > = {
    color: { title: "color.title", subtitle: "color.subtitle" },
    perApp: { title: "perApp.title", subtitle: "perApp.subtitle" },
    profiles: { title: "profiles.title", subtitle: "profiles.subtitle" },
    schedule: { title: "schedule.title", subtitle: "schedule.subtitle" },
    keys: { title: "hotkeys.title", subtitle: "hotkeys.subtitle" },
    settings: { title: "settings.title", subtitle: "settings.subtitle" },
  };

  const nav: {
    id: View;
    label:
      | "nav.color"
      | "nav.perApp"
      | "nav.profiles"
      | "schedule.nav"
      | "nav.hotkeys"
      | "nav.settings";
  }[] = [
    { id: "color", label: "nav.color" },
    { id: "perApp", label: "nav.perApp" },
    { id: "profiles", label: "nav.profiles" },
    { id: "schedule", label: "schedule.nav" },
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
            {state.schedulePeriod && (
              <div className="mt-1 text-[var(--secondary)]">
                {state.schedulePeriod === "night" ? t("schedule.periodNight") : t("schedule.periodDay")}
                {state.scheduleNextSwitch
                  ? ` · ${t("schedule.nextSwitch", { time: state.scheduleNextSwitch })}`
                  : ""}
              </div>
            )}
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
          <button
            type="button"
            className="ios-pill secondary w-full"
            onClick={() =>
              void resetAllDisplays().then((next) => {
                setState(next);
                setDraftAdjustments(cloneAdjustments(next.appliedAdjustments));
                pushToast(t("toast.resetAll"));
              })
            }
          >
            {t("app.resetAll")}
          </button>
          <button
            type="button"
            className="ios-pill secondary w-full"
            onClick={() =>
              void setBypass(!state.bypass).then((next) => {
                setState(next);
                pushToast(next.bypass ? t("toast.bypassOn") : t("toast.bypassOff"));
              })
            }
          >
            {state.bypass ? t("app.resume") : t("app.bypass")}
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
              pending={pending}
              canUndo={past.length > 0}
              canRedo={future.length > 0}
              onDraftAdjustments={setDraftWithHistory}
              onDraftDisplay={selectDisplay}
              onUndo={undo}
              onRedo={redo}
              onResetAll={() =>
                void resetAllDisplays().then((next) => {
                  setState(next);
                  setDraftAdjustments(cloneAdjustments(next.appliedAdjustments));
                  pushToast(t("toast.resetAll"));
                })
              }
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
              draftAdjustments={draftAdjustments}
              onSave={(profiles) => persist({ ...state.config, profiles })}
              onApply={async (profileId) => {
                const profile = state.config.profiles.find((item) => item.id === profileId);
                if (!profile) return;
                setDraftWithHistory(adjustmentsFromProfile(profile));
                setView("color");
              }}
              onToast={pushToast}
            />
          )}
          {view === "schedule" && (
            <ScheduleView
              state={state}
              onSave={(schedule) => persist({ ...state.config, schedule })}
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
              onImported={(next) => {
                setState(next);
                setDraftAdjustments(cloneAdjustments(next.appliedAdjustments));
              }}
              onToast={pushToast}
            />
          )}
        </div>
        {pending && !safety && (
          <PendingBar
            display={selectedDisplay}
            displayIndex={selectedIndex}
            onConfirm={() => void confirmDraft()}
            onDiscard={discardDraft}
          />
        )}
        {safety && (
          <SafetyModal
            secondsLeft={safety.secondsLeft}
            onKeep={() => {
              setSafety(null);
              pushToast(t("toast.kept"));
            }}
            onRevert={() => void revertSafety()}
          />
        )}
        <ToastHost toasts={toasts} />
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
  if (id === "schedule") {
    return (
      <svg {...common}>
        <rect x="4" y="5" width="16" height="15" rx="2" />
        <path d="M8 3v4M16 3v4M4 10h16" />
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

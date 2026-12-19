import { useEffect, useMemo, useState } from "react";
import { isTauri, listProcesses } from "../api";
import { useI18n } from "../i18n/context";
import type { MessageKey } from "../i18n/messages";
import { isNeutralAdjustments, localizedProfileName } from "../profiles";
import {
  DEFAULT_ADJUSTMENTS,
  type AppRule,
  type ColorAdjustments,
  type ProcessInfo,
  type RuntimeState,
} from "../types";
import ColorControls, { formatColorValue } from "./ColorControls";
import CurvePreview from "./CurvePreview";
import { IosSwitch, Segmented } from "./IosControls";
import Sheet from "./Sheet";

type Props = {
  state: RuntimeState;
  onSaveRules: (rules: AppRule[]) => Promise<void>;
  onToggleAuto: (enabled: boolean) => Promise<void>;
  onPreview: (adjustments: ColorAdjustments) => Promise<void>;
  onEndPreview: () => Promise<void>;
};

type Draft = AppRule;

export default function PerAppView({
  state,
  onSaveRules,
  onToggleAuto,
  onPreview,
  onEndPreview,
}: Props) {
  const { t } = useI18n();
  const [processes, setProcesses] = useState<ProcessInfo[]>([]);
  const [filter, setFilter] = useState("");
  const [sheet, setSheet] = useState<"add" | "edit" | null>(null);
  const [source, setSource] = useState<"running" | "file">("running");
  const [executable, setExecutable] = useState("");
  const [draft, setDraft] = useState<Draft | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const rules = state.config.appRules;
  const defaultProfileId = state.config.settings.defaultProfileId;

  const refresh = async () => {
    setProcesses(await listProcesses());
  };

  useEffect(() => {
    void refresh();
  }, []);

  const visible = processes.filter((process) => {
    const haystack = `${process.name} ${process.title} ${process.path}`.toLowerCase();
    return haystack.includes(filter.toLowerCase());
  });

  const closeSheet = async () => {
    setSheet(null);
    setDraft(null);
    setNotice(null);
    setExecutable("");
    await onEndPreview();
  };

  const openExisting = (rule: AppRule) => {
    setDraft({ ...rule, adjustments: { ...rule.adjustments } });
    setSheet("edit");
    setNotice(null);
    void onPreview(adjustmentsFor(rule, state));
  };

  const beginDraft = (exe: string, label: string) => {
    const trimmed = exe.trim();
    if (!trimmed) return;
    const existing = rules.find(
      (rule) => rule.executable.toLowerCase() === trimmed.toLowerCase(),
    );
    if (existing) {
      setNotice(t("perApp.duplicate"));
      openExisting(existing);
      return;
    }
    const next: Draft = {
      id: `app-${crypto.randomUUID()}`,
      executable: trimmed,
      label: label.trim() || fileLabel(trimmed),
      enabled: true,
      colorMode: "custom",
      profileId: defaultProfileId,
      adjustments: { ...DEFAULT_ADJUSTMENTS },
    };
    setDraft(next);
    setNotice(null);
    void onPreview(next.adjustments);
  };

  const updateDraft = (patch: Partial<Draft>) => {
    setDraft((current) => {
      if (!current) return current;
      const next = { ...current, ...patch };
      const preview = adjustmentsFor(next, state);
      void onPreview(preview);
      return next;
    });
  };

  const saveDraft = async () => {
    if (!draft || draft.executable.trim() === "") return;
    const nextRule: AppRule = { ...draft, adjustments: { ...draft.adjustments } };
    const exists = rules.some((rule) => rule.id === nextRule.id);
    const next = exists
      ? rules.map((rule) => (rule.id === nextRule.id ? nextRule : rule))
      : [...rules, nextRule];
    await onSaveRules(next);
    setSheet(null);
    setDraft(null);
    setExecutable("");
    await onEndPreview();
  };

  const patchRule = async (id: string, patch: Partial<AppRule>) => {
    await onSaveRules(rules.map((rule) => (rule.id === id ? { ...rule, ...patch } : rule)));
  };

  return (
    <div className="space-y-4">
      {!state.autoSwitch && (
        <section className="ios-card flex items-center justify-between gap-4 px-4 py-3">
          <div>
            <h2 className="text-[15px] font-semibold">{t("perApp.autoOffTitle")}</h2>
            <p className="mt-1 text-[13px] text-[var(--secondary)]">{t("perApp.autoOffBody")}</p>
          </div>
          <button type="button" className="ios-pill shrink-0" onClick={() => void onToggleAuto(true)}>
            {t("perApp.enableAuto")}
          </button>
        </section>
      )}

      <div className="flex items-center justify-between gap-3">
        <p className="text-[13px] text-[var(--secondary)]">{t("perApp.onlyActive")}</p>
        <button
          type="button"
          className="ios-pill"
          onClick={() => {
            setSheet("add");
            setSource("running");
            setDraft(null);
            setExecutable("");
            setNotice(null);
            void refresh();
          }}
        >
          {t("perApp.add")}
        </button>
      </div>

      {rules.length === 0 ? (
        <section className="ios-card px-6 py-10 text-center">
          <div className="mx-auto mb-3 grid h-14 w-14 place-items-center rounded-[18px] bg-[var(--fill)] text-[22px]">
            ◉
          </div>
          <h2 className="text-[17px] font-semibold">{t("perApp.emptyTitle")}</h2>
          <p className="mx-auto mt-2 max-w-md text-[13px] leading-5 text-[var(--secondary)]">
            {t("perApp.emptyBody")}
          </p>
        </section>
      ) : (
        <div className="space-y-3">
          {rules.map((rule) => {
            const active = state.activeRuleId === rule.id && rule.enabled;
            return (
              <article key={rule.id} className="ios-card px-4 py-3">
                <div className="flex items-center gap-3">
                  <button
                    type="button"
                    className="flex min-w-0 flex-1 items-center gap-3 rounded-2xl text-left"
                    onClick={() => openExisting(rule)}
                  >
                    <AppAvatar name={rule.label || rule.executable} />
                    <span className="min-w-0">
                      <span className="flex items-center gap-2">
                        <span className="truncate text-[16px] font-semibold tracking-[-0.02em]">
                          {rule.label || fileLabel(rule.executable)}
                        </span>
                        {active && (
                          <span className="rounded-full bg-[#34C759]/15 px-2 py-0.5 text-[11px] font-semibold text-[#34C759]">
                            {t("profiles.live")}
                          </span>
                        )}
                      </span>
                      <span className="mt-0.5 block truncate font-mono text-[12px] text-[var(--secondary)]">
                        {rule.executable}
                      </span>
                      <span className="mt-1 block text-[12px] text-[var(--tertiary)]">
                        {ruleSummary(rule, state, t)}
                      </span>
                    </span>
                  </button>
                  <IosSwitch
                    checked={rule.enabled}
                    label={rule.enabled ? t("perApp.enabled") : t("perApp.disabled")}
                    onChange={(enabled) => void patchRule(rule.id, { enabled })}
                  />
                </div>
                <div className="mt-2 flex items-center gap-1 pl-[56px]">
                  <button
                    type="button"
                    className="ios-text-button"
                    onClick={() =>
                      void patchRule(rule.id, {
                        colorMode: "custom",
                        adjustments: { ...DEFAULT_ADJUSTMENTS },
                      })
                    }
                  >
                    {t("perApp.reset")}
                  </button>
                  <button
                    type="button"
                    className="ios-text-button danger"
                    onClick={() => void onSaveRules(rules.filter((item) => item.id !== rule.id))}
                  >
                    {t("perApp.delete")}
                  </button>
                </div>
              </article>
            );
          })}
        </div>
      )}

      {sheet && (
        <Sheet
          title={sheet === "add" && !draft ? t("perApp.addTitle") : t("perApp.editTitle")}
          onClose={() => void closeSheet()}
          footer={
            <>
              <button type="button" className="ios-pill secondary" onClick={() => void closeSheet()}>
                {t("perApp.cancel")}
              </button>
              <button
                type="button"
                className="ios-pill"
                disabled={!draft || draft.executable.trim() === ""}
                onClick={() => void saveDraft()}
              >
                {t("perApp.save")}
              </button>
            </>
          }
        >
          {sheet === "add" && !draft && (
            <div className="space-y-4">
              <Segmented
                ariaLabel={t("perApp.addTitle")}
                value={source}
                onChange={setSource}
                options={[
                  { id: "running", label: t("perApp.running") },
                  { id: "file", label: t("perApp.file") },
                ]}
              />
              {source === "running" ? (
                <div>
                  <div className="mb-3 flex gap-2">
                    <input
                      className="ios-field"
                      placeholder={t("perApp.search")}
                      value={filter}
                      onChange={(event) => setFilter(event.target.value)}
                    />
                    <button type="button" className="ios-pill secondary" onClick={() => void refresh()}>
                      {t("perApp.refresh")}
                    </button>
                  </div>
                  <div className="ios-group max-h-64 overflow-auto">
                    {visible.length === 0 && (
                      <p className="px-4 py-6 text-center text-[13px] text-[var(--secondary)]">
                        {t("perApp.noProcesses")}
                      </p>
                    )}
                    {visible.map((process) => (
                      <button
                        key={`${process.pid}-${process.path}`}
                        type="button"
                        className="flex w-full items-center justify-between gap-3 border-b border-[var(--separator)] px-4 py-3 text-left last:border-b-0 hover:bg-[var(--hover)]"
                        onClick={() => beginDraft(process.name, process.title || process.name)}
                      >
                        <span className="min-w-0">
                          <span className="block truncate text-[15px] font-medium">
                            {process.title || process.name}
                          </span>
                          <span className="block truncate font-mono text-[11px] text-[var(--secondary)]">
                            {process.path || process.name}
                          </span>
                        </span>
                        <span className="text-[13px] font-semibold text-[var(--tint)]">
                          {t("perApp.useApp")}
                        </span>
                      </button>
                    ))}
                  </div>
                </div>
              ) : (
                <div className="space-y-3">
                  <input
                    className="ios-field font-mono"
                    placeholder={t("perApp.exePlaceholder")}
                    value={executable}
                    onChange={(event) => setExecutable(event.target.value)}
                  />
                  <div className="flex gap-2">
                    <button
                      type="button"
                      className="ios-pill secondary"
                      onClick={() => {
                        void browseExe().then((path) => {
                          if (path) setExecutable(path);
                        });
                      }}
                    >
                      {t("perApp.browse")}
                    </button>
                    <button
                      type="button"
                      className="ios-pill"
                      disabled={executable.trim() === ""}
                      onClick={() => beginDraft(executable, fileLabel(executable))}
                    >
                      {t("perApp.useApp")}
                    </button>
                  </div>
                </div>
              )}
            </div>
          )}

          {notice && <p className="mb-3 text-[13px] text-[var(--orange)]">{notice}</p>}

          {draft && (
            <RuleEditor
              draft={draft}
              state={state}
              onChange={updateDraft}
              onReset={() =>
                updateDraft({ colorMode: "custom", adjustments: { ...DEFAULT_ADJUSTMENTS } })
              }
            />
          )}
        </Sheet>
      )}
    </div>
  );
}

function RuleEditor({
  draft,
  state,
  onChange,
  onReset,
}: {
  draft: Draft;
  state: RuntimeState;
  onChange: (patch: Partial<Draft>) => void;
  onReset: () => void;
}) {
  const { t } = useI18n();
  const adjustments = adjustmentsFor(draft, state);
  return (
    <div className="space-y-4">
      <div className="ios-card px-4 py-3">
        <p className="text-[12px] font-semibold uppercase tracking-[0.04em] text-[var(--secondary)]">
          {t("perApp.selected")}
        </p>
        <p className="mt-1 text-[16px] font-semibold">{draft.label || fileLabel(draft.executable)}</p>
        <p className="truncate font-mono text-[12px] text-[var(--secondary)]">{draft.executable}</p>
      </div>
      <label className="block space-y-1.5">
        <span className="text-[13px] font-medium text-[var(--secondary)]">{t("perApp.label")}</span>
        <input
          className="ios-field"
          placeholder={t("perApp.labelPlaceholder")}
          value={draft.label}
          onChange={(event) => onChange({ label: event.target.value })}
        />
      </label>
      <Segmented
        ariaLabel={t("perApp.modeLabel")}
        value={draft.colorMode}
        onChange={(colorMode) => onChange({ colorMode })}
        options={[
          { id: "custom", label: t("perApp.custom") },
          { id: "profile", label: t("perApp.profile") },
        ]}
      />
      {draft.colorMode === "profile" ? (
        <div className="ios-group">
          {state.config.profiles.length === 0 && (
            <p className="px-4 py-4 text-[13px] text-[var(--secondary)]">{t("perApp.noProfiles")}</p>
          )}
          {state.config.profiles.map((profile) => {
            const selected = profile.id === draft.profileId;
            return (
              <button
                key={profile.id}
                type="button"
                className="flex w-full items-center justify-between border-b border-[var(--separator)] px-4 py-3 text-left last:border-b-0"
                onClick={() => onChange({ profileId: profile.id, colorMode: "profile" })}
              >
                <span className="text-[15px]">{localizedProfileName(profile, t)}</span>
                <span
                  className={`h-5 w-5 rounded-full border ${selected ? "border-[var(--tint)] bg-[var(--tint)]" : "border-[var(--separator)]"}`}
                />
              </button>
            );
          })}
        </div>
      ) : (
        <div className="ios-card space-y-1 px-4 py-4">
          <ColorControls
            value={draft.adjustments}
            onChange={(patch) => onChange({ adjustments: { ...draft.adjustments, ...patch } })}
          />
          <button type="button" className="ios-text-button" onClick={onReset}>
            {t("color.resetNeutral")}
          </button>
        </div>
      )}
      <CurvePreview adjustments={adjustments} theme={state.config.settings.theme} />
    </div>
  );
}

function adjustmentsFor(rule: AppRule, state: RuntimeState): ColorAdjustments {
  if (rule.colorMode === "custom") return rule.adjustments;
  const profile = state.config.profiles.find((item) => item.id === rule.profileId);
  if (!profile) return rule.adjustments;
  return {
    brightness: profile.brightness,
    contrast: profile.contrast,
    gamma: profile.gamma,
    gammaR: profile.gammaR,
    gammaG: profile.gammaG,
    gammaB: profile.gammaB,
    perChannelGamma: profile.perChannelGamma,
    temperature: profile.temperature,
    vibrance: profile.vibrance,
  };
}

function ruleSummary(
  rule: AppRule,
  state: RuntimeState,
  t: (key: MessageKey, vars?: Record<string, string | number>) => string,
): string {
  if (!rule.enabled) return t("perApp.disabled");
  if (rule.colorMode === "profile") {
    const profile = state.config.profiles.find((item) => item.id === rule.profileId);
    const name = profile ? localizedProfileName(profile, t) : rule.profileId;
    return `${t("perApp.profile")} · ${name}`;
  }
  if (isNeutralAdjustments(rule.adjustments)) {
    return `${t("perApp.custom")} · ${t("perApp.neutral")}`;
  }
  return `${t("perApp.custom")} · ${formatColorValue("ratio", rule.adjustments.brightness)} · ${formatColorValue("kelvin", rule.adjustments.temperature)} · ${formatColorValue("percent", rule.adjustments.vibrance)}`;
}

function AppAvatar({ name }: { name: string }) {
  const letter = (name.trim()[0] || "?").toUpperCase();
  const hue = useMemo(
    () => [...name].reduce((sum, char) => sum + char.charCodeAt(0), 0) % 360,
    [name],
  );
  return (
    <span
      className="grid h-11 w-11 shrink-0 place-items-center rounded-[14px] text-[18px] font-semibold text-white"
      style={{
        background: `linear-gradient(160deg, hsl(${hue} 72% 52%), hsl(${(hue + 32) % 360} 70% 36%))`,
      }}
    >
      {letter}
    </span>
  );
}

function fileLabel(path: string): string {
  const parts = path.split(/[/\\]/);
  return parts[parts.length - 1] || path;
}

async function browseExe(): Promise<string | null> {
  if (!isTauri()) {
    return new Promise((resolve) => {
      const input = document.createElement("input");
      input.type = "file";
      input.accept = ".exe,application/octet-stream";
      input.onchange = () => resolve(input.files?.[0]?.name ?? null);
      input.click();
    });
  }
  const { open } = await import("@tauri-apps/plugin-dialog");
  const selected = await open({
    multiple: false,
    directory: false,
    filters: [{ name: "Executable", extensions: ["exe"] }],
  });
  return typeof selected === "string" ? selected : null;
}

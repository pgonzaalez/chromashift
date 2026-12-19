import { useRef, useState } from "react";
import { exportConfigJson, importConfigJson } from "../api";
import { parseBackup } from "../backup";
import { backendMessageKey, gammaDisplayCount } from "../backendText";
import { displayResolution, displayTitle } from "../draft";
import { useI18n } from "../i18n/context";
import type { MessageKey } from "../i18n/messages";
import { localizedProfileName } from "../profiles";
import type { AppLanguage, AppTheme, RuntimeState } from "../types";
import { openUpdateDownload, type UpdateStatus } from "../updates";
import { IosSwitch, Segmented } from "./IosControls";
import ShortcutsCard from "./ShortcutsCard";

type Props = {
  state: RuntimeState;
  version: string;
  updateStatus: UpdateStatus;
  onSaveSettings: (settings: RuntimeState["config"]["settings"]) => Promise<void>;
  onCheckUpdates: () => Promise<void>;
  onImported: (state: RuntimeState) => void;
  onToast: (message: string, tone?: "ok" | "error") => void;
};

export default function SettingsView({
  state,
  version,
  updateStatus,
  onSaveSettings,
  onCheckUpdates,
  onImported,
  onToast,
}: Props) {
  const { t, language } = useI18n();
  const settings = state.config.settings;
  const [checking, setChecking] = useState(false);
  const fileRef = useRef<HTMLInputElement | null>(null);

  const exportBackupFile = async () => {
    try {
      const json = await exportConfigJson();
      const blob = new Blob([json], { type: "application/json" });
      const url = URL.createObjectURL(blob);
      const link = document.createElement("a");
      link.href = url;
      link.download = "chromashift-backup.json";
      link.click();
      URL.revokeObjectURL(url);
      onToast(t("backup.exported"));
    } catch {
      onToast(t("toast.error"), "error");
    }
  };

  const importBackupFile = async (file: File) => {
    try {
      const raw = await file.text();
      parseBackup(raw);
      const next = await importConfigJson(raw);
      onImported(next);
      onToast(t("backup.imported"));
    } catch {
      onToast(t("backup.invalid"), "error");
    }
  };

  const save = (patch: Partial<typeof settings>) => {
    void onSaveSettings({ ...settings, ...patch });
  };

  return (
    <div className="mx-auto max-w-3xl space-y-4">
      <section className="glass-card">
        <div className="space-y-3 px-4 py-4">
          <div className="flex items-center justify-between gap-4">
            <div>
              <h2 className="text-[15px] font-semibold">{t("settings.language")}</h2>
              <p className="text-[12px] text-[var(--secondary)]">{t("settings.languageHint")}</p>
            </div>
            <div className="w-[220px]">
              <Segmented<AppLanguage>
                ariaLabel={t("settings.language")}
                value={settings.language}
                onChange={(language) => save({ language })}
                options={[
                  { id: "es", label: t("settings.spanish") },
                  { id: "en", label: t("settings.english") },
                ]}
              />
            </div>
          </div>
          <div className="h-px bg-[var(--separator)]" />
          <div className="flex items-center justify-between gap-4">
            <h2 className="text-[15px] font-semibold">{t("settings.appearance")}</h2>
            <div className="w-[220px]">
              <Segmented<AppTheme>
                ariaLabel={t("settings.appearance")}
                value={settings.theme}
                onChange={(theme) => save({ theme })}
                options={[
                  { id: "dark", label: t("settings.dark") },
                  { id: "light", label: t("settings.light") },
                ]}
              />
            </div>
          </div>
        </div>
      </section>

      <section className="glass-card">
        <SettingToggle
          label={t("settings.startTitle")}
          description={t("settings.startBody")}
          checked={settings.startWithWindows}
          onChange={(startWithWindows) => save({ startWithWindows })}
        />
        <SettingToggle
          label={t("settings.trayTitle")}
          description={t("settings.trayBody")}
          checked={settings.minimizeToTray}
          onChange={(minimizeToTray) => save({ minimizeToTray })}
        />
        <SettingToggle
          label={t("settings.restoreTitle")}
          description={t("settings.restoreBody")}
          checked={settings.restoreOnExit}
          onChange={(restoreOnExit) => save({ restoreOnExit })}
        />
        <SettingToggle
          label={t("settings.autoTitle")}
          description={t("settings.autoBody")}
          checked={settings.autoSwitch}
          onChange={(autoSwitch) => save({ autoSwitch })}
        />
        <label className="block space-y-2 px-4 py-4">
          <span className="block text-[15px] font-semibold">{t("settings.defaultTitle")}</span>
          <span className="block text-[12px] text-[var(--secondary)]">{t("settings.defaultBody")}</span>
          <select
            className="ios-field"
            value={settings.defaultProfileId}
            onChange={(event) => save({ defaultProfileId: event.target.value })}
          >
            {state.config.profiles.map((profile) => (
              <option key={profile.id} value={profile.id}>
                {localizedProfileName(profile, t)}
              </option>
            ))}
          </select>
        </label>
      </section>

      <section className="glass-card p-4">
        <h3 className="text-[15px] font-semibold">{t("backup.title")}</h3>
        <p className="mt-1 text-[12px] text-[var(--secondary)]">{t("backup.body")}</p>
        <div className="mt-3 flex flex-wrap gap-2">
          <button type="button" className="ios-pill" onClick={() => void exportBackupFile()}>
            {t("backup.export")}
          </button>
          <button type="button" className="ios-pill secondary" onClick={() => fileRef.current?.click()}>
            {t("backup.import")}
          </button>
          <input
            ref={fileRef}
            type="file"
            accept="application/json,.json"
            className="hidden"
            onChange={(event) => {
              const file = event.target.files?.[0];
              event.target.value = "";
              if (file) void importBackupFile(file);
            }}
          />
        </div>
      </section>

      <ShortcutsCard />

      <section className="glass-card p-4">
        <div className="flex items-center justify-between gap-3">
          <div>
            <h3 className="text-[15px] font-semibold">{t("updates.title")}</h3>
            <p className="text-[12px] text-[var(--secondary)]">
              {t("updates.body", { version })}
            </p>
          </div>
          <button
            type="button"
            className="ios-pill"
            disabled={checking || updateStatus.kind === "checking"}
            onClick={() => {
              setChecking(true);
              void onCheckUpdates().finally(() => setChecking(false));
            }}
          >
            {checking || updateStatus.kind === "checking" ? t("updates.checking") : t("updates.check")}
          </button>
        </div>
        {updateStatus.kind === "available" && (
          <div className="update-card mt-4">
            <div className="text-[16px] font-semibold">
              {t("updates.availableTitle", {
                current: updateStatus.currentVersion,
                version: updateStatus.version,
              })}
            </div>
            {updateStatus.releaseDate && (
              <p className="mt-1 text-[12px] text-[var(--secondary)]">
                {t("updates.releaseDate", {
                  date: new Date(updateStatus.releaseDate).toLocaleString(language),
                })}
              </p>
            )}
            <p className="mt-2 text-[13px] leading-5 text-[var(--secondary)]">
              {updateStatus.notes || t("updates.notesFallback")}
            </p>
            <button
              type="button"
              className="ios-pill mt-3"
              onClick={() => void openUpdateDownload(updateStatus.downloadUrl)}
            >
              {t("updates.download")}
            </button>
          </div>
        )}
        {updateStatus.kind === "current" && (
          <p className="mt-3 text-[14px]">
            {t("updates.upToDate", { version: updateStatus.version })}
            <span className="mt-1 block text-[12px] text-[var(--secondary)]">
              {t("updates.lastChecked", {
                time: new Date(updateStatus.checkedAt).toLocaleString(language),
              })}
            </span>
          </p>
        )}
        {updateStatus.kind === "unavailable" && (
          <p className="mt-3 text-[13px] text-[var(--secondary)]">{t("updates.unavailable")}</p>
        )}
      </section>

      <section className="glass-card p-4">
        <h3 className="mb-3 text-[15px] font-semibold">{t("backend.title")}</h3>
        <div className="ios-group">
          <StatusRow
            label={t("backend.platform")}
            ok={state.backend.platform === "windows"}
            detail={state.backend.platform === "windows" ? t("backend.windows") : state.backend.platform}
          />
          <StatusRow
            label={t("backend.gamma")}
            ok={state.backend.gammaAvailable}
            detail={localizeDetail(state.backend.gammaDetail, t)}
          />
          {state.backend.gpuBackends.map((backend) => (
            <StatusRow
              key={backend.vendor}
              label={`${backend.vendor} (${backend.library})`}
              ok={backend.available}
              detail={localizeDetail(backend.detail, t)}
            />
          ))}
        </div>
        <h4 className="mb-2 mt-4 text-[12px] font-semibold uppercase tracking-[0.04em] text-[var(--secondary)]">
          {t("backend.displays")}
        </h4>
        <ul className="space-y-1 text-[14px]">
          {state.backend.displays.map((display, index) => (
            <li key={display.id}>
              {displayTitle(display, index + 1, language)} · {displayResolution(display)}
              {display.primary || display.isPrimary ? ` · ${t("backend.primary")}` : ""}
              {display.id === state.appliedDisplayId ? ` · ${t("display.active")}` : ""}
            </li>
          ))}
        </ul>
      </section>
    </div>
  );
}

function SettingToggle({
  label,
  description,
  checked,
  onChange,
}: {
  label: string;
  description: string;
  checked: boolean;
  onChange: (value: boolean) => void;
}) {
  return (
    <div className="flex items-center justify-between gap-4 border-b border-[var(--separator)] px-4 py-3 last:border-b-0">
      <span>
        <span className="block text-[15px] font-medium">{label}</span>
        <span className="block text-[12px] text-[var(--secondary)]">{description}</span>
      </span>
      <IosSwitch checked={checked} label={label} onChange={onChange} />
    </div>
  );
}

function StatusRow({ label, ok, detail }: { label: string; ok: boolean; detail: string }) {
  const { t } = useI18n();
  return (
    <div className="border-b border-[var(--separator)] px-4 py-3 last:border-b-0">
      <div className="flex items-center justify-between gap-3">
        <span className="text-[14px]">{label}</span>
        <span className={`text-[12px] font-semibold ${ok ? "text-[#34C759]" : "text-[var(--orange)]"}`}>
          {ok ? t("backend.ready") : t("backend.unavailable")}
        </span>
      </div>
      <p className="mt-1 text-[12px] text-[var(--secondary)]">{detail}</p>
    </div>
  );
}

function localizeDetail(
  detail: string,
  t: (key: MessageKey, vars?: Record<string, string | number>) => string,
): string {
  const key = backendMessageKey(detail);
  if (key) return t(key);
  const count = gammaDisplayCount(detail);
  if (count) return t("backend.gammaTarget", { target: count });
  return detail;
}

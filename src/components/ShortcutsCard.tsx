import { useI18n } from "../i18n/context";

export default function ShortcutsCard() {
  const { t } = useI18n();
  const rows = [
    { keys: "Ctrl+Z", label: t("shortcuts.undo") },
    { keys: "Ctrl+Y", label: t("shortcuts.redo") },
    { keys: "Enter", label: t("shortcuts.confirm") },
    { keys: "Esc", label: t("shortcuts.discard") },
  ];
  return (
    <section className="glass-card p-4">
      <h3 className="text-[15px] font-semibold">{t("shortcuts.title")}</h3>
      <p className="mt-1 text-[12px] text-[var(--secondary)]">{t("shortcuts.hint")}</p>
      <ul className="mt-3 space-y-2">
        {rows.map((row) => (
          <li key={row.keys} className="flex items-center justify-between gap-3 text-[14px]">
            <span>{row.label}</span>
            <kbd className="shortcut-kbd">{row.keys}</kbd>
          </li>
        ))}
      </ul>
    </section>
  );
}

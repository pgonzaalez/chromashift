import { useEffect, type ReactNode } from "react";

type Props = {
  title: string;
  onClose: () => void;
  children: ReactNode;
  footer?: ReactNode;
};

export default function Sheet({ title, onClose, children, footer }: Props) {
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") onClose();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);

  return (
    <div className="ios-backdrop" onMouseDown={onClose}>
      <div
        role="dialog"
        aria-modal="true"
        aria-label={title}
        className="ios-sheet"
        onMouseDown={(event) => event.stopPropagation()}
      >
        <div className="ios-sheet-grabber" />
        <div className="flex items-center justify-between gap-3 px-5 pb-3">
          <h2 className="text-[20px] font-semibold tracking-[-0.02em]">{title}</h2>
        </div>
        <div className="ios-scroll px-5 pb-4">{children}</div>
        {footer && (
          <div className="flex items-center justify-end gap-2 border-t border-[var(--separator)] px-5 py-3">
            {footer}
          </div>
        )}
      </div>
    </div>
  );
}

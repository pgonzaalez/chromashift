export type Toast = {
  id: number;
  message: string;
  tone: "ok" | "error";
};

type Props = {
  toasts: Toast[];
};

export default function ToastHost({ toasts }: Props) {
  if (toasts.length === 0) return null;
  return (
    <div className="toast-host" aria-live="polite">
      {toasts.map((toast) => (
        <div key={toast.id} className={`toast ${toast.tone === "error" ? "is-error" : ""}`}>
          {toast.message}
        </div>
      ))}
    </div>
  );
}

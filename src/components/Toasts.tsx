import { CircleAlert, CircleCheck, X } from "lucide-react";
import { useToasts } from "../lib/library";

export default function Toasts() {
  const { toasts, dismiss } = useToasts();
  return (
    <div className="toasts" role="status" aria-live="polite">
      {toasts.map((t) => (
        <div key={t.id} className={`toast ${t.kind}`}>
          {t.kind === "ok" ? <CircleCheck size={18} /> : <CircleAlert size={18} />}
          <span className="grow">{t.text}</span>
          <button className="icon-btn" aria-label="Dismiss" onClick={() => dismiss(t.id)}><X size={15} /></button>
        </div>
      ))}
    </div>
  );
}

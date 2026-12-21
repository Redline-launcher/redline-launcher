import { AnimatePresence, motion } from "framer-motion";
import { CheckCircle2, Info, X, XCircle } from "lucide-react";
import { useEffect } from "react";
import { useStore } from "../lib/store";
import type { Toast } from "../lib/types";

const AUTO_DISMISS_MS = 4000;

const STYLES: Record<
  Toast["kind"],
  { border: string; bar: string; icon: JSX.Element; iconColor: string; label: string }
> = {
  info: {
    border: "border-line",
    bar: "bg-amber",
    icon: <Info size={14} />,
    iconColor: "text-amber",
    label: "INFO",
  },
  success: {
    border: "border-signal/25",
    bar: "bg-signal",
    icon: <CheckCircle2 size={14} />,
    iconColor: "text-signal",
    label: "OK",
  },
  error: {
    border: "border-[#4a1f22]",
    bar: "bg-danger",
    icon: <XCircle size={14} />,
    iconColor: "text-danger",
    label: "ERROR",
  },
};

function ToastItem({ toast }: { toast: Toast }) {
  const dismissToast = useStore((s) => s.dismissToast);
  const style = STYLES[toast.kind];

  useEffect(() => {
    const timer = window.setTimeout(() => dismissToast(toast.id), AUTO_DISMISS_MS);
    return () => window.clearTimeout(timer);
  }, [toast.id, dismissToast]);

  return (
    <motion.div
      layout
      initial={{ opacity: 0, y: 12 }}
      animate={{ opacity: 1, y: 0 }}
      exit={{ opacity: 0, x: 20 }}
      transition={{ duration: 0.16 }}
      role="status"
      className={`pointer-events-auto flex w-80 items-stretch overflow-hidden rounded-[3px] border bg-panel shadow-2xl shadow-black/60 ${style.border}`}
    >
      <span className={`w-0.5 shrink-0 ${style.bar}`} />
      <div className="flex min-w-0 flex-1 items-start gap-2.5 px-3 py-2.5">
        <span className={`mt-0.5 shrink-0 ${style.iconColor}`}>{style.icon}</span>
        <div className="min-w-0 flex-1">
          <div className="font-mono text-[8.5px] uppercase tracking-[0.16em] text-dim">
            {style.label}
          </div>
          <p className="mt-0.5 break-words text-[12.5px] leading-snug text-ink">
            {toast.message}
          </p>
        </div>
        <button
          type="button"
          aria-label="Dismiss notification"
          onClick={() => dismissToast(toast.id)}
          className="shrink-0 rounded-[2px] p-0.5 text-dim transition hover:bg-panel-2 hover:text-ink"
        >
          <X size={13} />
        </button>
      </div>
    </motion.div>
  );
}

export default function Toasts() {
  const toasts = useStore((s) => s.toasts);
  return (
    <div className="pointer-events-none fixed bottom-5 right-5 z-[100] flex flex-col items-end gap-2">
      <AnimatePresence initial={false}>
        {toasts.map((toast) => (
          <ToastItem key={toast.id} toast={toast} />
        ))}
      </AnimatePresence>
    </div>
  );
}

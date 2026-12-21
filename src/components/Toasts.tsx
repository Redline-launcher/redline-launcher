import { AnimatePresence, motion } from "framer-motion";
import { CheckCircle2, Info, X, XCircle } from "lucide-react";
import { useEffect } from "react";
import { useStore } from "../lib/store";
import type { Toast } from "../lib/types";

const AUTO_DISMISS_MS = 4000;

const STYLES: Record<
  Toast["kind"],
  { border: string; icon: JSX.Element; iconColor: string }
> = {
  info: {
    border: "border-white/10",
    icon: <Info size={16} />,
    iconColor: "text-[#67e8f9]",
  },
  success: {
    border: "border-emerald-400/25",
    icon: <CheckCircle2 size={16} />,
    iconColor: "text-emerald-400",
  },
  error: {
    border: "border-red-400/30",
    icon: <XCircle size={16} />,
    iconColor: "text-red-400",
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
      initial={{ opacity: 0, y: 16, scale: 0.96 }}
      animate={{ opacity: 1, y: 0, scale: 1 }}
      exit={{ opacity: 0, x: 24, scale: 0.96 }}
      transition={{ type: "spring", stiffness: 420, damping: 32 }}
      role="status"
      className={`glass pointer-events-auto flex w-80 items-start gap-3 border px-3.5 py-3 shadow-2xl shadow-black/50 ${style.border}`}
    >
      <span className={`mt-0.5 shrink-0 ${style.iconColor}`}>{style.icon}</span>
      <p className="min-w-0 flex-1 break-words text-sm leading-snug text-white/90">
        {toast.message}
      </p>
      <button
        type="button"
        aria-label="Dismiss notification"
        onClick={() => dismissToast(toast.id)}
        className="shrink-0 rounded-md p-0.5 text-white/40 transition hover:bg-white/10 hover:text-white"
      >
        <X size={14} />
      </button>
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

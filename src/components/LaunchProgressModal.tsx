import Modal from "./Modal";
import ProgressBar from "./ProgressBar";
import { api } from "../lib/ipc";
import { useStore } from "../lib/store";
import { CATEGORY_LABELS } from "../lib/types";
import { formatBytes } from "../lib/format";
import { Loader2 } from "lucide-react";
import { useState } from "react";

interface LaunchProgressModalProps {
  open: boolean;
}

/**
 * Shown while Boost & Launch runs the pre-launch cache clean. The backend
 * cleans synchronously; "Cancel launch" asks it to abort before spawning.
 */
export default function LaunchProgressModal({ open }: LaunchProgressModalProps) {
  const launching = useStore((s) => s.launching);
  const progress = useStore((s) => s.cacheProgress);
  const plan = useStore((s) => s.cachePlan);
  const setLaunching = useStore((s) => s.setLaunching);
  const [cancelling, setCancelling] = useState(false);

  const visible = open && launching !== null;

  const handleCancel = async () => {
    if (cancelling) return;
    setCancelling(true);
    try {
      await api.cancelPendingLaunch();
    } catch {
      // The backend aborts the pending launch regardless; the invoke error is
      // surfaced by GameDetail's rejection handler.
    }
    setLaunching(null);
    setCancelling(false);
  };

  const ratio = progress
    ? progress.files_done / Math.max(progress.files_total, 1)
    : 0;

  return (
    <Modal
      open={visible}
      onClose={() => void handleCancel()}
      title="Cleaning caches before launch"
    >
      <div className="space-y-4">
        {progress ? (
          <>
            <div className="flex items-center justify-between text-sm">
              <span className="font-medium text-white">
                {CATEGORY_LABELS[progress.category]}
              </span>
              <span className="numeric text-xs text-white/50">
                {progress.files_done}/{progress.files_total} files
              </span>
            </div>
            <ProgressBar value={ratio} />
            <div className="numeric text-xs text-white/55">
              {formatBytes(progress.bytes_done)}
              {plan && (
                <span className="text-white/35">
                  {" "}
                  of {formatBytes(plan.total_bytes)}
                </span>
              )}
            </div>
          </>
        ) : (
          <div className="flex items-center gap-3 rounded-xl border border-white/[0.07] bg-white/[0.03] px-4 py-3 text-sm text-white/70">
            <Loader2 size={16} className="animate-spin text-[#a996ff]" />
            Preparing the boost profile and scanning caches...
          </div>
        )}

        <p className="text-xs leading-relaxed text-white/45">
          The game launches as soon as cleaning finishes. You can cancel now and
          nothing is launched.
        </p>

        <button
          type="button"
          className="btn-secondary w-full"
          onClick={() => void handleCancel()}
          disabled={cancelling}
        >
          {cancelling ? <Loader2 size={15} className="animate-spin" /> : null}
          Cancel launch
        </button>
      </div>
    </Modal>
  );
}

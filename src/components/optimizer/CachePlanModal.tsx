import { Info, Loader2 } from "lucide-react";
import { useMemo, useState } from "react";
import { api } from "../../lib/ipc";
import { formatBytes } from "../../lib/format";
import { useStore } from "../../lib/store";
import type { CacheCategory, CacheEntry, CachePlan } from "../../lib/types";
import { CATEGORY_LABELS, CATEGORY_ORDER } from "../../lib/types";
import Modal from "../Modal";
import ProgressBar from "../ProgressBar";

const MAX_FILES_PER_CATEGORY = 200;

interface CachePlanModalProps {
  plan: CachePlan;
  open: boolean;
  onClose: () => void;
}

function errorMessage(err: unknown): string {
  if (typeof err === "string") return err;
  if (err instanceof Error) return err.message;
  return String(err);
}

/** Dry-run preview of a cache plan, then live progress while cleaning. */
export default function CachePlanModal({ plan, open, onClose }: CachePlanModalProps) {
  const selectedGameId = useStore((s) => s.selectedGameId);
  const cacheProgress = useStore((s) => s.cacheProgress);
  const cacheResult = useStore((s) => s.cacheResult);
  const setCachePlan = useStore((s) => s.setCachePlan);
  const setCacheResult = useStore((s) => s.setCacheResult);
  const resetCacheFlow = useStore((s) => s.resetCacheFlow);
  const toast = useStore((s) => s.toast);

  const [selected, setSelected] = useState<Record<CacheCategory, boolean>>(() => {
    const init = {} as Record<CacheCategory, boolean>;
    for (const cat of CATEGORY_ORDER) {
      init[cat] = (plan.totals[cat]?.files ?? 0) > 0;
    }
    return init;
  });
  const [cleaning, setCleaning] = useState(false);

  const grouped = useMemo(() => {
    const map: Record<CacheCategory, CacheEntry[]> = {
      directx: [],
      nvidia: [],
      amd: [],
      steam: [],
      windows_temp: [],
      game_temp: [],
    };
    for (const entry of plan.entries) {
      map[entry.category]?.push(entry);
    }
    return map;
  }, [plan]);

  const selectedCategories = CATEGORY_ORDER.filter(
    (cat) => selected[cat] && grouped[cat].length > 0
  );
  const selectedCount = selectedCategories.reduce(
    (sum, cat) => sum + grouped[cat].length,
    0
  );
  const selectedBytes = selectedCategories.reduce(
    (sum, cat) => sum + (plan.totals[cat]?.bytes ?? 0),
    0
  );

  const busy = cleaning || (cacheProgress !== null && cacheResult === null);

  const handleClose = () => {
    if (busy) return;
    onClose();
  };

  const handleClean = async () => {
    if (cleaning || selectedCount === 0) return;
    setCleaning(true);
    try {
      const result = await api.cleanCaches(
        plan.id,
        selectedCategories,
        selectedGameId
      );
      // The `cache:done` event also delivers this; setting it here closes the
      // modal and shows the result card even if the event is delayed.
      setCachePlan(null);
      setCacheResult(result);
    } catch (err) {
      toast("error", errorMessage(err));
      resetCacheFlow();
    } finally {
      setCleaning(false);
    }
  };

  const progressRatio = cacheProgress
    ? cacheProgress.files_done / Math.max(cacheProgress.files_total, 1)
    : 0;

  return (
    <Modal open={open} onClose={handleClose} title="Cache clean preview" wide>
      {busy ? (
        <div className="space-y-4 py-2">
          {cacheProgress ? (
            <>
              <div className="flex items-center justify-between text-sm">
                <span className="font-medium text-white">
                  {CATEGORY_LABELS[cacheProgress.category]}
                </span>
                <span className="numeric text-xs text-white/50">
                  {cacheProgress.files_done}/{cacheProgress.files_total}
                </span>
              </div>
              <ProgressBar value={progressRatio} />
              <div className="numeric text-xs text-white/55">
                {formatBytes(cacheProgress.bytes_done)} moved to the Recycle Bin
              </div>
            </>
          ) : (
            <div className="flex items-center gap-3 text-sm text-white/70">
              <Loader2 size={16} className="animate-spin text-[#a996ff]" />
              Moving files to the Recycle Bin...
            </div>
          )}
          <p className="text-xs text-white/40">
            Cleaning in progress. Locked or in-use files are skipped safely.
          </p>
        </div>
      ) : (
        <div className="space-y-4">
          {/* Summary */}
          <div className="flex flex-wrap items-baseline gap-x-2 gap-y-1">
            <span className="numeric text-2xl font-semibold text-white">
              {formatBytes(plan.total_bytes)}
            </span>
            <span className="text-sm text-white/50">
              across {plan.entries.length}{" "}
              {plan.entries.length === 1 ? "file" : "files"} found
              {selectedGameId !== null ? " (scoped to the selected game)" : ""}
            </span>
          </div>

          {/* Category groups */}
          <div className="space-y-2.5">
            {CATEGORY_ORDER.map((cat) => {
              const entries = grouped[cat];
              const total = plan.totals[cat];
              const count = entries.length;
              const bytes = total?.bytes ?? 0;
              const disabled = count === 0;
              const shown = entries.slice(0, MAX_FILES_PER_CATEGORY);
              const remaining = count - shown.length;
              return (
                <div
                  key={cat}
                  className={`rounded-xl border border-white/[0.07] bg-white/[0.025] ${
                    disabled ? "opacity-50" : ""
                  }`}
                >
                  <label className="flex cursor-pointer items-center gap-3 px-3.5 py-2.5">
                    <input
                      type="checkbox"
                      checked={Boolean(selected[cat]) && !disabled}
                      disabled={disabled || busy}
                      onChange={(e) =>
                        setSelected((prev) => ({
                          ...prev,
                          [cat]: e.target.checked,
                        }))
                      }
                      className="h-4 w-4 accent-[#7c5cff]"
                    />
                    <span className="flex-1 text-sm font-medium text-white">
                      {CATEGORY_LABELS[cat]}
                    </span>
                    <span className="numeric text-xs text-white/50">
                      {count} {count === 1 ? "file" : "files"} · {formatBytes(bytes)}
                    </span>
                  </label>
                  {count > 0 && (
                    <div className="max-h-40 space-y-0.5 overflow-y-auto border-t border-white/[0.05] px-3.5 py-2">
                      {shown.map((entry) => (
                        <div
                          key={entry.path}
                          className="flex items-center gap-3"
                        >
                          <span
                            className="numeric min-w-0 flex-1 truncate text-[11px] text-white/55"
                            title={entry.path}
                          >
                            {entry.path}
                          </span>
                          <span className="numeric shrink-0 text-[11px] text-white/40">
                            {formatBytes(entry.size)}
                          </span>
                        </div>
                      ))}
                      {remaining > 0 && (
                        <div className="numeric pt-1 text-[11px] text-white/35">
                          … and {remaining} more
                        </div>
                      )}
                    </div>
                  )}
                </div>
              );
            })}
          </div>

          {plan.skipped.length > 0 && (
            <p className="text-xs text-white/45">
              {plan.skipped.length}{" "}
              {plan.skipped.length === 1 ? "item was" : "items were"} skipped
              during the scan (locked, in use, or protected).
            </p>
          )}

          {/* Footer warning */}
          <div className="flex items-start gap-2.5 rounded-xl border border-amber-400/25 bg-amber-400/[0.07] px-3.5 py-2.5 text-xs leading-relaxed text-amber-200/90">
            <Info size={14} className="mt-0.5 shrink-0 text-amber-300" />
            <span>
              Files are moved to the Recycle Bin. Locked or in-use files are
              skipped.
            </span>
          </div>

          {/* Actions */}
          <div className="flex flex-wrap items-center justify-end gap-2.5 pt-1">
            <button
              type="button"
              className="btn-secondary"
              onClick={handleClose}
              disabled={busy}
            >
              Cancel
            </button>
            <button
              type="button"
              className="btn-primary"
              onClick={() => void handleClean()}
              disabled={selectedCount === 0 || busy}
            >
              {cleaning && <Loader2 size={14} className="animate-spin" />}
              Move {selectedCount} {selectedCount === 1 ? "file" : "files"} (
              {formatBytes(selectedBytes)}) to Recycle Bin
            </button>
          </div>
        </div>
      )}
    </Modal>
  );
}

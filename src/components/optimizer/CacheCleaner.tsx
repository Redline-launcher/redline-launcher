import { AlertTriangle, CheckCircle2, ChevronDown, ChevronUp, Loader2, ScanSearch } from "lucide-react";
import { useEffect, useState } from "react";
import { api } from "../../lib/ipc";
import { formatBytes, formatRelative } from "../../lib/format";
import { useStore } from "../../lib/store";
import type { CacheCategory, CacheRun } from "../../lib/types";
import { CATEGORY_LABELS, CATEGORY_ORDER } from "../../lib/types";
import Modal from "../Modal";
import CachePlanModal from "./CachePlanModal";

function errorMessage(err: unknown): string {
  if (typeof err === "string") return err;
  if (err instanceof Error) return err.message;
  return String(err);
}

const CACHE_KEYS: CacheCategory[] = CATEGORY_ORDER;

/** Cache cleaner: scan → warn → preview → clean → result + history. */
export default function CacheCleaner() {
  const settings = useStore((s) => s.settings);
  const selectedGameId = useStore((s) => s.selectedGameId);
  const cachePlan = useStore((s) => s.cachePlan);
  const cacheResult = useStore((s) => s.cacheResult);
  const setCachePlan = useStore((s) => s.setCachePlan);
  const resetCacheFlow = useStore((s) => s.resetCacheFlow);
  const saveSettings = useStore((s) => s.saveSettings);
  const toast = useStore((s) => s.toast);

  const [scanning, setScanning] = useState(false);
  const [showWarning, setShowWarning] = useState(false);
  const [showSkipped, setShowSkipped] = useState(false);
  const [history, setHistory] = useState<CacheRun[]>([]);

  // Refresh the recent-runs list on mount and whenever a clean finishes.
  useEffect(() => {
    let cancelled = false;
    api
      .getCacheHistory()
      .then((runs) => {
        if (!cancelled) setHistory(runs.slice(0, 5));
      })
      .catch(() => {
        /* history is informational; ignore failures */
      });
    return () => {
      cancelled = true;
    };
  }, [cacheResult]);

  // A new result resets the "show skipped" expansion.
  useEffect(() => {
    setShowSkipped(false);
  }, [cacheResult]);

  const startScan = async () => {
    // Drop any previous plan/result so the new plan's modal is not blocked by
    // an old result card that was never closed.
    resetCacheFlow();
    setScanning(true);
    try {
      const plan = await api.scanCaches(selectedGameId);
      setCachePlan(plan);
    } catch (err) {
      toast("error", errorMessage(err));
    } finally {
      setScanning(false);
    }
  };

  const handleScanClick = () => {
    if (settings && !settings.shader_warning_ack) {
      setShowWarning(true);
      return;
    }
    void startScan();
  };

  const acknowledgeAndScan = async () => {
    setShowWarning(false);
    if (settings && !settings.shader_warning_ack) {
      await saveSettings({ ...settings, shader_warning_ack: true });
    }
    void startScan();
  };

  const toggleCategory = (cat: CacheCategory) => {
    if (!settings) return;
    void saveSettings({
      ...settings,
      boost: {
        ...settings.boost,
        cache: { ...settings.boost.cache, [cat]: !settings.boost.cache[cat] },
      },
    });
  };

  const selectedGame = useStore((s) =>
    s.selectedGameId == null
      ? null
      : s.games.find((g) => g.id === s.selectedGameId) ?? null
  );

  const planModalOpen =
    cachePlan !== null && cacheResult === null && !showWarning;

  return (
    <section aria-label="Cache Cleaner" className="glass flex flex-col p-5">
      <div className="mb-1 flex items-center gap-2">
        <h2 className="text-lg font-semibold tracking-tight text-white">
          Cache Cleaner
        </h2>
        {selectedGame && (
          <span className="chip normal-case tracking-normal text-[#67e8f9]">
            Scoped to {selectedGame.name}
          </span>
        )}
      </div>
      <p className="text-xs leading-relaxed text-white/45">
        Preview shader, download, and temp caches before anything is touched.
        Windows Temp, Steam downloading data, and DirectX / GPU shader caches
        are scanned; saves, mods, and screenshots are never included.
      </p>

      {/* Static shader warning */}
      <div className="mt-4 flex items-start gap-2.5 rounded-xl border border-amber-400/25 bg-amber-400/[0.07] px-3.5 py-2.5 text-xs leading-relaxed text-amber-200/90">
        <AlertTriangle size={14} className="mt-0.5 shrink-0 text-amber-300" />
        <span>
          Cleaning shaders causes a brief stutter on the first launch while
          shaders rebuild.
        </span>
      </div>

      {/* Categories included in scans */}
      {settings && (
        <div className="mt-4">
          <div className="mb-1.5 text-[11px] font-semibold uppercase tracking-wider text-white/40">
            Categories included in scans
          </div>
          <div className="flex flex-wrap gap-1.5">
            {CACHE_KEYS.map((cat) => {
              const on = settings.boost.cache[cat];
              return (
                <button
                  key={cat}
                  type="button"
                  aria-pressed={on}
                  onClick={() => toggleCategory(cat)}
                  className={`rounded-full border px-2.5 py-1 text-[11px] font-medium transition ${
                    on
                      ? "border-[#7c5cff]/40 bg-[#7c5cff]/15 text-[#c4b5fd]"
                      : "border-white/10 bg-white/[0.03] text-white/40 hover:text-white/70"
                  }`}
                >
                  {CATEGORY_LABELS[cat]}
                </button>
              );
            })}
          </div>
        </div>
      )}

      {/* Scan action */}
      <div className="mt-4">
        <button
          type="button"
          className="btn-primary w-full py-2.5"
          onClick={handleScanClick}
          disabled={scanning || cachePlan !== null}
        >
          {scanning ? (
            <Loader2 size={15} className="animate-spin" />
          ) : (
            <ScanSearch size={16} />
          )}
          {scanning ? "Scanning caches..." : "Scan caches"}
        </button>
        {scanning && (
          <p className="mt-2 text-center text-xs text-white/40">
            Scanning caches... This only reads folder sizes and never deletes
            anything.
          </p>
        )}
      </div>

      {/* Result card */}
      {cacheResult && (
        <div className="mt-4 rounded-xl border border-emerald-400/25 bg-emerald-400/[0.06] p-4">
          <div className="flex items-start gap-3">
            <CheckCircle2 size={18} className="mt-0.5 shrink-0 text-emerald-400" />
            <div className="min-w-0 flex-1">
              <div className="text-sm font-medium leading-relaxed text-white">
                Reclaimed {formatBytes(cacheResult.bytes_freed)} ·{" "}
                {cacheResult.files_deleted} files recycled ·{" "}
                {cacheResult.files_skipped} skipped
              </div>
              <div className="mt-1 text-[11px] text-white/45">
                Files were moved to the Recycle Bin. Empty it to free the disk
                space permanently.
              </div>
            </div>
          </div>

          {cacheResult.skipped.length > 0 && (
            <div className="mt-3">
              <button
                type="button"
                onClick={() => setShowSkipped((v) => !v)}
                className="inline-flex items-center gap-1 text-xs font-medium text-white/60 transition hover:text-white"
              >
                {showSkipped ? <ChevronUp size={13} /> : <ChevronDown size={13} />}
                {showSkipped ? "Hide" : "Show"} skipped files (
                {cacheResult.skipped.length})
              </button>
              {showSkipped && (
                <div className="mt-2 max-h-40 space-y-1 overflow-y-auto rounded-lg border border-white/[0.06] bg-black/25 p-2.5">
                  {cacheResult.skipped.map((skip) => (
                    <div
                      key={`${skip.path}-${skip.reason}`}
                      className="numeric break-all text-[11px] leading-relaxed text-white/55"
                    >
                      {skip.path} — {skip.reason}
                    </div>
                  ))}
                </div>
              )}
            </div>
          )}

          <div className="mt-3 flex justify-end">
            <button
              type="button"
              className="btn-secondary px-3 py-1.5 text-xs"
              onClick={() => resetCacheFlow()}
            >
              Close
            </button>
          </div>
        </div>
      )}

      {/* History */}
      <div className="mt-5">
        <div className="mb-2 text-[11px] font-semibold uppercase tracking-wider text-white/40">
          Recent cleans
        </div>
        {history.length === 0 ? (
          <p className="text-xs text-white/35">No cleans recorded yet.</p>
        ) : (
          <ul className="divide-y divide-white/[0.05]">
            {history.slice(0, 5).map((run) => (
              <li
                key={run.id}
                className="flex flex-wrap items-center gap-x-3 gap-y-0.5 py-2 text-xs"
              >
                <span className="text-white/65">
                  {formatRelative(run.started_at)}
                </span>
                <span className="numeric ml-auto text-[#67e8f9]">
                  {formatBytes(run.bytes_freed)}
                </span>
                <span className="numeric text-white/45">{run.files} files</span>
                <span className="numeric text-white/35">
                  {run.skipped} skipped
                </span>
              </li>
            ))}
          </ul>
        )}
      </div>

      {/* First-run shader warning acknowledgement */}
      <Modal
        open={showWarning}
        onClose={() => setShowWarning(false)}
        title="Before you clean caches"
      >
        <div className="space-y-4">
          <div className="flex items-start gap-3 rounded-xl border border-amber-400/25 bg-amber-400/[0.07] px-3.5 py-3 text-sm leading-relaxed text-amber-200/90">
            <AlertTriangle size={16} className="mt-0.5 shrink-0 text-amber-300" />
            <span>
              Cleaning shader caches (DirectX, NVIDIA, AMD) causes a brief
              stutter on the next launch of each game while shaders rebuild.
              You will see every file before anything moves, and everything is
              sent to the Recycle Bin, so it can be restored.
            </span>
          </div>
          <div className="flex justify-end gap-2.5">
            <button
              type="button"
              className="btn-secondary"
              onClick={() => setShowWarning(false)}
            >
              Cancel
            </button>
            <button
              type="button"
              className="btn-primary"
              onClick={() => void acknowledgeAndScan()}
            >
              I understand — show me the files
            </button>
          </div>
        </div>
      </Modal>

      {/* Dry-run preview + clean progress */}
      {cachePlan && planModalOpen && (
        <CachePlanModal
          key={cachePlan.id}
          plan={cachePlan}
          open={planModalOpen}
          onClose={() => setCachePlan(null)}
        />
      )}
    </section>
  );
}

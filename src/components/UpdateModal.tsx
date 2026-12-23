import { check } from "@tauri-apps/plugin-updater";
import type { Update } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";
import { Loader2, RefreshCw } from "lucide-react";
import { useEffect, useState } from "react";
import Modal from "./Modal";
import ProgressBar from "./ProgressBar";

function errorMessage(err: unknown): string {
  if (typeof err === "string") return err;
  if (err instanceof Error) return err.message;
  return String(err);
}

/**
 * Checks for updates when the app starts and, when one exists, shows a popup
 * and installs it automatically, then restarts Redline.
 */
export default function UpdateModal() {
  const [update, setUpdate] = useState<Update | null>(null);
  const [open, setOpen] = useState(false);
  const [installing, setInstalling] = useState(false);
  const [progress, setProgress] = useState(0);
  const [error, setError] = useState<string | null>(null);

  const install = async (found: Update) => {
    setError(null);
    setInstalling(true);
    setProgress(0);
    try {
      let total = 0;
      let received = 0;
      await found.downloadAndInstall((event) => {
        if (event.event === "Started") {
          total = event.data.contentLength ?? 0;
        } else if (event.event === "Progress") {
          received += event.data.chunkLength;
          if (total > 0) setProgress(Math.min(1, received / total));
        } else if (event.event === "Finished") {
          setProgress(1);
        }
      });
      await relaunch();
    } catch (err) {
      setInstalling(false);
      setError(errorMessage(err));
    }
  };

  useEffect(() => {
    if (!("__TAURI_INTERNALS__" in window)) return;
    let cancelled = false;
    (async () => {
      try {
        const found = await check();
        if (!found || cancelled) return;
        setUpdate(found);
        setOpen(true);
        await install(found);
      } catch {
        // No endpoint, offline, or no update: stay silent.
      }
    })();
    return () => {
      cancelled = true;
    };
  }, []);

  return (
    <Modal
      open={open}
      onClose={() => {
        if (!installing) setOpen(false);
      }}
      title="Redline update"
    >
      <div className="space-y-4">
        <div className="flex items-center gap-3">
          <span className="flex h-9 w-9 items-center justify-center rounded-lg border border-line bg-[#0c0d10] text-[#ff5d5d]">
            <RefreshCw size={15} className={installing ? "animate-spin" : ""} />
          </span>
          <div>
            <div className="text-sm font-semibold text-ink">
              Version {update?.version ?? "..."} is available
            </div>
            <div className="font-mono text-[9px] uppercase tracking-[0.12em] text-dim">
              {installing ? "Installing automatically" : "Update"}
            </div>
          </div>
        </div>

        {update?.body && (
          <div className="max-h-40 overflow-y-auto rounded-lg border border-line bg-[#0c0d10] px-3 py-2 text-[11.5px] leading-relaxed text-white/50">
            {update.body}
          </div>
        )}

        {error ? (
          <div className="rounded-lg border border-[#4a1f22] bg-[#2a1113]/60 px-3 py-2 text-[11.5px] text-[#ff9b9b]">
            Update failed: {error}
          </div>
        ) : (
          <div className="space-y-2">
            <ProgressBar value={progress} />
            <p className="flex items-center gap-2 text-[11px] text-white/40">
              {installing && <Loader2 size={12} className="animate-spin" />}
              {installing
                ? "Downloading and installing. Redline will restart by itself."
                : "Preparing..."}
            </p>
          </div>
        )}

        <div className="flex justify-end gap-2.5">
          {error && (
            <>
              <button
                type="button"
                className="btn-secondary"
                onClick={() => setOpen(false)}
              >
                Close
              </button>
              <button
                type="button"
                className="btn-primary"
                onClick={() => update && void install(update)}
              >
                Try again
              </button>
            </>
          )}
          {!error && !installing && (
            <button
              type="button"
              className="btn-secondary"
              onClick={() => setOpen(false)}
            >
              Later
            </button>
          )}
        </div>
      </div>
    </Modal>
  );
}

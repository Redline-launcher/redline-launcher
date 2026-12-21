import { getCurrentWindow } from "@tauri-apps/api/window";
import { useEffect, useState } from "react";
import redlineIcon from "../assets/redline-icon.png";
import { api } from "../lib/ipc";
import { formatBytes } from "../lib/format";
import type { SystemSample } from "../lib/types";

const POLL_MS = 1500;

// Undecorated windows have no resize frame, so the overlay provides its own
// edge and corner handles.
const hasTauriWindow =
  typeof window !== "undefined" &&
  Boolean(
    (window as { __TAURI_INTERNALS__?: { metadata?: unknown } })
      .__TAURI_INTERNALS__?.metadata
  );
const win = hasTauriWindow ? getCurrentWindow() : null;

type Direction =
  | "North"
  | "South"
  | "East"
  | "West"
  | "NorthEast"
  | "NorthWest"
  | "SouthEast"
  | "SouthWest";

const HANDLES: Array<{ dir: Direction; className: string }> = [
  { dir: "North", className: "left-2 right-2 top-0 h-1.5 cursor-n-resize" },
  { dir: "South", className: "bottom-0 left-2 right-2 h-1.5 cursor-s-resize" },
  { dir: "West", className: "bottom-2 left-0 top-2 w-1.5 cursor-w-resize" },
  { dir: "East", className: "bottom-2 right-0 top-2 w-1.5 cursor-e-resize" },
  { dir: "NorthWest", className: "left-0 top-0 h-2.5 w-2.5 cursor-nw-resize" },
  { dir: "NorthEast", className: "right-0 top-0 h-2.5 w-2.5 cursor-ne-resize" },
  { dir: "SouthWest", className: "bottom-0 left-0 h-2.5 w-2.5 cursor-sw-resize" },
  { dir: "SouthEast", className: "bottom-0 right-0 h-2.5 w-2.5 cursor-se-resize" },
];

function MiniBar({ ratio }: { ratio: number }) {
  const pct = Math.max(0, Math.min(1, ratio)) * 100;
  return (
    <div className="h-[3px] w-full overflow-hidden rounded-full bg-white/[0.1]">
      <div
        className="h-full rounded-full bg-gradient-to-r from-[#ff5d5d] to-[#ff8a5c]"
        style={{ width: `${pct}%` }}
      />
    </div>
  );
}

function Stat({
  label,
  value,
  ratio,
}: {
  label: string;
  value: string;
  ratio?: number;
}) {
  return (
    <div className="flex min-w-0 flex-col gap-1">
      <span className="truncate font-mono text-[7.5px] uppercase tracking-[0.16em] text-white/45 drop-shadow-[0_1px_3px_rgba(0,0,0,0.95)]">
        {label}
      </span>
      <b className="truncate text-[15px] font-extrabold leading-none tracking-[-0.02em] text-white drop-shadow-[0_2px_5px_rgba(0,0,0,0.95)]">
        {value}
      </b>
      {ratio != null ? (
        <MiniBar ratio={ratio} />
      ) : (
        <div className="h-[3px] w-full rounded-full bg-white/[0.08]" />
      )}
    </div>
  );
}

/** Compact always-on-top overlay (its own small Tauri window). */
export default function OverlayView() {
  const [sample, setSample] = useState<SystemSample | null>(null);

  useEffect(() => {
    document.documentElement.style.background = "transparent";
    document.body.style.background = "transparent";
    return () => {
      document.documentElement.style.background = "";
      document.body.style.background = "";
    };
  }, []);

  useEffect(() => {
    let cancelled = false;
    let timer: number | undefined;
    const tick = async () => {
      try {
        const next = await api.sampleSystem();
        if (!cancelled) setSample(next);
      } catch {
        /* retry on the next tick */
      }
      if (!cancelled) timer = window.setTimeout(tick, POLL_MS);
    };
    void tick();
    return () => {
      cancelled = true;
      if (timer) window.clearTimeout(timer);
    };
  }, []);

  const cpu = Math.round(sample?.cpu_percent ?? 0);
  const ramRatio =
    sample && sample.ram_total > 0 ? sample.ram_used / sample.ram_total : 0;
  const gpu = sample?.gpu_name ?? "GPU";

  return (
    <div
      data-tauri-drag-region
      className="fixed inset-0 flex items-center gap-3 px-3"
    >
      <img
        src={redlineIcon}
        alt=""
        className="h-6 w-6 shrink-0 rounded-md drop-shadow-[0_2px_6px_rgba(0,0,0,0.9)]"
      />
      <div className="grid min-w-0 flex-1 grid-cols-[repeat(auto-fit,minmax(58px,1fr))] gap-3">
        <Stat label="CPU" value={`${cpu}%`} ratio={cpu / 100} />
        <Stat
          label="RAM"
          value={`${Math.round(ramRatio * 100)}%`}
          ratio={ramRatio}
        />
        <Stat label="NET" value={`${formatBytes(sample?.net_rx_per_sec ?? 0)}/s`} />
        <Stat label="GPU" value={gpu} />
      </div>

      {win &&
        HANDLES.map(({ dir, className }) => (
          <div
            key={dir}
            aria-hidden
            onMouseDown={(e) => {
              e.preventDefault();
              void win.startResizeDragging(dir);
            }}
            className={`absolute ${className}`}
          />
        ))}
    </div>
  );
}

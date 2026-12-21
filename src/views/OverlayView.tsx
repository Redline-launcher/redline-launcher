import { useEffect, useState } from "react";
import redlineIcon from "../assets/redline-icon.png";
import { api } from "../lib/ipc";
import { formatBytes } from "../lib/format";
import type { SystemSample } from "../lib/types";

const POLL_MS = 1500;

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
      <span className="font-mono text-[7.5px] uppercase tracking-[0.16em] text-white/35">
        {label}
      </span>
      <b className="truncate text-[15px] font-extrabold leading-none tracking-[-0.02em] text-white">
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
      className="fixed inset-0 flex items-center gap-4 rounded-2xl border border-white/[0.14] bg-[#0a0c11]/90 px-5 shadow-2xl shadow-black/60 backdrop-blur-2xl"
    >
      <img src={redlineIcon} alt="" className="h-7 w-7 shrink-0 rounded-lg" />
      <div className="grid min-w-0 flex-1 grid-cols-4 gap-4">
        <Stat label="CPU" value={`${cpu}%`} ratio={cpu / 100} />
        <Stat
          label="RAM"
          value={`${Math.round(ramRatio * 100)}%`}
          ratio={ramRatio}
        />
        <Stat label="NET" value={`${formatBytes(sample?.net_rx_per_sec ?? 0)}/s`} />
        <Stat label="GPU" value={gpu} />
      </div>
    </div>
  );
}

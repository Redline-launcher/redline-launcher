import {
  Activity,
  ArrowDown,
  ArrowUp,
  Cpu,
  HardDrive,
  MemoryStick,
  Monitor,
  Thermometer,
  Wifi,
} from "lucide-react";
import { useEffect, useState } from "react";
import { api } from "../lib/ipc";
import { formatBytes } from "../lib/format";
import { useStore } from "../lib/store";
import type { SystemSample } from "../lib/types";

const POLL_MS = 1500;
const HISTORY = 40;

function Sparkline({ values }: { values: number[] }) {
  const padded = [...Array(Math.max(0, HISTORY - values.length)).fill(0), ...values];
  return (
    <div className="flex h-12 items-end gap-[2px]">
      {padded.map((v, i) => (
        <span
          key={i}
          className="min-h-[2px] flex-1 rounded-[1px] bg-gradient-to-t from-[#ff5d5d]/25 to-[#ff5d5d]"
          style={{ height: `${Math.max(2, Math.min(100, v))}%` }}
        />
      ))}
    </div>
  );
}

function MetricCard({
  icon,
  label,
  value,
  sub,
  children,
}: {
  icon: React.ReactNode;
  label: string;
  value: string;
  sub?: string;
  children?: React.ReactNode;
}) {
  return (
    <div className="flex min-w-0 flex-col rounded-xl border border-white/[0.07] bg-panel px-4 py-3.5">
      <div className="flex items-center gap-1.5 font-mono text-[8px] uppercase tracking-[0.16em] text-dim">
        <span className="text-[#ff5d5d]">{icon}</span>
        {label}
      </div>
      <b className="mt-2 truncate text-[26px] font-extrabold leading-none tracking-[-0.03em]">
        {value}
      </b>
      {sub && <small className="mt-1.5 block truncate text-[10px] text-dim">{sub}</small>}
      {children && <div className="mt-3">{children}</div>}
    </div>
  );
}

function Bar({ ratio }: { ratio: number }) {
  const pct = Math.max(0, Math.min(1, ratio)) * 100;
  return (
    <div className="h-1.5 w-full overflow-hidden rounded-full bg-white/[0.07]">
      <div
        className="h-full rounded-full bg-gradient-to-r from-[#ff5d5d] to-[#ff8a5c] transition-[width] duration-500"
        style={{ width: `${pct}%` }}
      />
    </div>
  );
}

export default function MonitorView() {
  const toast = useStore((s) => s.toast);
  const [sample, setSample] = useState<SystemSample | null>(null);
  const [cpuHistory, setCpuHistory] = useState<number[]>([]);
  const [ramHistory, setRamHistory] = useState<number[]>([]);
  const [overlayOpen, setOverlayOpen] = useState(false);

  useEffect(() => {
    let cancelled = false;
    let timer: number | undefined;
    const tick = async () => {
      try {
        const next = await api.sampleSystem();
        if (cancelled) return;
        setSample(next);
        setCpuHistory((h) => [...h, next.cpu_percent].slice(-HISTORY));
        setRamHistory((h) =>
          [...h, next.ram_total > 0 ? (next.ram_used / next.ram_total) * 100 : 0].slice(
            -HISTORY
          )
        );
      } catch {
        /* the next tick retries */
      }
      if (!cancelled) timer = window.setTimeout(tick, POLL_MS);
    };
    void tick();
    return () => {
      cancelled = true;
      if (timer) window.clearTimeout(timer);
    };
  }, []);

  const toggleOverlay = async () => {
    if (!("__TAURI_INTERNALS__" in window)) {
      toast("info", "The compact overlay is available in the desktop app");
      return;
    }
    try {
      const { WebviewWindow } = await import("@tauri-apps/api/webviewWindow");
      const overlay = await WebviewWindow.getByLabel("overlay");
      if (!overlay) {
        toast("error", "Overlay window was not found");
        return;
      }
      if (await overlay.isVisible()) {
        await overlay.hide();
        setOverlayOpen(false);
      } else {
        await overlay.show();
        setOverlayOpen(true);
      }
    } catch (err) {
      toast("error", err instanceof Error ? err.message : String(err));
    }
  };

  const ramRatio = sample && sample.ram_total > 0 ? sample.ram_used / sample.ram_total : 0;
  const ramPct = Math.round(ramRatio * 100);
  const cpuPct = Math.round(sample?.cpu_percent ?? 0);

  return (
    <div className="flex flex-col gap-3.5 pb-6">
      <header className="mb-1 flex flex-wrap items-end gap-3">
        <div>
          <h1 className="text-2xl font-extrabold tracking-[-0.02em] text-ink">
            System monitor
          </h1>
          <p className="mt-0.5 text-[11.5px] text-white/40">
            Live hardware usage, refreshed every {POLL_MS / 1000} seconds.
          </p>
        </div>
        <div className="ml-auto flex items-center gap-3">
          <span className="flex items-center gap-1.5 font-mono text-[8.5px] uppercase tracking-[0.12em] text-dim">
            <span className="h-1.5 w-1.5 animate-pulse rounded-full bg-signal shadow-[0_0_8px_rgba(92,242,161,0.8)]" />
            Live
          </span>
          <button type="button" className="btn-secondary h-8 py-0" onClick={() => void toggleOverlay()}>
            <Monitor size={13} />
            {overlayOpen ? "Hide overlay" : "Compact overlay"}
          </button>
        </div>
      </header>

      <div className="grid grid-cols-1 gap-3.5 md:grid-cols-2 xl:grid-cols-4">
        <MetricCard icon={<Cpu size={11} />} label="CPU" value={`${cpuPct}%`} sub="Overall processor load">
          <Sparkline values={cpuHistory} />
        </MetricCard>

        <MetricCard
          icon={<MemoryStick size={11} />}
          label="Memory"
          value={`${ramPct}%`}
          sub={
            sample
              ? `${formatBytes(sample.ram_used)} of ${formatBytes(sample.ram_total)} used`
              : "Reading..."
          }
        >
          <div className="space-y-2">
            <Bar ratio={ramRatio} />
            <Sparkline values={ramHistory} />
          </div>
        </MetricCard>

        <MetricCard
          icon={<Monitor size={11} />}
          label="GPU"
          value={sample?.gpu_name ?? "Detecting..."}
          sub={
            sample && sample.gpu_vram_total > 0
              ? `${formatBytes(sample.gpu_vram_total)} VRAM`
              : "No hardware adapter"
          }
        >
          <div className="h-12 rounded-md border border-white/[0.06] bg-[repeating-linear-gradient(90deg,rgba(255,255,255,0.03)_0_1px,transparent_1px_10px)]" />
        </MetricCard>

        <MetricCard
          icon={<Wifi size={11} />}
          label="Network"
          value={
            sample
              ? `${formatBytes(sample.net_rx_per_sec)}/s`
              : "Reading..."
          }
          sub={sample ? `${formatBytes(sample.net_tx_per_sec)}/s upload` : undefined}
        >
          <div className="flex h-12 items-center gap-5 font-mono text-[10px] text-white/50">
            <span className="flex items-center gap-1.5">
              <ArrowDown size={12} className="text-signal" />
              {formatBytes(sample?.net_rx_per_sec ?? 0)}/s
            </span>
            <span className="flex items-center gap-1.5">
              <ArrowUp size={12} className="text-[#ff8a5c]" />
              {formatBytes(sample?.net_tx_per_sec ?? 0)}/s
            </span>
          </div>
        </MetricCard>
      </div>

      <div className="grid grid-cols-1 gap-3.5 xl:grid-cols-[1.4fr_1fr]">
        <section className="rounded-[14px] border border-white/[0.07] bg-panel px-5 pb-4 pt-4">
          <div className="mb-2 flex items-center gap-2.5">
            <HardDrive size={13} className="text-[#ff5d5d]" />
            <h3 className="text-[13px] font-bold text-ink">Disks</h3>
            <span className="font-mono text-[8.5px] uppercase tracking-[0.14em] text-dim">
              {sample?.disks.length ?? 0} drives
            </span>
          </div>
          {sample && sample.disks.length > 0 ? (
            sample.disks.map((disk) => {
              const used = disk.total - disk.free;
              return (
                <div key={disk.mount} className="border-b border-white/[0.05] py-2.5 last:border-b-0">
                  <div className="flex items-baseline gap-2 font-mono text-[9.5px]">
                    <span className="text-ink">{disk.mount}</span>
                    <span className="text-dim">
                      {formatBytes(used)} / {formatBytes(disk.total)}
                    </span>
                    <span className="ml-auto text-white/45">
                      {formatBytes(disk.free)} free
                    </span>
                  </div>
                  <div className="mt-2">
                    <Bar ratio={disk.total > 0 ? used / disk.total : 0} />
                  </div>
                </div>
              );
            })
          ) : (
            <p className="py-3 text-center text-[11.5px] text-white/30">Reading disks...</p>
          )}
        </section>

        <section className="rounded-[14px] border border-white/[0.07] bg-panel px-5 pb-4 pt-4">
          <div className="mb-2 flex items-center gap-2.5">
            <Thermometer size={13} className="text-[#ff5d5d]" />
            <h3 className="text-[13px] font-bold text-ink">Temperature</h3>
            <span className="font-mono text-[8.5px] uppercase tracking-[0.14em] text-dim">
              Sensors
            </span>
          </div>
          {sample?.temperature_c != null ? (
            <div className="py-4 text-center">
              <div className="text-[38px] font-extrabold leading-none tracking-[-0.04em]">
                {Math.round(sample.temperature_c)}°
              </div>
              <div className="mt-1 font-mono text-[9px] uppercase tracking-[0.14em] text-dim">
                {sample.temperature_source ?? "Sensor"}
              </div>
            </div>
          ) : (
            <div className="flex flex-col items-center gap-1.5 py-6 text-center">
              <Activity size={20} className="text-white/20" />
              <p className="text-[12px] text-white/40">No temperature sensor available</p>
              <p className="max-w-[240px] text-[10.5px] leading-relaxed text-white/25">
                Windows does not expose CPU or GPU temperatures through the
                standard APIs Redline uses, so this reads nothing instead of
                guessing.
              </p>
            </div>
          )}
        </section>
      </div>
    </div>
  );
}

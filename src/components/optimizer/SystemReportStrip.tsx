import {
  Activity,
  Cpu,
  Loader2,
  Monitor,
  Power,
  ShieldCheck,
  Sparkles,
} from "lucide-react";
import type { ReactNode } from "react";
import { useState } from "react";
import { api } from "../../lib/ipc";
import { useStore } from "../../lib/store";
import type { SystemReport } from "../../lib/types";

function Card({
  icon,
  label,
  children,
  className = "",
}: {
  icon: ReactNode;
  label: string;
  children: ReactNode;
  className?: string;
}) {
  return (
    <div className={`glass flex min-w-0 flex-col gap-1.5 px-4 py-3.5 ${className}`}>
      <div className="flex items-center gap-1.5 text-[10px] font-semibold uppercase tracking-wider text-white/40">
        <span className="text-[#a996ff]">{icon}</span>
        {label}
      </div>
      <div className="min-w-0">{children}</div>
    </div>
  );
}

function StatusChip({
  tone,
  children,
}: {
  tone: "good" | "warn" | "muted";
  children: ReactNode;
}) {
  const tones = {
    good: "border-emerald-400/30 bg-emerald-400/10 text-emerald-300",
    warn: "border-amber-400/30 bg-amber-400/10 text-amber-300",
    muted: "border-white/10 bg-white/[0.06] text-white/60",
  };
  return (
    <span
      className={`inline-flex items-center gap-1 rounded-full border px-2 py-0.5 text-[11px] font-semibold ${tones[tone]}`}
    >
      {children}
    </span>
  );
}

/** Six glass cards summarizing the machine and Redline's helper status. */
export default function SystemReportStrip({ report }: { report: SystemReport | null }) {
  const refreshReport = useStore((s) => s.refreshReport);
  const toast = useStore((s) => s.toast);
  const [enabling, setEnabling] = useState(false);

  const handleEnableHelper = async () => {
    setEnabling(true);
    try {
      const ok = await api.ensureHelper();
      if (ok) {
        toast("success", "Admin helper connected");
      } else {
        toast("error", "The admin helper could not be started");
      }
    } catch (err) {
      toast("error", typeof err === "string" ? err : String(err));
    } finally {
      setEnabling(false);
      void refreshReport();
    }
  };

  const adapters = report
    ? report.adapters.filter((a) => !a.is_software).map((a) => a.name)
    : [];

  return (
    <section aria-label="System report" className="space-y-2.5">
      <div className="grid grid-cols-2 gap-3 md:grid-cols-3 2xl:grid-cols-6">
        {/* CPU */}
        <Card icon={<Cpu size={12} />} label="CPU">
          {report ? (
            <>
              <div className="flex flex-wrap items-center gap-1.5">
                <span className="numeric text-sm font-semibold text-white">
                  {report.is_hybrid
                    ? `${report.pcore_count} P-cores`
                    : `${report.logical_cpus} logical CPUs`}
                </span>
                {report.is_hybrid && <StatusChip tone="good">Hybrid</StatusChip>}
              </div>
              {report.is_hybrid && (
                <div className="numeric mt-0.5 text-[11px] text-white/40">
                  {report.logical_cpus} logical CPUs
                </div>
              )}
            </>
          ) : (
            <span className="text-sm text-white/35">Detecting...</span>
          )}
        </Card>

        {/* GPU */}
        <Card icon={<Monitor size={12} />} label="GPU">
          {report ? (
            <>
              <div
                className="truncate text-sm font-semibold text-white"
                title={adapters.join(", ")}
              >
                {adapters.length > 0 ? adapters.join(", ") : "No hardware adapter found"}
              </div>
              {report.needs_gpu_binding && (
                <div className="mt-0.5 text-[11px] text-[#67e8f9]">
                  Hybrid — discrete binding available
                </div>
              )}
            </>
          ) : (
            <span className="text-sm text-white/35">Detecting...</span>
          )}
        </Card>

        {/* HAGS */}
        <Card icon={<Sparkles size={12} />} label="HAGS">
          {report ? (
            <>
              {report.hags === "enabled" && (
                <StatusChip tone="good">Enabled</StatusChip>
              )}
              {report.hags === "disabled" && (
                <StatusChip tone="warn">Disabled</StatusChip>
              )}
              {report.hags === "unknown" && (
                <StatusChip tone="muted">Unknown</StatusChip>
              )}
              <div className="mt-1 text-[11px] text-white/40">Check only</div>
            </>
          ) : (
            <span className="text-sm text-white/35">Detecting...</span>
          )}
        </Card>

        {/* Game Mode */}
        <Card icon={<Activity size={12} />} label="Game Mode">
          {report ? (
            report.game_mode ? (
              <StatusChip tone="good">On</StatusChip>
            ) : (
              <StatusChip tone="muted">Off</StatusChip>
            )
          ) : (
            <span className="text-sm text-white/35">Detecting...</span>
          )}
        </Card>

        {/* Power plan */}
        <Card icon={<Power size={12} />} label="Power plan">
          {report ? (
            <div
              className="truncate text-sm font-semibold text-white"
              title={report.active_power_plan ?? undefined}
            >
              {report.active_power_plan ?? "Unknown"}
            </div>
          ) : (
            <span className="text-sm text-white/35">Detecting...</span>
          )}
        </Card>

        {/* Admin helper */}
        <Card icon={<ShieldCheck size={12} />} label="Admin helper">
          {report ? (
            report.helper_connected ? (
              <StatusChip tone="good">Connected</StatusChip>
            ) : (
              <div className="flex flex-wrap items-center gap-2">
                <StatusChip tone="muted">Not connected</StatusChip>
                <button
                  type="button"
                  onClick={() => void handleEnableHelper()}
                  disabled={enabling}
                  className="rounded-md border border-[#7c5cff]/40 bg-[#7c5cff]/15 px-2 py-0.5 text-[11px] font-semibold text-[#c4b5fd] transition hover:bg-[#7c5cff]/25 disabled:opacity-50"
                >
                  {enabling ? (
                    <Loader2 size={11} className="animate-spin" />
                  ) : (
                    "Enable"
                  )}
                </button>
              </div>
            )
          ) : (
            <span className="text-sm text-white/35">Detecting...</span>
          )}
        </Card>
      </div>

      {report && report.hags === "disabled" && (
        <div className="flex items-start gap-2.5 rounded-xl border border-amber-400/25 bg-amber-400/[0.07] px-3.5 py-2.5 text-xs leading-relaxed text-amber-200/90">
          <Sparkles size={14} className="mt-0.5 shrink-0 text-amber-300" />
          <span>
            Enable Hardware-Accelerated GPU Scheduling in Windows Settings → System
            → Display → Graphics (requires reboot). Redline only checks this
            setting and never changes it.
          </span>
        </div>
      )}
    </section>
  );
}

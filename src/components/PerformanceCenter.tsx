import { Activity, History, Loader2, RotateCcw, Search, ShieldCheck, Zap } from "lucide-react";
import { useCallback, useEffect, useMemo, useState } from "react";
import { api } from "../lib/ipc";
import { formatBytes, formatRelative } from "../lib/format";
import { useStore } from "../lib/store";
import type {
  BackgroundApp,
  HistoryEntry,
  PowerPlan,
  QuickBoostMode,
  StartupApp,
} from "../lib/types";

function errorMessage(err: unknown): string {
  if (typeof err === "string") return err;
  if (err instanceof Error) return err.message;
  return String(err);
}

const PRIORITY_LABELS: Record<number, string> = {
  0x40: "Idle",
  0x4000: "Below",
  0x20: "Normal",
  0x80: "High",
  0x100: "Realtime",
};

function SectionHead({
  icon,
  title,
  tag,
  action,
}: {
  icon: React.ReactNode;
  title: string;
  tag?: string;
  action?: React.ReactNode;
}) {
  return (
    <div className="flex items-center gap-2.5">
      <span className="text-[#ff5d5d]">{icon}</span>
      <h3 className="text-[13px] font-bold tracking-[-0.01em] text-ink">{title}</h3>
      {tag && (
        <span className="font-mono text-[8.5px] uppercase tracking-[0.14em] text-dim">
          {tag}
        </span>
      )}
      {action && <div className="ml-auto">{action}</div>}
    </div>
  );
}

export default function PerformanceCenter() {
  const toast = useStore((s) => s.toast);
  const refreshReport = useStore((s) => s.refreshReport);

  const [plans, setPlans] = useState<PowerPlan[]>([]);
  const [apps, setApps] = useState<BackgroundApp[]>([]);
  const [history, setHistory] = useState<HistoryEntry[]>([]);
  const [startup, setStartup] = useState<StartupApp[]>([]);
  const [busy, setBusy] = useState<string | null>(null);
  const [filter, setFilter] = useState("");

  const load = useCallback(async () => {
    const [p, a, h, s] = await Promise.allSettled([
      api.getPowerPlans(),
      api.listBackgroundApps(),
      api.listHistory(),
      api.listStartupApps(),
    ]);
    if (p.status === "fulfilled") setPlans(p.value);
    if (a.status === "fulfilled") setApps(a.value);
    if (h.status === "fulfilled") setHistory(h.value);
    if (s.status === "fulfilled") setStartup(s.value);
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  const run = async (key: string, action: () => Promise<void>, success: string) => {
    setBusy(key);
    try {
      await action();
      toast("success", success);
      await load();
      await refreshReport();
    } catch (err) {
      toast("error", errorMessage(err));
    } finally {
      setBusy(null);
    }
  };

  const boost = (mode: QuickBoostMode) =>
    run(
      `boost-${mode}`,
      () => api.quickBoost(mode),
      mode === "safe" ? "Safe Boost applied" : "Performance Boost applied"
    );

  const filteredApps = useMemo(() => {
    const needle = filter.trim().toLowerCase();
    return needle
      ? apps.filter((a) => a.name.toLowerCase().includes(needle))
      : apps;
  }, [apps, filter]);

  return (
    <section
      aria-label="Performance Center"
      className="flex flex-col gap-4 rounded-[14px] border border-white/[0.07] bg-panel p-5"
    >
      <div className="flex flex-wrap items-center gap-2.5">
        <Activity size={15} className="text-[#ff5d5d]" />
        <h2 className="text-[15px] font-extrabold tracking-[-0.01em] text-ink">
          Performance Center
        </h2>
        <span className="font-mono text-[8.5px] uppercase tracking-[0.16em] text-dim">
          Quick boost · Power · Processes · History
        </span>
        <button
          type="button"
          onClick={() => void load()}
          className="ml-auto flex h-7 w-7 items-center justify-center rounded-md text-white/40 transition hover:bg-white/[0.06] hover:text-white"
          aria-label="Refresh performance data"
          title="Refresh"
        >
          <RefreshIcon />
        </button>
      </div>

      {/* Quick boost + power plan */}
      <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
        <div className="rounded-xl border border-white/[0.06] bg-white/[0.02] p-4">
          <SectionHead icon={<Zap size={13} />} title="Quick Boost" tag="No game launch" />
          <p className="mt-2 text-[11.5px] leading-relaxed text-white/40">
            Applies your boost profile to Windows right now. Safe keeps it fully
            reversible; Performance also trims standby RAM and throttles
            background apps.
          </p>
          <div className="mt-3 flex flex-wrap gap-2">
            <button
              type="button"
              className="btn-primary h-8 py-0 text-[11.5px]"
              onClick={() => void boost("safe")}
              disabled={busy !== null}
            >
              {busy === "boost-safe" ? (
                <Loader2 size={13} className="animate-spin" />
              ) : (
                <ShieldCheck size={13} />
              )}
              Safe Boost
            </button>
            <button
              type="button"
              className="btn-secondary h-8 py-0 text-[11.5px]"
              onClick={() => void boost("performance")}
              disabled={busy !== null}
            >
              {busy === "boost-performance" ? (
                <Loader2 size={13} className="animate-spin" />
              ) : (
                <Zap size={13} />
              )}
              Performance Boost
            </button>
            <button
              type="button"
              className="btn-secondary h-8 py-0 text-[11.5px]"
              onClick={() =>
                void run("revert", () => api.revertBoost(), "System settings restored")
              }
              disabled={busy !== null}
            >
              {busy === "revert" ? (
                <Loader2 size={13} className="animate-spin" />
              ) : (
                <RotateCcw size={13} />
              )}
              Revert
            </button>
          </div>
          <p className="mt-2.5 text-[10px] text-white/30">
            Power plan and RAM trim use the admin helper (one UAC prompt per
            session).
          </p>
        </div>

        <div className="rounded-xl border border-white/[0.06] bg-white/[0.02] p-4">
          <SectionHead icon={<Zap size={13} />} title="Power plan" tag="Windows" />
          <div className="mt-2.5 flex flex-col">
            {plans.length === 0 ? (
              <p className="py-3 text-center text-[11.5px] text-white/30">
                No power plans found.
              </p>
            ) : (
              plans.map((plan) => (
                <div
                  key={plan.guid}
                  className="flex items-center gap-2.5 border-b border-white/[0.05] py-1.5 last:border-b-0"
                >
                  <span
                    className={`h-1.5 w-1.5 shrink-0 rounded-full ${
                      plan.active
                        ? "bg-signal shadow-[0_0_8px_rgba(92,242,161,0.8)]"
                        : "bg-white/15"
                    }`}
                  />
                  <span
                    className={`min-w-0 flex-1 truncate text-[11.5px] ${
                      plan.active ? "font-semibold text-ink" : "text-white/55"
                    }`}
                    title={plan.name}
                  >
                    {plan.name}
                  </span>
                  {plan.active ? (
                    <span className="font-mono text-[8px] uppercase tracking-[0.12em] text-signal">
                      Active
                    </span>
                  ) : (
                    <button
                      type="button"
                      onClick={() =>
                        void run(
                          `plan-${plan.guid}`,
                          () => api.setPowerPlan(plan.guid),
                          "Power plan changed"
                        )
                      }
                      disabled={busy !== null}
                      className="rounded-md border border-white/[0.1] px-2 py-0.5 font-mono text-[8.5px] uppercase tracking-[0.08em] text-white/50 transition hover:border-white/[0.25] hover:text-white disabled:opacity-40"
                    >
                      {busy === `plan-${plan.guid}` ? "..." : "Set"}
                    </button>
                  )}
                </div>
              ))
            )}
          </div>
        </div>
      </div>

      {/* Background apps */}
      <div className="rounded-xl border border-white/[0.06] bg-white/[0.02] p-4">
        <SectionHead
          icon={<Activity size={13} />}
          title="Background applications"
          tag={`${apps.length} processes`}
          action={
            <label className="flex h-7 w-44 items-center gap-1.5 rounded-md border border-white/[0.1] px-2 text-white/30 focus-within:border-white/[0.25]">
              <Search size={11} />
              <input
                value={filter}
                onChange={(e) => setFilter(e.target.value)}
                placeholder="Filter"
                aria-label="Filter processes"
                className="min-w-0 flex-1 bg-transparent text-[11px] text-ink outline-none placeholder:text-white/25"
              />
            </label>
          }
        />
        <div className="mt-2 max-h-64 overflow-y-auto pr-1">
          {filteredApps.length === 0 ? (
            <p className="py-3 text-center text-[11.5px] text-white/30">
              No processes match.
            </p>
          ) : (
            filteredApps.map((app) => (
              <div
                key={app.pid}
                className="flex items-center gap-2.5 border-b border-white/[0.05] py-1.5 last:border-b-0"
              >
                <span className="min-w-0 flex-1 truncate text-[11.5px] text-white/65" title={app.exe_path}>
                  {app.name}
                </span>
                <span className="numeric w-14 shrink-0 text-right font-mono text-[8.5px] text-dim">
                  PID {app.pid}
                </span>
                <span className="numeric w-16 shrink-0 text-right font-mono text-[8.5px] text-white/45">
                  {formatBytes(app.memory)}
                </span>
                <span className="chip w-16 shrink-0 justify-center">
                  {app.priority != null
                    ? PRIORITY_LABELS[app.priority] ?? "?"
                    : "?"}
                </span>
                <div className="flex shrink-0 gap-1">
                  {(
                    [
                      ["low", "Low"],
                      ["normal", "Norm"],
                      ["high", "High"],
                    ] as const
                  ).map(([level, label]) => (
                    <button
                      key={level}
                      type="button"
                      onClick={() =>
                        void run(
                          `prio-${app.pid}-${level}`,
                          () => api.setAppPriority(app.pid, level),
                          `${app.name} priority set to ${label.toLowerCase()}`
                        )
                      }
                      disabled={busy !== null}
                      className="rounded border border-white/[0.08] px-1.5 py-0.5 font-mono text-[7.5px] uppercase tracking-[0.06em] text-white/40 transition hover:border-white/[0.22] hover:text-white disabled:opacity-30"
                    >
                      {busy === `prio-${app.pid}-${level}` ? "..." : label}
                    </button>
                  ))}
                </div>
              </div>
            ))
          )}
        </div>
      </div>

      {/* Startup apps */}
      <div className="rounded-xl border border-white/[0.06] bg-white/[0.02] p-4">
        <SectionHead
          icon={<Zap size={13} />}
          title="Startup applications"
          tag={`${startup.filter((a) => a.enabled).length} enabled`}
        />
        <p className="mt-1.5 text-[10px] text-white/30">
          Per-user entries are moved to a Redline backup key when disabled, so
          they can always be enabled again. Machine-wide entries are read-only.
        </p>
        <div className="mt-2 max-h-56 overflow-y-auto pr-1">
          {startup.length === 0 ? (
            <p className="py-3 text-center text-[11.5px] text-white/30">
              No startup entries found.
            </p>
          ) : (
            startup.map((entry) => (
              <div
                key={`${entry.hive}-${entry.name}`}
                className="flex items-center gap-2.5 border-b border-white/[0.05] py-1.5 last:border-b-0"
              >
                <span
                  className={`h-1.5 w-1.5 shrink-0 rounded-full ${
                    entry.enabled
                      ? "bg-signal shadow-[0_0_8px_rgba(92,242,161,0.7)]"
                      : "bg-white/15"
                  }`}
                />
                <span className="min-w-0 flex-1 truncate text-[11.5px] text-white/65" title={entry.command}>
                  {entry.name}
                  {entry.own && (
                    <span className="ml-2 font-mono text-[7.5px] uppercase tracking-[0.1em] text-[#ff5d5d]">
                      Redline
                    </span>
                  )}
                </span>
                <span className="chip shrink-0">{entry.hive}</span>
                {entry.hive === "hkcu" ? (
                  <button
                    type="button"
                    onClick={() =>
                      void run(
                        `startup-${entry.name}`,
                        () => api.setStartupApp(entry.name, !entry.enabled),
                        `${entry.name} ${entry.enabled ? "disabled" : "enabled"}`
                      )
                    }
                    disabled={busy !== null}
                    className="shrink-0 rounded-md border border-white/[0.1] px-2 py-0.5 font-mono text-[8px] uppercase tracking-[0.08em] text-white/50 transition hover:border-white/[0.25] hover:text-white disabled:opacity-40"
                  >
                    {busy === `startup-${entry.name}` ? "..." : entry.enabled ? "Disable" : "Enable"}
                  </button>
                ) : (
                  <span className="shrink-0 font-mono text-[8px] uppercase tracking-[0.08em] text-white/25">
                    System
                  </span>
                )}
              </div>
            ))
          )}
        </div>
      </div>

      {/* History */}
      <div className="rounded-xl border border-white/[0.06] bg-white/[0.02] p-4">
        <SectionHead icon={<History size={13} />} title="Change history" tag="Undo" />
        {history.length === 0 ? (
          <p className="py-3 text-center text-[11.5px] text-white/30">
            No changes recorded yet.
          </p>
        ) : (
          <div className="mt-2 max-h-52 overflow-y-auto pr-1">
            {history.map((entry) => (
              <div
                key={entry.id}
                className="flex items-center gap-2.5 border-b border-white/[0.05] py-1.5 last:border-b-0"
              >
                <span className="chip shrink-0">{entry.kind.replace("_", " ")}</span>
                <span className="min-w-0 flex-1 truncate text-[11.5px] text-white/60">
                  {entry.summary}
                </span>
                <span className="shrink-0 font-mono text-[8.5px] text-dim">
                  {formatRelative(entry.at)}
                </span>
                {entry.undo != null && (
                  <button
                    type="button"
                    onClick={() =>
                      void run(
                        `undo-${entry.id}`,
                        () => api.undoHistory(entry.id),
                        "Change undone"
                      )
                    }
                    disabled={busy !== null}
                    className="shrink-0 rounded-md border border-white/[0.1] px-2 py-0.5 font-mono text-[8px] uppercase tracking-[0.08em] text-white/50 transition hover:border-white/[0.25] hover:text-white disabled:opacity-40"
                  >
                    {busy === `undo-${entry.id}` ? "..." : "Undo"}
                  </button>
                )}
              </div>
            ))}
          </div>
        )}
      </div>
    </section>
  );
}

function RefreshIcon() {
  return (
    <svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2">
      <path d="M21 12a9 9 0 1 1-2.6-6.4" />
      <path d="M21 3v6h-6" />
    </svg>
  );
}

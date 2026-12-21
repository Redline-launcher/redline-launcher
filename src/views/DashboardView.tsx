import {
  ChevronRight,
  Clock,
  Gamepad2,
  HardDrive,
  Loader2,
  Monitor,
  Plus,
  RefreshCw,
  Square,
  Zap,
} from "lucide-react";
import { useEffect, useState } from "react";
import CoverArt from "../components/CoverArt";
import Toggle from "../components/Toggle";
import { api } from "../lib/ipc";
import { formatBytes, formatDuration, formatRelative } from "../lib/format";
import { useStore } from "../lib/store";
import type { BoostSettings, Stats } from "../lib/types";

function errorMessage(err: unknown): string {
  if (typeof err === "string") return err;
  if (err instanceof Error) return err.message;
  return String(err);
}

function Metric({
  icon,
  label,
  value,
  hint,
}: {
  icon: React.ReactNode;
  label: string;
  value: string;
  hint: string;
}) {
  return (
    <div className="min-w-0 rounded-xl border border-white/[0.07] bg-panel px-4 py-3.5">
      <div className="flex items-center gap-1.5 font-mono text-[8px] uppercase tracking-[0.16em] text-dim">
        <span className="text-[#ff5d5d]">{icon}</span>
        {label}
      </div>
      <b className="mt-2 block truncate text-[22px] font-extrabold leading-none tracking-[-0.03em]">
        {value}
      </b>
      <small className="mt-2 block truncate text-[10px] text-dim">{hint}</small>
    </div>
  );
}

function Panel({
  title,
  tag,
  action,
  children,
}: {
  title: string;
  tag?: string;
  action?: React.ReactNode;
  children: React.ReactNode;
}) {
  return (
    <section className="flex min-h-0 flex-col rounded-[14px] border border-white/[0.07] bg-panel px-5 pb-4 pt-4">
      <div className="mb-3 flex items-center gap-2.5">
        <h3 className="text-[13px] font-bold tracking-[-0.01em] text-ink">{title}</h3>
        {tag && (
          <span className="font-mono text-[8.5px] uppercase tracking-[0.14em] text-dim">
            {tag}
          </span>
        )}
        {action && <div className="ml-auto">{action}</div>}
      </div>
      {children}
    </section>
  );
}

function StatusLine({
  label,
  value,
  tone = "muted",
}: {
  label: string;
  value: string;
  tone?: "muted" | "ok" | "warn";
}) {
  const toneClass =
    tone === "ok" ? "text-signal" : tone === "warn" ? "text-amber" : "text-muted";
  return (
    <div className="flex items-center justify-between border-b border-white/[0.05] py-2 font-mono text-[9.5px] uppercase tracking-[0.08em] text-dim last:border-b-0">
      <span>{label}</span>
      <b className={`flex min-w-0 items-center gap-1.5 truncate pl-3 font-medium ${toneClass}`}>
        <span
          className={`h-1 w-1 shrink-0 rounded-full ${
            tone === "ok"
              ? "bg-signal shadow-[0_0_6px_rgba(92,242,161,0.7)]"
              : tone === "warn"
                ? "bg-amber shadow-[0_0_6px_rgba(242,181,68,0.7)]"
                : "bg-line-2"
          }`}
        />
        <span className="truncate">{value}</span>
      </b>
    </div>
  );
}

export default function DashboardView() {
  const games = useStore((s) => s.games);
  const running = useStore((s) => s.running);
  const settings = useStore((s) => s.settings);
  const report = useStore((s) => s.report);
  const refreshGames = useStore((s) => s.refreshGames);
  const refreshReport = useStore((s) => s.refreshReport);
  const saveSettings = useStore((s) => s.saveSettings);
  const setView = useStore((s) => s.setView);
  const selectGame = useStore((s) => s.selectGame);
  const toast = useStore((s) => s.toast);

  const [stats, setStats] = useState<Stats | null>(null);
  const [busy, setBusy] = useState<"add" | "scan" | null>(null);

  useEffect(() => {
    let cancelled = false;
    api
      .getStats()
      .then((next) => {
        if (!cancelled) setStats(next);
      })
      .catch(() => {
        /* stats are informational */
      });
    return () => {
      cancelled = true;
    };
  }, [games]);

  const handleAdd = async () => {
    setBusy("add");
    try {
      const added = await api.addGameViaDialog();
      if (added) {
        await refreshGames();
        toast("success", `Added ${added.name}`);
      }
    } catch (err) {
      toast("error", errorMessage(err));
    } finally {
      setBusy(null);
    }
  };

  const handleScan = async () => {
    setBusy("scan");
    try {
      const summary = await api.scanSteam();
      toast(
        summary.added > 0 || summary.updated > 0 ? "success" : "info",
        `Added ${summary.added}, updated ${summary.updated}`
      );
      await refreshGames();
    } catch (err) {
      toast("error", errorMessage(err));
    } finally {
      setBusy(null);
    }
  };

  const handleStop = async (gameId: number) => {
    try {
      await api.stopGame(gameId);
    } catch (err) {
      toast("error", errorMessage(err));
    }
  };

  const setBoost = <K extends keyof BoostSettings>(key: K, value: BoostSettings[K]) => {
    if (!settings) return;
    void saveSettings({ ...settings, boost: { ...settings.boost, [key]: value } });
  };

  const runningEntries = Object.values(running);
  const runningGames = runningEntries
    .map((r) => ({ info: r, game: games.find((g) => g.id === r.game_id) }))
    .filter((entry) => entry.game);

  const adapters = report
    ? report.adapters.filter((a) => !a.is_software).map((a) => a.name)
    : [];

  const KEY_TOGGLES: Array<[keyof BoostSettings, string]> = [
    ["power_plan", "Power plan"],
    ["process_priority", "Priority"],
    ["gpu_binding", "GPU binding"],
    ["background_throttle", "Background throttle"],
  ];
  const enabledSteps = settings
    ? Object.entries(settings.boost).filter(
        ([key, value]) =>
          typeof value === "boolean" &&
          value &&
          !key.startsWith("throttle_") &&
          key !== "cache_before_launch"
      ).length
    : 0;

  const quickActions = [
    { label: "Add game", hint: "Pick an .exe", icon: Plus, onClick: () => void handleAdd() },
    { label: "Scan Steam", hint: "Find installed games", icon: RefreshCw, onClick: () => void handleScan() },
    { label: "Optimizer", hint: "Boost profile & caches", icon: Zap, onClick: () => setView("optimizer") },
    { label: "Stats", hint: "Playtime and sessions", icon: Clock, onClick: () => setView("stats") },
  ];

  return (
    <div className="flex flex-col gap-3.5 pb-6">
      <header className="mb-1 flex items-end gap-3">
        <div>
          <h1 className="text-2xl font-extrabold tracking-[-0.02em] text-ink">
            Dashboard
          </h1>
          <p className="mt-0.5 text-[11.5px] text-white/40">
            Your library and system at a glance.
          </p>
        </div>
        <div className="ml-auto flex items-center gap-2 font-mono text-[8.5px] uppercase tracking-[0.12em] text-dim">
          <span className="h-1.5 w-1.5 rounded-full bg-signal shadow-[0_0_8px_rgba(92,242,161,0.8)]" />
          Redline online
        </div>
      </header>

      <div className="grid grid-cols-2 gap-2.5 md:grid-cols-3 xl:grid-cols-5">
        <Metric
          icon={<Gamepad2 size={11} />}
          label="Library"
          value={String(games.length)}
          hint={`${games.filter((g) => g.favorite).length} favorites`}
        />
        <Metric
          icon={<Clock size={11} />}
          label="Playtime"
          value={formatDuration(stats?.total_playtime_seconds ?? 0)}
          hint={`${stats?.sessions ?? 0} sessions`}
        />
        <Metric
          icon={<Zap size={11} />}
          label="This week"
          value={formatDuration(stats?.last_7_days_seconds ?? 0)}
          hint={
            stats && stats.prev_7_days_seconds > 0
              ? `${stats.last_7_days_seconds >= stats.prev_7_days_seconds ? "+" : ""}${Math.round(
                  ((stats.last_7_days_seconds - stats.prev_7_days_seconds) /
                    stats.prev_7_days_seconds) *
                    100
                )}% vs last week`
              : "No playtime last week"
          }
        />
        <Metric
          icon={<Monitor size={11} />}
          label="Running"
          value={String(runningEntries.length)}
          hint={
            runningEntries.length > 0
              ? runningEntries.map((r) => games.find((g) => g.id === r.game_id)?.name ?? "Game").slice(0, 2).join(", ")
              : "Nothing running"
          }
        />
        <Metric
          icon={<HardDrive size={11} />}
          label="Storage"
          value={formatBytes(stats?.install_bytes ?? 0)}
          hint="Installed games"
        />
      </div>

      <div className="grid grid-cols-1 gap-3.5 xl:grid-cols-[1.2fr_1fr]">
        <div className="flex flex-col gap-3.5">
          <Panel title="Quick actions" tag="Launch">
            <div className="grid grid-cols-2 gap-2">
              {quickActions.map(({ label, hint, icon: Icon, onClick }) => (
                <button
                  key={label}
                  type="button"
                  onClick={onClick}
                  className="group flex items-center gap-3 rounded-lg border border-white/[0.07] bg-white/[0.02] px-3 py-2.5 text-left transition hover:border-white/[0.16] hover:bg-white/[0.05]"
                >
                  <span className="flex h-8 w-8 shrink-0 items-center justify-center rounded-md border border-white/[0.08] text-[#ff5d5d] transition group-hover:border-[#ff5d5d]/40">
                    {busy && ((label === "Add game" && busy === "add") || (label === "Scan Steam" && busy === "scan")) ? (
                      <Loader2 size={14} className="animate-spin" />
                    ) : (
                      <Icon size={14} />
                    )}
                  </span>
                  <span className="min-w-0 flex-1">
                    <span className="block truncate text-[12px] font-semibold text-ink">
                      {label}
                    </span>
                    <span className="block truncate text-[10px] text-dim">{hint}</span>
                  </span>
                  <ChevronRight size={13} className="shrink-0 text-white/20 transition group-hover:text-white/50" />
                </button>
              ))}
            </div>
          </Panel>

          <Panel
            title="Running now"
            tag={runningGames.length > 0 ? "Live" : "Idle"}
          >
            {runningGames.length === 0 ? (
              <p className="py-3 text-center text-[11.5px] text-white/30">
                No games running. Pick one from your library to launch.
              </p>
            ) : (
              <div className="flex flex-col">
                {runningGames.map(({ info, game }) => (
                  <div
                    key={info.game_id}
                    className="flex items-center gap-3 border-b border-white/[0.06] py-2 last:border-b-0"
                  >
                    <span className="h-8 w-8 overflow-hidden rounded-md border border-white/[0.08]">
                      {game && <CoverArt game={game} />}
                    </span>
                    <div className="min-w-0 flex-1">
                      <div className="truncate text-[12px] font-semibold text-ink">
                        {game?.name}
                        {info.boosted && (
                          <span className="ml-2 rounded-[3px] bg-[#ff5d5d]/15 px-1.5 py-0.5 font-mono text-[8px] uppercase tracking-[0.1em] text-[#ff5d5d]">
                            Boosted
                          </span>
                        )}
                      </div>
                      <div className="numeric font-mono text-[9px] text-dim">
                        {formatDuration(info.seconds)} · PID {info.pid}
                      </div>
                    </div>
                    <button
                      type="button"
                      onClick={() => void handleStop(info.game_id)}
                      className="flex items-center gap-1.5 rounded-md border border-[#4a1f22] bg-[#2a1113] px-2.5 py-1 font-mono text-[9px] uppercase tracking-[0.08em] text-[#ff9b9b] transition hover:border-[#6b2b30] hover:bg-[#351518]"
                    >
                      <Square size={9} />
                      Stop
                    </button>
                  </div>
                ))}
              </div>
            )}
          </Panel>
        </div>

        <div className="flex flex-col gap-3.5">
          <Panel
            title="Boost profile"
            tag={settings ? `${enabledSteps} steps on` : undefined}
            action={
              <button
                type="button"
                onClick={() => setView("optimizer")}
                className="font-mono text-[8.5px] uppercase tracking-[0.12em] text-dim transition hover:text-ink"
              >
                Open
              </button>
            }
          >
            {settings ? (
              <div className="flex flex-col">
                {KEY_TOGGLES.map(([key, label]) => (
                  <div
                    key={key}
                    className="flex items-center justify-between border-b border-white/[0.05] py-2 last:border-b-0"
                  >
                    <span className="text-[11.5px] text-white/55">{label}</span>
                    <Toggle
                      checked={Boolean(settings.boost[key])}
                      onChange={(v) => setBoost(key, v as never)}
                      label={label}
                    />
                  </div>
                ))}
              </div>
            ) : (
              <p className="py-3 text-center text-[11.5px] text-white/30">
                Loading settings...
              </p>
            )}
          </Panel>

          <Panel
            title="System"
            tag="Live"
            action={
              <button
                type="button"
                onClick={() => void refreshReport()}
                className="font-mono text-[8.5px] uppercase tracking-[0.12em] text-dim transition hover:text-ink"
              >
                Refresh
              </button>
            }
          >
            <StatusLine
              label="CPU"
              value={
                report
                  ? report.is_hybrid
                    ? `${report.pcore_count} P-cores · ${report.logical_cpus} logical`
                    : `${report.logical_cpus} logical CPUs`
                  : "Detecting..."
              }
            />
            <StatusLine
              label="GPU"
              value={adapters.length > 0 ? adapters.join(", ") : report ? "None found" : "Detecting..."}
            />
            <StatusLine
              label="HAGS"
              value={report ? report.hags : "Detecting..."}
              tone={report?.hags === "enabled" ? "ok" : report?.hags === "disabled" ? "warn" : "muted"}
            />
            <StatusLine
              label="Game Mode"
              value={report ? (report.game_mode ? "On" : "Off") : "Detecting..."}
              tone={report?.game_mode ? "ok" : "muted"}
            />
            <StatusLine
              label="Power plan"
              value={report?.active_power_plan ?? "Unknown"}
            />
            <StatusLine
              label="Admin helper"
              value={report?.helper_connected ? "Connected" : "Not connected"}
              tone={report?.helper_connected ? "ok" : "warn"}
            />
          </Panel>
        </div>
      </div>

      <Panel title="Recent sessions" tag="History">
        {!stats || stats.recent.length === 0 ? (
          <p className="py-3 text-center text-[11.5px] text-white/30">
            Playtime appears here after your first launch.
          </p>
        ) : (
          <div className="flex flex-col">
            {stats.recent.map((s, i) => (
              <button
                key={`${s.game_id}-${s.started_at}-${i}`}
                type="button"
                onClick={() => selectGame(s.game_id)}
                className="flex items-center gap-3 border-b border-white/[0.06] py-2 text-left last:border-b-0 hover:bg-white/[0.02]"
              >
                <span className="h-[26px] w-[26px] overflow-hidden rounded-md border border-white/[0.07]">
                  {(() => {
                    const game = games.find((g) => g.id === s.game_id);
                    return game ? <CoverArt game={game} /> : <span className="block h-full w-full bg-white/[0.05]" />;
                  })()}
                </span>
                <span className="text-[11.5px] font-semibold text-ink">{s.name}</span>
                <span className="font-mono text-[8.5px] tracking-[0.08em] text-dim">
                  {formatRelative(s.started_at)}
                </span>
                <span className="numeric ml-auto flex items-center gap-1.5 font-mono text-[9px] text-white/50">
                  <Clock size={10} className="text-white/25" />
                  {formatDuration(s.seconds)}
                </span>
              </button>
            ))}
          </div>
        )}
      </Panel>
    </div>
  );
}

import { BarChart3, Clock, Loader2 } from "lucide-react";
import { useEffect, useState } from "react";
import CoverArt from "../components/CoverArt";
import { api } from "../lib/ipc";
import { formatBytes, formatDuration, formatRelative } from "../lib/format";
import { useStore } from "../lib/store";
import type { Stats } from "../lib/types";

function Metric({
  label,
  value,
  hint,
  wide = false,
}: {
  label: string;
  value: React.ReactNode;
  hint: string;
  wide?: boolean;
}) {
  return (
    <div
      className={`min-w-0 rounded-xl border border-white/[0.07] bg-panel px-4 py-3.5 ${
        wide
          ? "bg-[radial-gradient(90%_130%_at_0%_0%,rgba(255,93,93,0.13),transparent_70%)]"
          : ""
      }`}
    >
      <span className="font-mono text-[8px] uppercase tracking-[0.16em] text-dim">
        {label}
      </span>
      <b className="mt-2 block truncate text-[23px] font-extrabold leading-none tracking-[-0.03em]">
        {value}
      </b>
      <small className="mt-2 block truncate text-[10px] text-dim">{hint}</small>
    </div>
  );
}

function Panel({
  title,
  tag,
  children,
}: {
  title: string;
  tag: string;
  children: React.ReactNode;
}) {
  return (
    <section className="rounded-[14px] border border-white/[0.07] bg-panel px-5 pb-5 pt-4">
      <div className="mb-3 flex items-baseline gap-2.5">
        <h3 className="text-[13px] font-bold tracking-[-0.01em] text-ink">{title}</h3>
        <span className="font-mono text-[8.5px] uppercase tracking-[0.14em] text-dim">
          {tag}
        </span>
      </div>
      {children}
    </section>
  );
}

export default function StatsView() {
  const games = useStore((s) => s.games);
  const toast = useStore((s) => s.toast);
  const [stats, setStats] = useState<Stats | null>(null);
  const [loading, setLoading] = useState(true);

  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    api
      .getStats()
      .then((next) => {
        if (!cancelled) setStats(next);
      })
      .catch((err) => {
        if (!cancelled) toast("error", typeof err === "string" ? err : String(err));
      })
      .finally(() => {
        if (!cancelled) setLoading(false);
      });
    return () => {
      cancelled = true;
    };
    // Recompute when the library changes (playtime, favorites, new games).
  }, [games, toast]);

  if (loading && !stats) {
    return (
      <div className="flex h-full items-center justify-center gap-3 text-[12px] text-white/40">
        <Loader2 size={15} className="animate-spin" />
        Loading stats...
      </div>
    );
  }

  if (!stats) {
    return (
      <div className="glass flex flex-col items-center gap-3 px-8 py-16 text-center">
        <BarChart3 size={26} className="text-white/30" />
        <p className="text-sm text-white/45">Stats could not be loaded.</p>
      </div>
    );
  }

  const byId = new Map(games.map((g) => [g.id, g]));
  const mostPlayed = stats.per_game[0];
  const maxGame = Math.max(...stats.per_game.map((g) => g.playtime_seconds), 1);
  const maxDay = Math.max(...stats.daily.map((d) => d.seconds), 1);
  const weekDelta =
    stats.prev_7_days_seconds > 0
      ? Math.round(
          ((stats.last_7_days_seconds - stats.prev_7_days_seconds) /
            stats.prev_7_days_seconds) *
            100
        )
      : null;

  return (
    <div className="flex flex-col gap-3.5 pb-6">
      <div className="mb-1 flex items-center gap-3">
        <h1 className="text-2xl font-extrabold tracking-[-0.02em] text-ink">Stats</h1>
        <span className="font-mono text-[9px] uppercase tracking-[0.12em] text-dim">
          All time
        </span>
      </div>

      <div className="grid grid-cols-2 gap-2.5 md:grid-cols-3 xl:grid-cols-6">
        <Metric
          wide
          label="Total playtime"
          value={formatDuration(stats.total_playtime_seconds)}
          hint={`Across ${stats.games} games · ${stats.sessions} sessions`}
        />
        <Metric
          label="Most played"
          value={mostPlayed?.name ?? "-"}
          hint={
            mostPlayed
              ? `${formatDuration(mostPlayed.playtime_seconds)} · ${
                  stats.total_playtime_seconds > 0
                    ? Math.round(
                        (mostPlayed.playtime_seconds /
                          stats.total_playtime_seconds) *
                          100
                      )
                    : 0
                }% of total`
              : "No games yet"
          }
        />
        <Metric
          label="Avg session"
          value={formatDuration(stats.avg_session_seconds)}
          hint={`Longest ${formatDuration(stats.longest_session_seconds)}`}
        />
        <Metric
          label="This week"
          value={formatDuration(stats.last_7_days_seconds)}
          hint={
            weekDelta === null
              ? "No playtime last week"
              : `${weekDelta >= 0 ? "+" : ""}${weekDelta}% vs last week`
          }
        />
        <Metric
          label="Library size"
          value={formatBytes(stats.install_bytes)}
          hint={`${stats.games} games installed`}
        />
        <Metric
          label="Favorites"
          value={String(stats.favorites)}
          hint={`of ${stats.games} games`}
        />
      </div>

      <div className="grid grid-cols-1 gap-3.5 xl:grid-cols-[1.35fr_1fr]">
        <Panel title="Playtime by game" tag="All time">
          {stats.per_game.length === 0 ? (
            <p className="py-6 text-center text-xs text-white/30">
              Add a game to see playtime here.
            </p>
          ) : (
            <div className="flex flex-col">
              {stats.per_game.map((g) => {
                const game = byId.get(g.game_id);
                const pct = Math.round((g.playtime_seconds / maxGame) * 100);
                return (
                  <div
                    key={g.game_id}
                    className="grid grid-cols-[28px_130px_1fr_58px] items-center gap-3 py-[7px]"
                  >
                    <span className="h-7 w-7 overflow-hidden rounded-md border border-white/[0.07]">
                      {game ? <CoverArt game={game} /> : <span className="block h-full w-full bg-white/[0.05]" />}
                    </span>
                    <span className="truncate text-[11.5px] font-semibold text-ink">
                      {g.name}
                    </span>
                    <span className="h-1.5 overflow-hidden rounded-full bg-white/[0.055]">
                      <span
                        className="block h-full rounded-full bg-gradient-to-r from-[#ff5d5d] to-[#ff8a5c]"
                        style={{ width: `${pct}%` }}
                      />
                    </span>
                    <span className="numeric text-right font-mono text-[9.5px] text-white/50">
                      {formatDuration(g.playtime_seconds)}
                    </span>
                  </div>
                );
              })}
            </div>
          )}
        </Panel>

        <Panel title="Activity" tag="Last 14 days">
          <div className="flex h-[132px] items-end gap-1.5 pt-1.5">
            {stats.daily.map((d) => {
              const h = Math.max(3, Math.round((d.seconds / maxDay) * 100));
              const hot = d.seconds === maxDay && d.seconds > 0;
              return (
                <span
                  key={d.date}
                  title={`${d.date}: ${formatDuration(d.seconds)}`}
                  className={`min-h-[3px] flex-1 rounded-t-[3px] transition-colors ${
                    hot
                      ? "bg-gradient-to-b from-[#ff5d5d] to-[#ff5d5d]/20"
                      : "bg-[#ff5d5d]/[0.28] hover:bg-[#ff5d5d]"
                  }`}
                  style={{ height: `${h}%` }}
                />
              );
            })}
          </div>
          <div className="mt-2 flex justify-between font-mono text-[8px] uppercase tracking-[0.1em] text-dim">
            <span>{stats.daily[0]?.date.slice(5)}</span>
            <span>Today</span>
          </div>
        </Panel>
      </div>

      <Panel title="Recently played" tag="Sessions">
        {stats.recent.length === 0 ? (
          <p className="py-4 text-center text-xs text-white/30">
            No sessions recorded yet.
          </p>
        ) : (
          <div className="flex flex-col">
            {stats.recent.map((s, i) => {
              const game = byId.get(s.game_id);
              return (
                <div
                  key={`${s.game_id}-${s.started_at}-${i}`}
                  className="flex items-center gap-3 border-b border-white/[0.06] py-2 last:border-b-0"
                >
                  <span className="h-[30px] w-[30px] overflow-hidden rounded-md border border-white/[0.07]">
                    {game ? <CoverArt game={game} /> : <span className="block h-full w-full bg-white/[0.05]" />}
                  </span>
                  <span className="text-[12px] font-semibold text-ink">{s.name}</span>
                  <span className="ml-1 font-mono text-[8.5px] tracking-[0.08em] text-dim">
                    {formatRelative(s.started_at)}
                  </span>
                  <span className="numeric ml-auto flex items-center gap-1.5 font-mono text-[9.5px] text-white/50">
                    <Clock size={11} className="text-white/30" />
                    {formatDuration(s.seconds)}
                  </span>
                </div>
              );
            })}
          </div>
        )}
      </Panel>
    </div>
  );
}

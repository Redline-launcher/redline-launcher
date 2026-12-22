import { AnimatePresence, motion } from "framer-motion";
import {
  Gamepad2,
  Loader2,
  Plus,
  RefreshCw,
  Search,
  SearchX,
  Square,
  Star,
} from "lucide-react";
import { useMemo, useState } from "react";
import CoverArt from "../components/CoverArt";
import EmptyState from "../components/EmptyState";
import GameCard from "../components/GameCard";
import { api } from "../lib/ipc";
import { formatBytes, formatDuration, formatRelative } from "../lib/format";
import { selectGames } from "../lib/select";
import { useStore } from "../lib/store";
import type { Game } from "../lib/types";

function errorMessage(err: unknown): string {
  if (typeof err === "string") return err;
  if (err instanceof Error) return err.message;
  return String(err);
}

function StatChip({ label, value }: { label: string; value: string }) {
  return (
    <span className="inline-flex items-center gap-1.5 rounded-md border border-white/[0.08] bg-white/[0.03] px-2 py-1 font-mono text-[8.5px] uppercase tracking-[0.1em]">
      <span className="text-white/25">{label}</span>
      <span className="text-white/70">{value}</span>
    </span>
  );
}

interface LibraryViewProps {
  favoritesOnly?: boolean;
}

export default function LibraryView({ favoritesOnly = false }: LibraryViewProps) {
  const games = useStore((s) => s.games);
  const running = useStore((s) => s.running);
  const launching = useStore((s) => s.launching);
  const search = useStore((s) => s.search);
  const sort = useStore((s) => s.sort);
  const setSearch = useStore((s) => s.setSearch);
  const setLaunching = useStore((s) => s.setLaunching);
  const refreshGames = useStore((s) => s.refreshGames);
  const selectGame = useStore((s) => s.selectGame);
  const resetCacheFlow = useStore((s) => s.resetCacheFlow);
  const toast = useStore((s) => s.toast);

  const [adding, setAdding] = useState(false);
  const [scanning, setScanning] = useState(false);

  const result = useMemo(
    () => selectGames(games, { favoritesOnly, search, sort }),
    [games, favoritesOnly, search, sort]
  );

  const totalSeconds = games.reduce((sum, g) => sum + g.playtime_seconds, 0);
  const featured = result.find((g) => running[g.id]) ?? result[0] ?? null;
  const featuredRunning = featured ? running[featured.id] : undefined;
  const featuredLaunching = featured ? launching === featured.id : false;
  // The featured game is the hero; keep it out of the grid so it appears once.
  const others = featured ? result.filter((g) => g.id !== featured.id) : result;
  const favoritesCount = games.filter((g) => g.favorite).length;

  const handleAdd = async () => {
    setAdding(true);
    try {
      const added = await api.addGameViaDialog();
      if (added) {
        await refreshGames();
        toast("success", `Added ${added.name}`);
      }
    } catch (err) {
      toast("error", errorMessage(err));
    } finally {
      setAdding(false);
    }
  };

  const handleScanSteam = async () => {
    setScanning(true);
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
      setScanning(false);
    }
  };

  const handleBoost = async (game: Game) => {
    const occupied = Object.values(running).find(
      (r) => r.game_id !== game.id && r.boosted
    );
    if (occupied) {
      const other = games.find((g) => g.id === occupied.game_id);
      toast(
        "error",
        `${other?.name ?? "Another game"} is already running with a boost active - stop it first`
      );
      return;
    }
    setLaunching(game.id);
    try {
      await api.boostAndLaunch(game.id);
    } catch (err) {
      setLaunching(null);
      const message = errorMessage(err);
      toast(message === "launch cancelled" ? "info" : "error", message);
      resetCacheFlow();
    }
  };

  const handleStop = async (game: Game) => {
    try {
      await api.stopGame(game.id);
    } catch (err) {
      toast("error", errorMessage(err));
    }
  };

  const toggleFavorite = async (game: Game) => {
    try {
      await api.updateGame(game.id, { favorite: !game.favorite });
      await refreshGames();
    } catch (err) {
      toast("error", errorMessage(err));
    }
  };

  return (
    <div className="flex flex-col gap-3.5 pb-6">
      <header className="mb-1 flex flex-wrap items-center gap-3.5">
        <h1 className="text-2xl font-extrabold tracking-[-0.02em] text-ink">
          {favoritesOnly ? "Favorites" : "Library"}
        </h1>
        <span className="font-mono text-[10px] uppercase tracking-[0.1em] text-dim">
          {String(games.length).padStart(2, "0")} games · {formatDuration(totalSeconds)} played
        </span>
        <div className="ml-auto flex flex-wrap items-center gap-2.5">
          <label className="flex h-9 w-60 items-center gap-2 rounded-lg border border-white/[0.08] bg-white/[0.03] px-3 text-white/30 transition focus-within:border-white/[0.2]">
            <Search size={13} className="shrink-0" />
            <input
              type="search"
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              placeholder="Search your games"
              aria-label="Search games"
              className="min-w-0 flex-1 bg-transparent text-[12.5px] text-ink outline-none placeholder:text-white/25"
            />
          </label>
          <button
            type="button"
            aria-label="Scan Steam library"
            title="Scan Steam library"
            onClick={() => void handleScanSteam()}
            disabled={scanning}
            className="flex h-9 w-9 items-center justify-center rounded-lg border border-white/[0.1] text-white/50 transition hover:border-white/[0.2] hover:text-white disabled:opacity-40"
          >
            {scanning ? (
              <Loader2 size={14} className="animate-spin" />
            ) : (
              <RefreshCw size={14} />
            )}
          </button>
          <button
            type="button"
            className="h-9 rounded-lg bg-[#ff5d5d] px-4 text-[12px] font-extrabold text-[#1c0808] shadow-[0_10px_24px_-10px_rgba(255,93,93,0.6)] transition hover:-translate-y-px hover:bg-[#ff7373] disabled:opacity-40"
            onClick={() => void handleAdd()}
            disabled={adding}
          >
            <span className="flex items-center gap-1.5">
              {adding ? (
                <Loader2 size={13} className="animate-spin" />
              ) : (
                <Plus size={13} strokeWidth={2.4} />
              )}
              Add game
            </span>
          </button>
        </div>
      </header>

      {games.length === 0 ? (
        <EmptyState
          icon={Gamepad2}
          title="No games yet"
          message="Add a game executable from your PC or scan your Steam library. Redline keeps them organized and boosts your PC before launch."
        >
          <button
            type="button"
            className="btn-primary"
            onClick={() => void handleAdd()}
            disabled={adding}
          >
            {adding ? <Loader2 size={15} className="animate-spin" /> : <Plus size={15} />}
            Add game
          </button>
          <button
            type="button"
            className="btn-secondary"
            onClick={() => void handleScanSteam()}
            disabled={scanning}
          >
            {scanning ? <Loader2 size={15} className="animate-spin" /> : <RefreshCw size={15} />}
            Scan Steam
          </button>
        </EmptyState>
      ) : (
        <>
          {featured && (
            <section className="relative overflow-hidden rounded-2xl border border-white/[0.08] bg-[#0c0e14]">
              {/* Backdrop: soft brand glow + fine grid, no flat gradient card */}
              <div className="pointer-events-none absolute inset-0">
                <div className="absolute -right-20 -top-32 h-[460px] w-[460px] rounded-full bg-[radial-gradient(circle,rgba(255,93,93,0.5),transparent_65%)] opacity-30 blur-3xl" />
                <div className="absolute inset-0 [background-image:linear-gradient(rgba(255,255,255,0.025)_1px,transparent_1px),linear-gradient(90deg,rgba(255,255,255,0.025)_1px,transparent_1px)] [background-size:32px_32px]" />
                <div className="absolute inset-0 bg-gradient-to-r from-[#0c0e14] via-[#0c0e14]/65 to-transparent" />
              </div>

              <div className="relative flex items-center gap-8 px-8 py-7">
                <div className="relative h-[196px] w-[196px] shrink-0 overflow-hidden rounded-[26px] border border-white/[0.16] shadow-[0_40px_70px_-30px_rgba(0,0,0,0.9),0_0_70px_-20px_rgba(255,93,93,0.5)]">
                  <CoverArt game={featured} />
                  <span className="numeric absolute left-3 top-3 rounded-sm bg-black/40 px-1 py-0.5 font-mono text-[8px] uppercase tracking-[0.16em] text-white/55">
                    {String(featured.id).padStart(2, "0")}
                  </span>
                </div>

                <div className="min-w-0 flex-1">
                  <div className="flex items-center gap-2.5 font-mono text-[9px] uppercase tracking-[0.18em] text-[#ff5d5d]">
                    <span
                      className={`h-1.5 w-1.5 rounded-full ${
                        featuredRunning
                          ? "bg-signal shadow-[0_0_8px_rgba(92,242,161,0.8)]"
                          : "bg-[#ff5d5d] shadow-[0_0_8px_rgba(255,93,93,0.8)]"
                      }`}
                    />
                    {featuredRunning ? "Now playing" : "Continue playing"}
                  </div>

                  <h2 className="mt-2.5 truncate text-[clamp(30px,4vw,46px)] font-extrabold leading-[0.95] tracking-[-0.03em] text-ink">
                    {featured.name}
                  </h2>

                  <div className="mt-4 flex flex-wrap items-center gap-1.5">
                    <StatChip
                      label="Playtime"
                      value={formatDuration(featured.playtime_seconds)}
                    />
                    <StatChip label="Size" value={formatBytes(featured.install_size)} />
                    <StatChip
                      label="Source"
                      value={featured.source === "steam" ? "Steam" : "Local"}
                    />
                    <StatChip
                      label="Last played"
                      value={formatRelative(featured.last_played)}
                    />
                  </div>

                  <div className="mt-6 flex flex-wrap items-center gap-2.5">
                    {featuredRunning ? (
                      <button
                        type="button"
                        className="inline-flex h-11 items-center gap-2 rounded-xl border border-transparent bg-[#ff5d5d] px-7 text-[13px] font-extrabold text-[#1c0808] transition hover:bg-[#ff7373]"
                        onClick={() => void handleStop(featured)}
                      >
                        <Square size={12} />
                        Stop
                      </button>
                    ) : (
                      <button
                        type="button"
                        className="inline-flex h-11 items-center gap-2 rounded-xl border border-transparent bg-[#ff5d5d] px-7 text-[13px] font-extrabold text-[#1c0808] shadow-[0_14px_30px_-12px_rgba(255,93,93,0.75)] transition hover:-translate-y-px hover:bg-[#ff7373] disabled:opacity-40"
                        onClick={() => void handleBoost(featured)}
                        disabled={launching !== null}
                      >
                        {featuredLaunching ? (
                          <Loader2 size={14} className="animate-spin" />
                        ) : (
                          <span className="text-[11px]">▶</span>
                        )}
                        Play
                      </button>
                    )}
                    <button
                      type="button"
                      className="inline-flex h-11 items-center rounded-xl border border-white/[0.14] bg-white/[0.05] px-6 text-[13px] font-bold text-ink transition hover:bg-white/[0.1]"
                      onClick={() => selectGame(featured.id)}
                    >
                      Details
                    </button>
                    <button
                      type="button"
                      aria-label={
                        featured.favorite
                          ? `Remove ${featured.name} from favorites`
                          : `Add ${featured.name} to favorites`
                      }
                      aria-pressed={featured.favorite}
                      onClick={() => void toggleFavorite(featured)}
                      className={`inline-flex h-11 w-11 items-center justify-center rounded-xl border border-white/[0.12] bg-white/[0.03] transition hover:bg-white/[0.08] ${
                        featured.favorite ? "text-[#ff5d5d]" : "text-white/35"
                      }`}
                    >
                      <Star size={15} className={featured.favorite ? "fill-current" : ""} />
                    </button>
                  </div>
                </div>

                <div className="hidden w-36 shrink-0 flex-col justify-center gap-5 self-stretch border-l border-white/[0.06] pl-6 xl:flex">
                  {[
                    ["Library", String(games.length).padStart(2, "0")],
                    ["Total time", formatDuration(totalSeconds)],
                    ["Favorites", String(favoritesCount).padStart(2, "0")],
                  ].map(([label, value]) => (
                    <div key={label} className="text-right">
                      <div className="font-mono text-[8px] uppercase tracking-[0.16em] text-white/30">
                        {label}
                      </div>
                      <div className="numeric mt-1 text-[20px] font-extrabold leading-none tracking-[-0.03em] text-ink">
                        {value}
                      </div>
                    </div>
                  ))}
                </div>
              </div>

              <div className="relative flex items-center gap-4 border-t border-white/[0.06] px-8 py-2.5 font-mono text-[8.5px] uppercase tracking-[0.12em] text-white/30">
                <span>G-{String(featured.id).padStart(3, "0")}</span>
                <span className="min-w-0 flex-1 truncate normal-case tracking-normal" title={featured.exe_path}>
                  {featured.exe_path}
                </span>
                <span>{featured.favorite ? "Favorite" : "Not favorite"}</span>
              </div>
            </section>
          )}

          {result.length === 0 ? (
            favoritesOnly && search.trim() === "" ? (
              <EmptyState
                compact
                icon={Star}
                title="No favorites yet"
                message="Star a game in your library to keep it one click away here and in the tray menu."
              />
            ) : (
              <EmptyState
                compact
                icon={SearchX}
                title="No matches"
                message="No games match your search. Try a different name."
              />
            )
          ) : (
            others.length > 0 && (
              <Shelf title="All games" tag={String(others.length).padStart(2, "0")}>
                <AnimatePresence mode="popLayout">
                  {others.map((game) => (
                    <GameCard
                      key={game.id}
                      game={game}
                      running={Boolean(running[game.id])}
                      onOpen={selectGame}
                      onToggleFavorite={(g) => void toggleFavorite(g)}
                      onPlay={(g) => void handleBoost(g)}
                    />
                  ))}
                </AnimatePresence>
              </Shelf>
            )
          )}
        </>
      )}
    </div>
  );
}

function Shelf({
  title,
  tag,
  children,
}: {
  title: string;
  tag: string;
  children: React.ReactNode;
}) {
  return (
    <section className="mt-2">
      <div className="mb-3 flex items-baseline gap-2.5">
        <h3 className="text-sm font-bold tracking-[-0.01em] text-ink">{title}</h3>
        <span className="font-mono text-[9px] uppercase tracking-[0.12em] text-dim">
          {tag}
        </span>
      </div>
      <motion.div
        layout
        className="grid grid-cols-[repeat(auto-fill,minmax(196px,1fr))] gap-3"
      >
        {children}
      </motion.div>
    </section>
  );
}

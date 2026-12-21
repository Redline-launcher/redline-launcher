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
  Zap,
} from "lucide-react";
import { useMemo, useState } from "react";
import CoverArt from "../components/CoverArt";
import EmptyState from "../components/EmptyState";
import GameCard from "../components/GameCard";
import { api } from "../lib/ipc";
import { formatBytes, formatDuration } from "../lib/format";
import { selectGames } from "../lib/select";
import { useStore } from "../lib/store";
import type { Game } from "../lib/types";

function errorMessage(err: unknown): string {
  if (typeof err === "string") return err;
  if (err instanceof Error) return err.message;
  return String(err);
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
  const recent = useMemo(
    () =>
      [...result]
        .sort((a, b) => (b.last_played ?? 0) - (a.last_played ?? 0))
        .slice(0, 4),
    [result]
  );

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

  const handleLaunch = async (game: Game) => {
    setLaunching(game.id);
    try {
      await api.launchGame(game.id);
    } catch (err) {
      setLaunching(null);
      toast("error", errorMessage(err));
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
            <section className="relative flex min-h-[250px] items-center gap-7 overflow-hidden rounded-2xl border border-white/[0.07] bg-[radial-gradient(80%_130%_at_88%_10%,rgba(255,93,93,0.26),transparent_62%),linear-gradient(120deg,#1a1420,#0b0d12_70%)] px-9 py-7">
              <div className="relative h-[168px] w-[168px] shrink-0 overflow-hidden rounded-[22px] border border-white/[0.14] shadow-[0_30px_60px_-20px_rgba(0,0,0,0.8),0_0_70px_-18px_rgba(255,93,93,0.45)]">
                <CoverArt game={featured} />
              </div>
              <div className="min-w-0 flex-1">
                <div className="font-mono text-[9px] uppercase tracking-[0.18em] text-[#ff5d5d]">
                  {featuredRunning ? "Now playing" : "Continue playing"}
                </div>
                <h2 className="mt-2 truncate text-[38px] font-extrabold leading-none tracking-[-0.025em] text-ink">
                  {featured.name}
                </h2>
                <div className="numeric mt-3 flex flex-wrap items-center gap-2.5 font-mono text-[9.5px] uppercase tracking-[0.12em] text-white/50">
                  <span>{formatDuration(featured.playtime_seconds)} played</span>
                  <i className="h-[3px] w-[3px] rounded-full bg-white/25" />
                  <span>{formatBytes(featured.install_size)}</span>
                  <i className="h-[3px] w-[3px] rounded-full bg-white/25" />
                  <span>{featured.source === "steam" ? "Steam" : "Local"}</span>
                </div>
                <div className="mt-6 flex flex-wrap items-center gap-2.5">
                  {featuredRunning ? (
                    <button
                      type="button"
                      className="inline-flex h-[38px] items-center gap-2 rounded-lg border border-transparent bg-[#ff5d5d] px-5 text-[12.5px] font-bold text-[#1c0808] transition hover:bg-[#ff7373]"
                      onClick={() => void handleStop(featured)}
                    >
                      <Square size={12} />
                      Stop
                    </button>
                  ) : (
                    <>
                      <button
                        type="button"
                        className="inline-flex h-[38px] items-center gap-2 rounded-lg border border-transparent bg-[#ff5d5d] px-5 text-[12.5px] font-bold text-[#1c0808] shadow-[0_12px_26px_-12px_rgba(255,93,93,0.7)] transition hover:-translate-y-px hover:bg-[#ff7373]"
                        onClick={() => void handleLaunch(featured)}
                        disabled={launching !== null}
                      >
                        {featuredLaunching ? (
                          <Loader2 size={13} className="animate-spin" />
                        ) : (
                          <span className="text-[10px]">▶</span>
                        )}
                        Play
                      </button>
                      <button
                        type="button"
                        className="inline-flex h-[38px] items-center gap-2 rounded-lg border border-white/[0.14] bg-white/[0.05] px-5 text-[12.5px] font-bold text-ink transition hover:bg-white/[0.1] disabled:opacity-40"
                        onClick={() => void handleBoost(featured)}
                        disabled={launching !== null}
                      >
                        <Zap size={13} />
                        Boost &amp; Launch
                      </button>
                    </>
                  )}
                  <button
                    type="button"
                    className="inline-flex h-[38px] items-center rounded-lg border border-white/[0.14] bg-white/[0.05] px-5 text-[12.5px] font-bold text-ink transition hover:bg-white/[0.1]"
                    onClick={() => selectGame(featured.id)}
                  >
                    Details
                  </button>
                </div>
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
            <>
              <Shelf title="Jump back in" tag="Recent">
                {recent.map((game) => (
                  <GameCard
                    key={game.id}
                    game={game}
                    running={Boolean(running[game.id])}
                    onOpen={selectGame}
                    onToggleFavorite={(g) => void toggleFavorite(g)}
                  />
                ))}
              </Shelf>

              <Shelf title="All games" tag={String(result.length).padStart(2, "0")}>
                <AnimatePresence mode="popLayout">
                  {result.map((game) => (
                    <GameCard
                      key={game.id}
                      game={game}
                      running={Boolean(running[game.id])}
                      onOpen={selectGame}
                      onToggleFavorite={(g) => void toggleFavorite(g)}
                    />
                  ))}
                </AnimatePresence>
              </Shelf>
            </>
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

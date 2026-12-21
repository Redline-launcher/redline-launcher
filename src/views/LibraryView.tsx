import { Gamepad2, Loader2, Plus, RefreshCw, Search, Square, Zap } from "lucide-react";
import { useMemo, useState } from "react";
import CoverArt from "../components/CoverArt";
import EmptyState from "../components/EmptyState";
import Toggle from "../components/Toggle";
import { api } from "../lib/ipc";
import { formatBytes, formatDuration } from "../lib/format";
import { selectGames } from "../lib/select";
import { useStore } from "../lib/store";
import type { BoostSettings, Game, SortKey } from "../lib/types";

const SORT_OPTIONS: Array<{ value: SortKey; label: string }> = [
  { value: "name", label: "Name" },
  { value: "playtime", label: "Playtime" },
  { value: "size", label: "Size" },
  { value: "added", label: "Recently added" },
  { value: "last_played", label: "Last played" },
];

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
  const settings = useStore((s) => s.settings);
  const launching = useStore((s) => s.launching);
  const search = useStore((s) => s.search);
  const sort = useStore((s) => s.sort);
  const setSearch = useStore((s) => s.setSearch);
  const setSort = useStore((s) => s.setSort);
  const setLaunching = useStore((s) => s.setLaunching);
  const setView = useStore((s) => s.setView);
  const refreshGames = useStore((s) => s.refreshGames);
  const selectGame = useStore((s) => s.selectGame);
  const saveSettings = useStore((s) => s.saveSettings);
  const resetCacheFlow = useStore((s) => s.resetCacheFlow);
  const toast = useStore((s) => s.toast);

  const [adding, setAdding] = useState(false);
  const [scanning, setScanning] = useState(false);
  const [heroId, setHeroId] = useState<number | null>(null);

  const result = useMemo(
    () => selectGames(games, { favoritesOnly, search, sort }),
    [games, favoritesOnly, search, sort]
  );
  const hero = result.find((g) => g.id === heroId) ?? result[0] ?? null;
  const heroRunning = hero ? running[hero.id] : undefined;
  const heroLaunching = hero ? launching === hero.id : false;

  const handleAdd = async () => {
    setAdding(true);
    try {
      const added = await api.addGameViaDialog();
      if (added) {
        await refreshGames();
        setHeroId(added.id);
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

  const setBoost = <K extends keyof BoostSettings>(key: K, value: BoostSettings[K]) => {
    if (!settings) return;
    void saveSettings({ ...settings, boost: { ...settings.boost, [key]: value } });
  };

  const title = favoritesOnly ? "Favorites" : "Library";

  return (
    <div className="flex h-full min-h-0 flex-col">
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
          <div className="grid min-h-0 flex-1 grid-cols-[300px_1fr] gap-10">
            {/* Mini list */}
            <div className="flex min-h-0 flex-col">
              <div className="mb-3 flex items-center justify-between gap-2">
                <span className="label">
                  {title} / {String(result.length).padStart(2, "0")}
                </span>
                <div className="flex items-center gap-1">
                  <button
                    type="button"
                    aria-label="Add game"
                    title="Add game"
                    onClick={() => void handleAdd()}
                    disabled={adding}
                    className="flex h-7 w-7 items-center justify-center rounded-md text-white/30 transition hover:bg-white/[0.06] hover:text-white disabled:opacity-40"
                  >
                    {adding ? <Loader2 size={13} className="animate-spin" /> : <Plus size={14} />}
                  </button>
                  <select
                    value={sort}
                    onChange={(e) => setSort(e.target.value as SortKey)}
                    aria-label="Sort games"
                    className="-mr-1 cursor-pointer appearance-none bg-transparent pr-1 font-mono text-[8.5px] uppercase tracking-[0.14em] text-white/30 outline-none transition hover:text-white/60"
                  >
                    {SORT_OPTIONS.map((opt) => (
                      <option key={opt.value} value={opt.value} className="bg-panel text-ink">
                        {opt.label}
                      </option>
                    ))}
                  </select>
                </div>
              </div>

              <label className="mb-3 flex h-9 items-center gap-2 rounded-lg border border-white/[0.08] bg-white/[0.03] px-3 text-white/30 transition focus-within:border-white/[0.22]">
                <Search size={13} className="shrink-0" />
                <input
                  type="search"
                  value={search}
                  onChange={(e) => setSearch(e.target.value)}
                  placeholder="Search games"
                  aria-label="Search games"
                  className="min-w-0 flex-1 bg-transparent text-[12.5px] text-ink outline-none placeholder:text-white/25"
                />
              </label>

              <div className="min-h-0 flex-1 overflow-y-auto pr-1.5">
                {result.length === 0 ? (
                  <p className="px-3 py-6 text-center text-[12px] text-white/30">
                    {favoritesOnly && search.trim() === ""
                      ? "No favorites yet. Star a game to pin it here."
                      : "No games match your search."}
                  </p>
                ) : (
                  result.map((game) => {
                    const active = hero?.id === game.id;
                    const isRunning = Boolean(running[game.id]);
                    return (
                      <button
                        key={game.id}
                        type="button"
                        onClick={() => setHeroId(game.id)}
                        onDoubleClick={() => selectGame(game.id)}
                        className={`relative mb-1 flex w-full items-center gap-3 rounded-lg py-2 pl-3.5 pr-2.5 text-left transition ${
                          active
                            ? "bg-white/[0.055] text-white"
                            : "text-white/50 hover:bg-white/[0.035] hover:text-white"
                        }`}
                      >
                        <span
                          className={`absolute bottom-3 left-0 top-3 w-0.5 rounded-full transition ${
                            active ? "bg-white shadow-[0_0_14px_rgba(255,255,255,0.5)]" : "bg-transparent"
                          }`}
                        />
                        <span className="h-[34px] w-[34px] shrink-0 overflow-hidden rounded-md border border-white/[0.08]">
                          <CoverArt game={game} />
                        </span>
                        <span className="min-w-0 flex-1">
                          <b className="block truncate text-[12.5px] font-semibold">
                            {game.name}
                          </b>
                          <span className="numeric mt-0.5 block text-[8.5px] uppercase tracking-[0.08em] text-white/25">
                            {formatDuration(game.playtime_seconds)} · {formatBytes(game.install_size)}
                          </span>
                        </span>
                        {isRunning && (
                          <span className="h-1.5 w-1.5 shrink-0 rounded-full bg-signal shadow-[0_0_8px_rgba(124,242,168,0.8)]" />
                        )}
                      </button>
                    );
                  })
                )}
              </div>
            </div>

            {/* Hero */}
            <div className="flex min-h-0 min-w-0 items-center gap-8 pb-4">
              {hero ? (
                <>
                  <div className="relative aspect-square w-[clamp(200px,25vw,280px)] shrink-0 overflow-hidden rounded-[18px] border border-white/[0.16] shadow-[0_50px_90px_-40px_rgba(0,0,0,0.9),0_0_90px_-20px_rgba(120,140,255,0.35)]">
                    <CoverArt game={hero} />
                    <span className="numeric absolute left-4 top-4 text-[8.5px] uppercase tracking-[0.18em] text-white/50">
                      {String(hero.id).padStart(2, "0")} / {hero.source}
                    </span>
                  </div>
                  <div className="min-w-0 flex-1">
                    <h1 className="truncate text-[clamp(26px,3.2vw,42px)] font-light leading-[1.05] tracking-[-0.01em] text-ink">
                      {hero.name}
                    </h1>
                    <div className="numeric mt-3.5 flex flex-wrap items-center gap-2.5 text-[9px] uppercase tracking-[0.14em] text-white/40">
                      <span>{formatDuration(hero.playtime_seconds)} played</span>
                      <i className="h-0.5 w-0.5 rounded-full bg-white/25" />
                      <span>{formatBytes(hero.install_size)}</span>
                      <i className="h-0.5 w-0.5 rounded-full bg-white/25" />
                      <span>{hero.source === "steam" ? "Steam" : "Local"}</span>
                    </div>
                    <div className="mt-6 flex flex-wrap items-center gap-2.5">
                      {heroRunning ? (
                        <button
                          type="button"
                          className="btn-primary"
                          onClick={() => void handleStop(hero)}
                        >
                          <Square size={12} />
                          Stop
                        </button>
                      ) : (
                        <>
                          <button
                            type="button"
                            className="btn-primary"
                            onClick={() => void handleLaunch(hero)}
                            disabled={launching !== null}
                          >
                            {heroLaunching ? (
                              <Loader2 size={14} className="animate-spin" />
                            ) : null}
                            Play
                          </button>
                          <button
                            type="button"
                            className="btn-secondary"
                            onClick={() => void handleBoost(hero)}
                            disabled={launching !== null}
                          >
                            <Zap size={13} />
                            Boost &amp; Launch
                          </button>
                        </>
                      )}
                      <button
                        type="button"
                        className="btn-secondary"
                        onClick={() => selectGame(hero.id)}
                      >
                        Details
                      </button>
                    </div>
                    <p className="mt-5 max-w-[440px] text-[12.5px] leading-relaxed text-white/40">
                      {hero.description.trim() ||
                        "No description yet. Open Details to add one, launch arguments, and extra cache folders."}
                    </p>
                  </div>
                </>
              ) : (
                <p className="text-[12.5px] text-white/30">Select a game.</p>
              )}
            </div>
          </div>

          {/* Optimizer strip */}
          {settings && (
            <section
              aria-label="Optimizer"
              className="mt-4 flex flex-wrap items-center gap-x-9 gap-y-3 border-t border-white/[0.08] pt-4"
            >
              <div className="flex flex-col gap-0.5">
                <b className="text-[11px] font-semibold uppercase tracking-[0.16em] text-ink">
                  Optimizer
                </b>
                <span className="numeric text-[8.5px] uppercase tracking-[0.12em] text-white/25">
                  Boost profile
                </span>
              </div>

              {(
                [
                  ["power_plan", "Power plan"],
                  ["process_priority", "Priority"],
                  ["gpu_binding", "GPU binding"],
                  ["cache_before_launch", "Cache before launch"],
                ] as Array<[keyof BoostSettings, string]>
              ).map(([key, label]) => {
                const on = Boolean(settings.boost[key]);
                return (
                  <div key={key} className="flex items-center gap-2.5">
                    <Toggle
                      checked={on}
                      onChange={(v) => setBoost(key, v as never)}
                      label={label}
                    />
                    <span
                      className={`text-[11.5px] ${
                        on ? "text-ink" : "text-white/40"
                      }`}
                    >
                      {label}
                    </span>
                  </div>
                );
              })}

              <div className="ml-auto flex items-center gap-3.5">
                {hero && (
                  <span className="numeric hidden text-[8.5px] uppercase tracking-[0.12em] text-white/25 md:block">
                    Storage <b className="font-medium text-white/45">{formatBytes(hero.install_size)}</b>
                  </span>
                )}
                <button
                  type="button"
                  className="btn-secondary h-8 px-4 py-0 text-[11.5px]"
                  onClick={() => setView("optimizer")}
                >
                  Open optimizer
                </button>
              </div>
            </section>
          )}
        </>
      )}
    </div>
  );
}

import { AnimatePresence, motion } from "framer-motion";
import {
  Gamepad2,
  LayoutGrid,
  List,
  Loader2,
  Plus,
  RefreshCw,
  Search,
  SearchX,
  Star,
} from "lucide-react";
import { useMemo, useState } from "react";
import EmptyState from "../components/EmptyState";
import GameCard from "../components/GameCard";
import GameRow from "../components/GameRow";
import { api } from "../lib/ipc";
import { selectGames } from "../lib/select";
import { useStore } from "../lib/store";
import type { Game, SortKey } from "../lib/types";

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
  const search = useStore((s) => s.search);
  const sort = useStore((s) => s.sort);
  const layout = useStore((s) => s.layout);
  const setSearch = useStore((s) => s.setSearch);
  const setSort = useStore((s) => s.setSort);
  const setLayout = useStore((s) => s.setLayout);
  const refreshGames = useStore((s) => s.refreshGames);
  const selectGame = useStore((s) => s.selectGame);
  const toast = useStore((s) => s.toast);

  const [adding, setAdding] = useState(false);
  const [scanning, setScanning] = useState(false);

  const result = useMemo(
    () => selectGames(games, { favoritesOnly, search, sort }),
    [games, favoritesOnly, search, sort]
  );

  const handleAdd = async () => {
    setAdding(true);
    try {
      const added = await api.addGameViaDialog();
      if (added) {
        await refreshGames();
        selectGame(added.id);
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

  const handleToggleFavorite = async (game: Game) => {
    try {
      await api.updateGame(game.id, { favorite: !game.favorite });
      await refreshGames();
    } catch (err) {
      toast("error", errorMessage(err));
    }
  };

  const openGame = (id: number) => selectGame(id);

  const title = favoritesOnly ? "Favorites" : "Library";

  return (
    <div className="flex h-full flex-col">
      <header className="mb-4 flex flex-wrap items-end justify-between gap-3">
        <div>
          <div className="label">
            Module 01 / {favoritesOnly ? "Favorites" : "Collection"}
          </div>
          <h1 className="mt-1 text-[30px] font-bold uppercase leading-none tracking-[0.06em] text-ink">
            {title} <span className="font-normal text-dim">/ {games.length}</span>
          </h1>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <label className="flex h-8 items-center gap-2 rounded-[3px] border border-line bg-panel px-2.5 text-dim focus-within:border-line-2">
            <Search size={12} className="shrink-0" />
            <input
              type="search"
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              placeholder="Find game"
              aria-label="Search games"
              className="w-36 bg-transparent text-[12px] text-ink outline-none placeholder:text-dim"
            />
          </label>

          <select
            value={sort}
            onChange={(e) => setSort(e.target.value as SortKey)}
            aria-label="Sort games"
            className="h-8 cursor-pointer appearance-none rounded-[3px] border border-line bg-panel px-2 font-mono text-[9.5px] uppercase tracking-[0.1em] text-muted outline-none transition hover:border-line-2 hover:text-ink"
          >
            {SORT_OPTIONS.map((opt) => (
              <option key={opt.value} value={opt.value} className="bg-panel">
                {opt.label}
              </option>
            ))}
          </select>

          <div className="flex overflow-hidden rounded-[3px] border border-line bg-panel">
            <button
              type="button"
              aria-label="Grid view"
              aria-pressed={layout === "grid"}
              onClick={() => setLayout("grid")}
              className={`flex h-8 w-8 items-center justify-center border-r border-line transition ${
                layout === "grid"
                  ? "bg-panel-2 text-ink"
                  : "text-dim hover:text-ink"
              }`}
            >
              <LayoutGrid size={13} />
            </button>
            <button
              type="button"
              aria-label="List view"
              aria-pressed={layout === "list"}
              onClick={() => setLayout("list")}
              className={`flex h-8 w-8 items-center justify-center transition ${
                layout === "list"
                  ? "bg-panel-2 text-ink"
                  : "text-dim hover:text-ink"
              }`}
            >
              <List size={13} />
            </button>
          </div>

          <button
            type="button"
            className="btn-secondary h-8 py-0"
            onClick={() => void handleScanSteam()}
            disabled={scanning}
          >
            {scanning ? (
              <Loader2 size={13} className="animate-spin" />
            ) : (
              <RefreshCw size={13} />
            )}
            Scan Steam
          </button>
          <button
            type="button"
            className="btn-primary h-8 py-0"
            onClick={() => void handleAdd()}
            disabled={adding}
          >
            {adding ? (
              <Loader2 size={13} className="animate-spin" />
            ) : (
              <Plus size={14} />
            )}
            Add game
          </button>
        </div>
      </header>

      <div className="min-h-0 flex-1">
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
              {adding ? (
                <Loader2 size={15} className="animate-spin" />
              ) : (
                <Plus size={16} />
              )}
              Add game
            </button>
            <button
              type="button"
              className="btn-secondary"
              onClick={() => void handleScanSteam()}
              disabled={scanning}
            >
              {scanning ? (
                <Loader2 size={15} className="animate-spin" />
              ) : (
                <RefreshCw size={15} />
              )}
              Scan Steam
            </button>
          </EmptyState>
        ) : result.length === 0 ? (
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
        ) : layout === "grid" ? (
          <motion.div
            layout
            className="grid grid-cols-[repeat(auto-fill,minmax(214px,1fr))] gap-2.5 pb-4"
          >
            <AnimatePresence mode="popLayout">
              {result.map((game) => (
                <GameCard
                  key={game.id}
                  game={game}
                  running={Boolean(running[game.id])}
                  onOpen={openGame}
                  onToggleFavorite={(g) => void handleToggleFavorite(g)}
                />
              ))}
            </AnimatePresence>
          </motion.div>
        ) : (
          <div className="glass overflow-hidden p-0">
            <AnimatePresence initial={false}>
              {result.map((game) => (
                <GameRow
                  key={game.id}
                  game={game}
                  running={Boolean(running[game.id])}
                  onOpen={openGame}
                  onToggleFavorite={(g) => void handleToggleFavorite(g)}
                />
              ))}
            </AnimatePresence>
          </div>
        )}
      </div>
    </div>
  );
}

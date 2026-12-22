import { motion } from "framer-motion";
import { Star } from "lucide-react";
import type { Game } from "../lib/types";
import { formatBytes, formatDuration } from "../lib/format";
import CoverArt from "./CoverArt";

interface GameCardProps {
  game: Game;
  running?: boolean;
  onOpen: (id: number) => void;
  onToggleFavorite: (game: Game) => void;
  onPlay: (game: Game) => void;
}

export default function GameCard({
  game,
  running = false,
  onOpen,
  onToggleFavorite,
  onPlay,
}: GameCardProps) {
  return (
    <motion.article
      layout
      initial={{ opacity: 0, y: 8 }}
      animate={{ opacity: 1, y: 0 }}
      exit={{ opacity: 0, y: -6 }}
      transition={{ duration: 0.16 }}
      onClick={() => onOpen(game.id)}
      className="group relative cursor-pointer overflow-hidden rounded-xl border border-white/[0.08] bg-[#0b0d12] transition duration-200 hover:-translate-y-1 hover:border-white/[0.18] hover:shadow-[0_28px_60px_-30px_rgba(0,0,0,0.95),0_0_40px_-24px_rgba(255,93,93,0.5)]"
    >
      <div className="relative aspect-[4/3] overflow-hidden">
        <div className="absolute inset-0 bg-[radial-gradient(110%_90%_at_50%_0%,rgba(255,93,93,0.14),transparent_62%)]" />
        <CoverArt game={game} />
        <div className="pointer-events-none absolute inset-0 bg-gradient-to-t from-[#0b0d12] via-transparent to-transparent opacity-90" />

        <span className="absolute left-2.5 top-2 rounded-sm bg-black/40 px-1.5 py-0.5 font-mono text-[8px] uppercase tracking-[0.14em] text-white/55">
          {game.source === "steam" ? "Steam" : "Local"}
        </span>
        <span
          className={`absolute right-2.5 top-2.5 h-1.5 w-1.5 rounded-full ${
            running
              ? "bg-signal shadow-[0_0_10px_rgba(92,242,161,0.85)]"
              : "bg-white/15"
          }`}
        />

        <div className="absolute inset-x-0 bottom-0 translate-y-2 p-2.5 opacity-0 transition duration-200 group-hover:translate-y-0 group-hover:opacity-100">
          <button
            type="button"
            disabled={running}
            onClick={(e) => {
              e.stopPropagation();
              onPlay(game);
            }}
            className="flex h-8 w-full items-center justify-center gap-1.5 rounded-lg bg-white/90 text-[11px] font-extrabold text-[#0a0c12] shadow-lg transition hover:bg-white disabled:cursor-default disabled:opacity-60"
          >
            <span className="text-[9px]">▶</span> {running ? "Running" : "Play"}
          </button>
        </div>
      </div>

      <div className="px-3 pb-3 pt-2.5">
        <div className="flex items-center gap-2">
          <b className="min-w-0 flex-1 truncate text-[12.5px] font-bold text-ink">
            {game.name}
          </b>
          <button
            type="button"
            aria-label={
              game.favorite
                ? `Remove ${game.name} from favorites`
                : `Add ${game.name} to favorites`
            }
            aria-pressed={game.favorite}
            onClick={(e) => {
              e.stopPropagation();
              onToggleFavorite(game);
            }}
            className={`rounded-md p-0.5 transition hover:bg-white/10 ${
              game.favorite ? "text-[#ff5d5d]" : "text-white/25 hover:text-ink"
            }`}
          >
            <Star size={12} className={game.favorite ? "fill-current" : ""} />
          </button>
        </div>
        <div className="numeric mt-1 flex items-center gap-1.5 font-mono text-[8.5px] uppercase tracking-[0.06em] text-white/30">
          <span>{formatDuration(game.playtime_seconds)}</span>
          <i className="h-0.5 w-0.5 rounded-full bg-white/20" />
          <span>{formatBytes(game.install_size)}</span>
          {running && (
            <span className="ml-auto flex items-center gap-1 text-signal">
              <span className="h-1 w-1 rounded-full bg-signal" />
              Running
            </span>
          )}
        </div>
      </div>
    </motion.article>
  );
}

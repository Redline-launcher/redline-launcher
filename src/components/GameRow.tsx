import { motion } from "framer-motion";
import { Star } from "lucide-react";
import { formatBytes, formatDuration, formatRelative } from "../lib/format";
import type { Game } from "../lib/types";
import CoverArt from "./CoverArt";

interface GameRowProps {
  game: Game;
  running?: boolean;
  onOpen: (id: number) => void;
  onToggleFavorite: (game: Game) => void;
}

export default function GameRow({
  game,
  running = false,
  onOpen,
  onToggleFavorite,
}: GameRowProps) {
  return (
    <motion.div
      layout
      initial={{ opacity: 0, y: 6 }}
      animate={{ opacity: 1, y: 0 }}
      exit={{ opacity: 0, y: -6 }}
      transition={{ duration: 0.16 }}
      onClick={() => onOpen(game.id)}
      className="flex h-16 cursor-pointer items-center gap-4 rounded-xl px-3 transition-colors hover:bg-white/[0.06]"
    >
      <div className="relative h-14 w-24 shrink-0 overflow-hidden rounded-lg bg-black/40">
        <CoverArt game={game} />
        {running && (
          <span className="absolute right-1.5 top-1.5 h-2 w-2 animate-pulse rounded-full bg-[#22d3ee] shadow-[0_0_8px_#22d3ee]" />
        )}
      </div>
      <div className="flex min-w-0 flex-1 items-center gap-2">
        <span className="truncate text-sm font-semibold text-white">
          {game.name}
        </span>
        {game.source === "steam" && (
          <span className="shrink-0 rounded-full border border-[#22d3ee]/30 bg-[#22d3ee]/10 px-1.5 py-0.5 text-[9px] font-bold uppercase tracking-wider text-[#67e8f9]">
            Steam
          </span>
        )}
      </div>
      <div className="numeric hidden w-24 shrink-0 text-right text-xs text-white/55 sm:block">
        {formatBytes(game.install_size)}
      </div>
      <div className="numeric hidden w-24 shrink-0 text-right text-xs text-white/55 md:block">
        {formatDuration(game.playtime_seconds)}
      </div>
      <div className="hidden w-28 shrink-0 text-right text-xs text-white/45 lg:block">
        {formatRelative(game.last_played)}
      </div>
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
        className="shrink-0 rounded-full p-1.5 transition hover:bg-white/10"
      >
        <Star
          size={15}
          className={
            game.favorite ? "fill-amber-400 text-amber-400" : "text-white/45"
          }
        />
      </button>
    </motion.div>
  );
}

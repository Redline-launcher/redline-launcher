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
      className="flex h-14 cursor-pointer items-center gap-3 border-b border-line px-3 transition-colors last:border-b-0 hover:bg-panel-2"
    >
      <span className="numeric w-10 shrink-0 font-mono text-[9px] text-dim">
        G-{String(game.id).padStart(3, "0")}
      </span>
      <div className="relative h-9 w-16 shrink-0 overflow-hidden rounded-[2px] border border-line bg-[#0c0d10]">
        <CoverArt game={game} />
        {running && (
          <span className="absolute right-1 top-1 h-1 w-1 animate-pulse rounded-full bg-signal shadow-[0_0_6px_#8ef0a6]" />
        )}
      </div>
      <div className="flex min-w-0 flex-1 items-center gap-2">
        <span className="truncate text-[12.5px] font-semibold uppercase tracking-[0.04em] text-ink">
          {game.name}
        </span>
        <span className="chip shrink-0">
          {game.source === "steam" ? "Steam" : "Local"}
        </span>
      </div>
      <div className="numeric hidden w-20 shrink-0 text-right font-mono text-[9px] text-dim sm:block">
        {formatBytes(game.install_size)}
      </div>
      <div className="numeric hidden w-20 shrink-0 text-right font-mono text-[9px] text-dim md:block">
        {formatDuration(game.playtime_seconds)}
      </div>
      <div className="hidden w-24 shrink-0 text-right font-mono text-[9px] text-dim lg:block">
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
        className={`shrink-0 rounded-[2px] p-1 transition hover:bg-panel-2 ${
          game.favorite ? "text-amber" : "text-dim"
        }`}
      >
        <Star size={13} className={game.favorite ? "fill-current" : ""} />
      </button>
    </motion.div>
  );
}

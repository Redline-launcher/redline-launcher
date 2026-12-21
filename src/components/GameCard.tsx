import { motion } from "framer-motion";
import type { Game } from "../lib/types";
import { formatBytes, formatDuration } from "../lib/format";
import CoverArt from "./CoverArt";

interface GameCardProps {
  game: Game;
  running?: boolean;
  onOpen: (id: number) => void;
  onToggleFavorite: (game: Game) => void;
}

export default function GameCard({
  game,
  running = false,
  onOpen,
  onToggleFavorite,
}: GameCardProps) {
  return (
    <motion.article
      layout
      initial={{ opacity: 0, y: 8 }}
      animate={{ opacity: 1, y: 0 }}
      exit={{ opacity: 0, y: -6 }}
      transition={{ duration: 0.16 }}
      onClick={() => onOpen(game.id)}
      className="group cursor-pointer overflow-hidden rounded-xl border border-white/[0.07] bg-panel transition hover:-translate-y-[3px] hover:border-white/[0.16] hover:bg-panel2"
    >
      <div className="relative aspect-[16/9] overflow-hidden border-b border-white/[0.07]">
        <CoverArt game={game} />
        <span className="numeric absolute left-2.5 top-2 font-mono text-[8px] uppercase tracking-[0.14em] text-white/45">
          {game.source === "steam" ? "Steam" : "Local"}
        </span>
        {running && (
          <span className="absolute right-2.5 top-2.5 h-1.5 w-1.5 rounded-full bg-signal shadow-[0_0_10px_rgba(124,242,168,0.8)]" />
        )}
      </div>
      <div className="flex items-center gap-2 px-3 pb-1 pt-2.5">
        <b className="min-w-0 flex-1 truncate text-[12.5px] font-bold text-ink">
          {game.name}
        </b>
        <span className="numeric shrink-0 font-mono text-[8.5px] text-dim">
          {formatDuration(game.playtime_seconds)}
        </span>
      </div>
      <div className="flex items-center gap-2 px-3 pb-3 pt-1 font-mono text-[8.5px] text-dim">
        <span>{formatBytes(game.install_size)}</span>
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
          className={`ml-auto rounded-md px-1 py-0.5 transition hover:bg-white/10 ${
            game.favorite ? "text-[#ff5d5d]" : "text-dim hover:text-ink"
          }`}
        >
          ★
        </button>
        <span className="text-[#ff5d5d] opacity-0 transition group-hover:opacity-100">
          ▶ Play
        </span>
      </div>
    </motion.article>
  );
}

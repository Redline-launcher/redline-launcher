import { motion } from "framer-motion";
import { Star } from "lucide-react";
import { formatBytes, formatDuration } from "../lib/format";
import type { Game } from "../lib/types";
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
  const code = `G-${String(game.id).padStart(3, "0")}`;
  return (
    <motion.div
      layout
      initial={{ opacity: 0, scale: 0.96 }}
      animate={{ opacity: 1, scale: 1 }}
      exit={{ opacity: 0, scale: 0.94 }}
      transition={{ duration: 0.16 }}
      onClick={() => onOpen(game.id)}
      className={`group relative cursor-pointer overflow-hidden rounded-[3px] border bg-panel transition hover:-translate-y-0.5 hover:bg-panel-2 ${
        running
          ? "border-signal/40 hover:border-signal/60"
          : "border-line hover:border-line-2"
      }`}
    >
      <div className="flex items-center justify-between border-b border-line px-2.5 py-1.5 font-mono text-[8.5px] uppercase tracking-[0.14em] text-dim">
        <span>{code}</span>
        <span className={game.source === "steam" ? "" : "text-amber"}>
          {game.source === "steam" ? "STEAM" : "LOCAL"}
        </span>
      </div>

      <div className="relative aspect-[16/9] overflow-hidden border-b border-line">
        <CoverArt game={game} />
        <span
          className={`absolute right-2 top-2 h-1.5 w-1.5 rounded-full ${
            running
              ? "bg-signal shadow-[0_0_8px_rgba(142,240,166,0.8)]"
              : "bg-line-2"
          }`}
        />
        <span className="absolute bottom-1.5 left-2 font-mono text-[8px] uppercase tracking-[0.14em] text-dim">
          SLOT {String(game.id).padStart(2, "0")}
        </span>
      </div>

      <div className="truncate px-2.5 pt-2 text-[12.5px] font-semibold uppercase tracking-[0.04em] text-ink">
        {game.name}
      </div>
      <div className="flex items-center gap-2 px-2.5 pb-2.5 pt-1 font-mono text-[9px] tracking-[0.06em] text-dim">
        <span>{formatDuration(game.playtime_seconds)}</span>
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
          className={`ml-auto rounded-[2px] p-0.5 transition hover:bg-panel-2 ${
            game.favorite ? "text-amber" : "text-dim hover:text-ink"
          }`}
        >
          <Star size={11} className={game.favorite ? "fill-current" : ""} />
        </button>
      </div>
    </motion.div>
  );
}

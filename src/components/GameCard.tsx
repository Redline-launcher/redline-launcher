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
  return (
    <motion.div
      layout
      initial={{ opacity: 0, scale: 0.96 }}
      animate={{ opacity: 1, scale: 1 }}
      exit={{ opacity: 0, scale: 0.94 }}
      whileHover={{ y: -4 }}
      transition={{ type: "spring", stiffness: 380, damping: 30 }}
      onClick={() => onOpen(game.id)}
      className={`glass glass-hover group relative cursor-pointer overflow-hidden hover:ring-1 hover:ring-[#7c5cff]/50 hover:shadow-[0_18px_44px_-20px_rgba(124,92,255,0.75)] ${
        running ? "ring-1 ring-[#22d3ee]/60" : ""
      }`}
    >
      <div className="relative aspect-[16/10] overflow-hidden bg-black/40">
        <CoverArt game={game} />
        <div className="pointer-events-none absolute inset-0 bg-gradient-to-t from-black/75 via-black/10 to-transparent" />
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
          className="absolute right-2 top-2 rounded-full border border-white/10 bg-black/45 p-1.5 backdrop-blur transition hover:scale-110 hover:bg-black/70"
        >
          <Star
            size={15}
            className={
              game.favorite
                ? "fill-amber-400 text-amber-400"
                : "text-white/70"
            }
          />
        </button>
        {running && (
          <span className="absolute bottom-2 left-2 inline-flex items-center gap-1.5 rounded-full bg-black/60 px-2 py-0.5 text-[10px] font-semibold uppercase tracking-wider text-[#67e8f9] backdrop-blur">
            <span className="relative flex h-2 w-2">
              <span className="absolute inline-flex h-full w-full animate-ping rounded-full bg-[#22d3ee] opacity-70" />
              <span className="relative inline-flex h-2 w-2 rounded-full bg-[#22d3ee]" />
            </span>
            Running
          </span>
        )}
      </div>
      <div className="p-3">
        <div className="flex items-center gap-2">
          <h3 className="min-w-0 flex-1 truncate text-sm font-semibold text-white">
            {game.name}
          </h3>
          {game.source === "steam" && (
            <span className="shrink-0 rounded-full border border-[#22d3ee]/30 bg-[#22d3ee]/10 px-1.5 py-0.5 text-[9px] font-bold uppercase tracking-wider text-[#67e8f9]">
              Steam
            </span>
          )}
        </div>
        <p className="numeric mt-1 truncate text-[11px] text-white/45">
          {formatBytes(game.install_size)} · {formatDuration(game.playtime_seconds)}
        </p>
      </div>
    </motion.div>
  );
}

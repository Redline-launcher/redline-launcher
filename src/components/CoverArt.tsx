import type { Game } from "../lib/types";
import redlineIcon from "../assets/redline-icon.png";

interface CoverArtProps {
  game: Game;
  className?: string;
}

// Every game shows the same Redline icon, exactly as the app icon looks: the
// library is deliberately uniform, so no per-game cover art is loaded.
export default function CoverArt({ className = "" }: CoverArtProps) {
  return (
    <div
      className={`flex h-full w-full items-center justify-center overflow-hidden bg-[#08090c] ${className}`}
    >
      <img
        src={redlineIcon}
        alt="Redline"
        draggable={false}
        className="h-full w-full object-contain"
      />
    </div>
  );
}

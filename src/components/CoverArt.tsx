import type { Game } from "../lib/types";
import redlineIcon from "../assets/redline-icon.png";

interface CoverArtProps {
  game: Game;
  className?: string;
}

// Every game shows the same Redline icon: the library is deliberately uniform,
// so no per-game cover art is loaded or rendered.
export default function CoverArt({ className = "" }: CoverArtProps) {
  return (
    <div
      className={`flex h-full w-full items-center justify-center bg-[radial-gradient(ellipse_at_center,_rgba(124,92,255,0.22),_rgba(8,9,12,0.95)_70%)] ${className}`}
    >
      <img
        src={redlineIcon}
        alt="Redline"
        draggable={false}
        className="h-1/2 w-1/2 object-contain drop-shadow-[0_8px_24px_rgba(124,92,255,0.45)]"
      />
    </div>
  );
}

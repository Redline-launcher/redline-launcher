import { useEffect, useState } from "react";
import redlineIcon from "../assets/redline-icon.png";
import { api } from "../lib/ipc";
import type { Game } from "../lib/types";

// Module-level cache: exe path → icon data URL (or null when it has none), so
// every CoverArt instance for the same game shares one backend request.
const iconCache = new Map<string, string | null>();
const pending = new Map<string, Promise<string | null>>();

function loadIcon(game: Game): Promise<string | null> {
  const key = game.exe_path;
  const existing = pending.get(key);
  if (existing) return existing;
  const promise = api
    .getGameIcon(game.id)
    .then((url) => {
      iconCache.set(key, url);
      return url;
    })
    .catch(() => {
      iconCache.set(key, null);
      return null;
    })
    .finally(() => pending.delete(key));
  pending.set(key, promise);
  return promise;
}

interface CoverArtProps {
  game: Game;
  className?: string;
}

// Shows each game's own icon, taken from its executable (the same icon its
// desktop shortcut uses), falling back to the Redline icon.
export default function CoverArt({ game, className = "" }: CoverArtProps) {
  const [icon, setIcon] = useState<string | null | undefined>(() =>
    iconCache.get(game.exe_path)
  );

  useEffect(() => {
    const key = game.exe_path;
    let cancelled = false;
    if (iconCache.has(key)) {
      setIcon(iconCache.get(key));
      return;
    }
    setIcon(undefined);
    void loadIcon(game).then((url) => {
      if (!cancelled) setIcon(url);
    });
    return () => {
      cancelled = true;
    };
  }, [game.exe_path, game.id]);

  return (
    <div
      className={`flex h-full w-full items-center justify-center overflow-hidden bg-[#0c0d10] [background-image:radial-gradient(120%_100%_at_50%_0%,rgba(255,255,255,0.05),transparent_60%),repeating-linear-gradient(90deg,rgba(255,255,255,0.02)_0_1px,transparent_1px_24px)] ${className}`}
    >
      <img
        src={icon ?? redlineIcon}
        alt={`${game.name} icon`}
        draggable={false}
        className="h-[58%] w-[58%] object-contain drop-shadow-[0_6px_14px_rgba(0,0,0,0.6)]"
      />
    </div>
  );
}

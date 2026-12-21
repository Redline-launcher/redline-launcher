import { useEffect, useState } from "react";
import { api } from "../lib/ipc";
import type { Game } from "../lib/types";

// Module-level cover cache: game id → data URL (or null when there is no
// cover). Shared across every CoverArt instance for the lifetime of the app.
const coverCache = new Map<number, string | null>();
const pending = new Map<number, Promise<string | null>>();
// Signature of the cover_path a cached entry was fetched for, so "Change
// cover" or removing a cover invalidates the right entry.
const signatures = new Map<number, string>();

function signatureOf(game: Game): string {
  return game.cover_path ?? "";
}

function loadCover(game: Game): Promise<string | null> {
  const existing = pending.get(game.id);
  if (existing) return existing;
  const promise = api
    .getCover(game.id)
    .then((url) => {
      coverCache.set(game.id, url);
      return url;
    })
    .catch(() => {
      coverCache.set(game.id, null);
      return null;
    })
    .finally(() => {
      pending.delete(game.id);
    });
  pending.set(game.id, promise);
  return promise;
}

/** Deterministic hue (0..359) derived from the game name. */
function hueFromName(name: string): number {
  let hash = 0;
  for (let i = 0; i < name.length; i++) {
    hash = (hash * 31 + name.charCodeAt(i)) | 0;
  }
  return Math.abs(hash) % 360;
}

function initialsOf(name: string): string {
  const words = name
    .trim()
    .split(/[\s\-_:]+/)
    .filter(Boolean);
  if (words.length === 0) return "?";
  if (words.length === 1) return words[0].slice(0, 2).toUpperCase();
  return (words[0][0] + words[1][0]).toUpperCase();
}

interface CoverArtProps {
  game: Game;
  className?: string;
}

export default function CoverArt({ game, className = "" }: CoverArtProps) {
  const sig = signatureOf(game);
  const [cover, setCover] = useState<string | null | undefined>(() => {
    if (signatures.get(game.id) === sig && coverCache.has(game.id)) {
      return coverCache.get(game.id);
    }
    return undefined;
  });

  useEffect(() => {
    let cancelled = false;
    if (signatures.get(game.id) === sig && coverCache.has(game.id)) {
      setCover(coverCache.get(game.id));
      return;
    }
    // The cover_path changed (or this is the first load): drop the stale entry.
    if (signatures.get(game.id) !== sig) {
      coverCache.delete(game.id);
    }
    setCover(undefined);
    void loadCover(game).then((url) => {
      if (!cancelled) {
        signatures.set(game.id, sig);
        setCover(url);
      }
    });
    return () => {
      cancelled = true;
    };
  }, [game, sig]);

  if (cover) {
    return (
      <img
        src={cover}
        alt={`${game.name} cover`}
        draggable={false}
        className={`h-full w-full object-cover ${className}`}
      />
    );
  }

  const hue = hueFromName(game.name);
  return (
    <div
      aria-label={`${game.name} cover`}
      role="img"
      className={`flex h-full w-full items-center justify-center ${className}`}
      style={{
        background: `linear-gradient(135deg, hsl(${hue} 65% 32%), hsl(${(hue + 50) % 360} 70% 18%))`,
      }}
    >
      <span className="select-none text-2xl font-bold tracking-wide text-white/80 drop-shadow">
        {initialsOf(game.name)}
      </span>
    </div>
  );
}

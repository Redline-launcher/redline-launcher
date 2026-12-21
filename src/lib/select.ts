import type { Game, SortKey } from "./types";

export interface SelectOptions {
  favoritesOnly: boolean;
  search: string;
  sort: SortKey;
}

function compareGames(a: Game, b: Game, sort: SortKey): number {
  switch (sort) {
    case "playtime":
      return b.playtime_seconds - a.playtime_seconds;
    case "size":
      return b.install_size - a.install_size;
    case "added":
      return b.added_at - a.added_at;
    case "last_played": {
      if (a.last_played == null && b.last_played == null) return 0;
      if (a.last_played == null) return 1;
      if (b.last_played == null) return -1;
      return b.last_played - a.last_played;
    }
    case "name":
    default:
      return 0;
  }
}

/** Filters (favorites, name search) and sorts the library without mutating
 *  the input. Ties always break by name ascending. */
export function selectGames(games: Game[], opts: SelectOptions): Game[] {
  const query = opts.search.trim().toLowerCase();
  const filtered = games.filter((game) => {
    if (opts.favoritesOnly && !game.favorite) return false;
    if (query && !game.name.toLowerCase().includes(query)) return false;
    return true;
  });
  return filtered.sort((a, b) => {
    const primary = compareGames(a, b, opts.sort);
    if (primary !== 0) return primary;
    return a.name.localeCompare(b.name);
  });
}

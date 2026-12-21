import { describe, expect, it } from "vitest";
import { selectGames } from "./select";
import type { Game } from "./types";

function game(
  id: number,
  name: string,
  overrides: Partial<Game> = {}
): Game {
  return {
    id,
    name,
    description: "",
    exe_path: `D:\\Games\\${name}\\${name}.exe`,
    args: "",
    cover_path: null,
    install_dir: `D:\\Games\\${name}`,
    install_size: 0,
    source: "manual",
    external_id: null,
    temp_dirs: [],
    added_at: 0,
    last_played: null,
    playtime_seconds: 0,
    favorite: false,
    ...overrides,
  };
}

const alpha = game(1, "Alpha", {
  favorite: true,
  playtime_seconds: 100,
  install_size: 500,
  added_at: 3,
  last_played: 30,
});
const beta = game(2, "Beta", {
  favorite: false,
  playtime_seconds: 900,
  install_size: 100,
  added_at: 5,
  last_played: null,
});
const gamma = game(3, "Gamma", {
  favorite: true,
  playtime_seconds: 0,
  install_size: 900,
  added_at: 1,
  last_played: 10,
});
const games = [gamma, beta, alpha];

const names = (list: Game[]) => list.map((g) => g.name);

describe("selectGames", () => {
  it("keeps only favorites when favoritesOnly is set", () => {
    const result = selectGames(games, {
      favoritesOnly: true,
      search: "",
      sort: "name",
    });
    expect(names(result)).toEqual(["Alpha", "Gamma"]);
  });

  it("filters by trimmed case-insensitive name substring", () => {
    const result = selectGames(games, {
      favoritesOnly: false,
      search: "  BET ",
      sort: "name",
    });
    expect(names(result)).toEqual(["Beta"]);
  });

  it("returns everything for an empty or blank search", () => {
    expect(
      names(
        selectGames(games, { favoritesOnly: false, search: "   ", sort: "name" })
      )
    ).toEqual(["Alpha", "Beta", "Gamma"]);
  });

  it("sorts by playtime descending", () => {
    expect(
      names(
        selectGames(games, { favoritesOnly: false, search: "", sort: "playtime" })
      )
    ).toEqual(["Beta", "Alpha", "Gamma"]);
  });

  it("sorts by size descending", () => {
    expect(
      names(
        selectGames(games, { favoritesOnly: false, search: "", sort: "size" })
      )
    ).toEqual(["Gamma", "Alpha", "Beta"]);
  });

  it("sorts by recently added descending", () => {
    expect(
      names(
        selectGames(games, { favoritesOnly: false, search: "", sort: "added" })
      )
    ).toEqual(["Beta", "Alpha", "Gamma"]);
  });

  it("sorts by last played descending with never-played games last", () => {
    expect(
      names(
        selectGames(games, {
          favoritesOnly: false,
          search: "",
          sort: "last_played",
        })
      )
    ).toEqual(["Alpha", "Gamma", "Beta"]);
  });

  it("sorts by name ascending", () => {
    expect(
      names(
        selectGames(games, { favoritesOnly: false, search: "", sort: "name" })
      )
    ).toEqual(["Alpha", "Beta", "Gamma"]);
  });

  it("breaks ties by name ascending", () => {
    const tied = [
      game(1, "Zeta", { playtime_seconds: 50 }),
      game(2, "alpha", { playtime_seconds: 50 }),
      game(3, "Mid", { playtime_seconds: 50 }),
    ];
    expect(
      names(
        selectGames(tied, { favoritesOnly: false, search: "", sort: "playtime" })
      )
    ).toEqual(["alpha", "Mid", "Zeta"]);
  });

  it("does not mutate the input array", () => {
    const input = [gamma, beta, alpha];
    selectGames(input, { favoritesOnly: false, search: "", sort: "size" });
    expect(names(input)).toEqual(["Gamma", "Beta", "Alpha"]);
  });
});

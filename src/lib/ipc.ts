// Thin wrappers around every Tauri command exposed by the backend.
//
// Invoke *argument keys* are camelCase: Tauri maps `gameId` to the Rust
// parameter `game_id`. Values nested inside arguments (`patch`, `settings`,
// returned payloads) keep their snake_case JSON field names.
import { invoke } from "@tauri-apps/api/core";
import type {
  CacheCategory,
  CachePlan,
  CacheResult,
  CacheRun,
  Game,
  GamePatch,
  RunningInfo,
  ScanSummary,
  Settings,
  Stats,
  SystemReport,
} from "./types";

export const api = {
  // Library
  listGames: () => invoke<Game[]>("list_games"),
  addGame: (exePath: string) => invoke<Game>("add_game", { exePath }),
  addGameViaDialog: () => invoke<Game | null>("add_game_via_dialog"),
  updateGame: (id: number, patch: GamePatch) =>
    invoke<Game>("update_game", { id, patch }),
  removeGame: (id: number, deleteCover: boolean) =>
    invoke<void>("remove_game", { id, deleteCover }),
  setCoverViaDialog: (id: number) =>
    invoke<Game | null>("set_cover_via_dialog", { id }),
  scanSteam: () => invoke<ScanSummary>("scan_steam"),
  getCover: (id: number) => invoke<string | null>("get_cover", { id }),
  getGameIcon: (id: number) =>
    invoke<string | null>("get_game_icon", { id }),
  getStats: () => invoke<Stats>("get_stats"),
  pickWatchedFolder: () => invoke<string | null>("pick_watched_folder"),

  // Launch
  boostAndLaunch: (gameId: number) =>
    invoke<void>("boost_and_launch", { gameId }),
  launchGame: (gameId: number) => invoke<void>("launch_game", { gameId }),
  stopGame: (gameId: number) => invoke<void>("stop_game", { gameId }),
  runningGames: () => invoke<RunningInfo[]>("running_games"),
  cancelPendingLaunch: () => invoke<void>("cancel_pending_launch"),

  // Optimizer / settings
  getSettings: () => invoke<Settings>("get_settings"),
  saveSettings: (settings: Settings) =>
    invoke<Settings>("save_settings", { settings }),
  getSystemReport: () => invoke<SystemReport>("get_system_report"),
  ensureHelper: () => invoke<boolean>("ensure_helper"),
  scanCaches: (gameId: number | null) =>
    invoke<CachePlan>("scan_caches", { gameId }),
  cleanCaches: (
    planId: string,
    categories: CacheCategory[],
    gameId: number | null
  ) => invoke<CacheResult>("clean_caches", { planId, categories, gameId }),
  getCacheHistory: () => invoke<CacheRun[]>("get_cache_history"),
  openDataFolder: () => invoke<void>("open_data_folder"),
};

export type Api = typeof api;

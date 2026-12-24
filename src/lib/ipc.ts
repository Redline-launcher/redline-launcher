// Thin wrappers around every Tauri command exposed by the backend.
//
// Invoke *argument keys* are camelCase: Tauri maps `gameId` to the Rust
// parameter `game_id`. Values nested inside arguments (`patch`, `settings`,
// returned payloads) keep their snake_case JSON field names.
import { invoke } from "@tauri-apps/api/core";
import type {
  BackgroundApp,
  BenchRecord,
  BoostSettings,
  CacheCategory,
  CachePlan,
  CacheResult,
  CacheRun,
  FpsRecord,
  Game,
  GamePatch,
  HistoryEntry,
  PowerPlan,
  QuickBoostMode,
  RunningInfo,
  ScanSummary,
  Settings,
  StartupApp,
  Stats,
  SystemReport,
  SystemSample,
} from "./types";

/** Normalizes Tauri/IPC errors into a string, including error-like objects. */
export function errorMessage(err: unknown): string {
  if (typeof err === "string") return err;
  if (err instanceof Error) return err.message;
  if (err && typeof err === "object" && "message" in err) {
    return String((err as { message: unknown }).message);
  }
  return String(err);
}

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
  getGameProfile: (gameId: number) =>
    invoke<BoostSettings | null>("get_game_profile", { gameId }),
  saveGameProfile: (gameId: number, boost: BoostSettings) =>
    invoke<void>("save_game_profile", { gameId, boost }),
  clearGameProfile: (gameId: number) =>
    invoke<void>("clear_game_profile", { gameId }),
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

  // Performance center
  quickBoost: (mode: QuickBoostMode) => invoke<void>("quick_boost", { mode }),
  revertBoost: () => invoke<void>("revert_boost"),
  getPowerPlans: () => invoke<PowerPlan[]>("get_power_plans"),
  setPowerPlan: (guid: string) => invoke<void>("set_power_plan", { guid }),
  listBackgroundApps: () => invoke<BackgroundApp[]>("list_background_apps"),
  setAppPriority: (pid: number, priority: "low" | "normal" | "high") =>
    invoke<void>("set_app_priority", { pid, priority }),
  listHistory: () => invoke<HistoryEntry[]>("list_history"),
  undoHistory: (id: number) => invoke<void>("undo_history", { id }),
  sampleSystem: () => invoke<SystemSample>("sample_system"),
  runBenchmark: (label: string) => invoke<BenchRecord>("run_benchmark", { label }),
  listBenchmarks: () => invoke<BenchRecord[]>("list_benchmarks"),
  deleteBenchmark: (id: number) => invoke<void>("delete_benchmark", { id }),
  addFpsRecord: (
    gameId: number,
    minFps: number,
    maxFps: number,
    avgFps: number,
    note: string
  ) =>
    invoke<FpsRecord>("add_fps_record", {
      gameId,
      minFps,
      maxFps,
      avgFps,
      note,
    }),
  listFpsRecords: (gameId: number | null) =>
    invoke<FpsRecord[]>("list_fps_records", { gameId }),
  deleteFpsRecord: (id: number) => invoke<void>("delete_fps_record", { id }),
  listStartupApps: () => invoke<StartupApp[]>("list_startup_apps"),
  setStartupApp: (name: string, enabled: boolean) =>
    invoke<void>("set_startup_app", { name, enabled }),
  openDataFolder: () => invoke<void>("open_data_folder"),
};

export type Api = typeof api;

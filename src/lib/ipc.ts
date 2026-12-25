// Thin wrappers around every Tauri command exposed by the backend.
//
// Invoke *argument keys* are camelCase: Tauri maps `gameId` to the Rust
// parameter `game_id`. Values nested inside arguments (`patch`, `settings`,
// returned payloads) keep their snake_case JSON field names.
import { invoke } from "@tauri-apps/api/core";
import type {
  BenchRecord,
  FpsRecord,
  Game,
  GamePatch,
  RunningInfo,
  ScanSummary,
  Settings,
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
  scanSteam: () => invoke<ScanSummary>("scan_steam"),
  getGameIcon: (id: number) =>
    invoke<string | null>("get_game_icon", { id }),
  getStats: () => invoke<Stats>("get_stats"),
  getCover: (id: number) => invoke<string | null>("get_cover", { id }),
  pickWatchedFolder: () => invoke<string | null>("pick_watched_folder"),

  // Launch
  launchGame: (gameId: number) => invoke<void>("launch_game", { gameId }),
  stopGame: (gameId: number) => invoke<void>("stop_game", { gameId }),
  runningGames: () => invoke<RunningInfo[]>("running_games"),

  // Settings & system
  getSettings: () => invoke<Settings>("get_settings"),
  saveSettings: (settings: Settings) =>
    invoke<Settings>("save_settings", { settings }),
  getSystemReport: () => invoke<SystemReport>("get_system_report"),
  sampleSystem: () => invoke<SystemSample>("sample_system"),
  openDataFolder: () => invoke<void>("open_data_folder"),
  uninstallApp: () => invoke<void>("uninstall_app"),

  // Benchmark & FPS chart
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
};

export type Api = typeof api;

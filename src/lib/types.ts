// TypeScript mirrors of every backend payload. Field names match the exact
// snake_case JSON that Rust serializes (no camelCase conversion on values).

export type SortKey = "name" | "playtime" | "size" | "added" | "last_played";
export type HagsMode = "enabled" | "disabled" | "unknown";
export type View =
  | "dashboard"
  | "library"
  | "favorites"
  | "stats"
  | "monitor"
  | "benchmark"
  | "settings";

export interface BenchMetrics {
  cpu_single: number;
  cpu_multi: number;
  memory_mb_s: number;
  disk_write_mb_s: number;
  disk_read_mb_s: number;
  score: number;
}

export interface BenchRecord extends BenchMetrics {
  id: number;
  at: number;
  label: string;
}

export interface FpsRecord {
  id: number;
  game_id: number;
  game_name: string;
  at: number;
  min_fps: number;
  max_fps: number;
  avg_fps: number;
  note: string;
}

export interface DiskSample {
  mount: string;
  total: number;
  free: number;
}

export interface SystemSample {
  cpu_percent: number;
  ram_total: number;
  ram_used: number;
  gpu_name: string | null;
  gpu_vram_total: number;
  gpu_vram_used: number;
  disks: DiskSample[];
  net_rx_per_sec: number;
  net_tx_per_sec: number;
}

export type Layout = "grid" | "list";
export type ToastKind = "info" | "success" | "error";

export interface Game {
  id: number;
  name: string;
  description: string;
  exe_path: string;
  args: string;
  cover_path: string | null;
  install_dir: string | null;
  install_size: number;
  source: string;
  external_id: string | null;
  temp_dirs: string[];
  added_at: number;
  last_played: number | null;
  playtime_seconds: number;
  favorite: boolean;
}

export interface GamePatch {
  name?: string;
  description?: string;
  args?: string;
  cover_path?: string | null;
  temp_dirs?: string[];
  favorite?: boolean;
}

export interface Settings {
  watched_folders: string[];
  steam_ignored_appids: string[];
  minimize_to_tray: boolean;
  startup_with_windows: boolean;
  tray_quick_launch: boolean;
  shader_warning_ack: boolean;
}

export interface RunningInfo {
  game_id: number;
  pid: number;
  seconds: number;
}

export interface AdapterInfo {
  name: string;
  dedicated_vram: number;
  is_software: boolean;
}

export interface SystemReport {
  pcore_count: number;
  logical_cpus: number;
  is_hybrid: boolean;
  adapters: AdapterInfo[];
  needs_gpu_binding: boolean;
  hags: HagsMode;
  game_mode: boolean;
  active_power_plan: string | null;
  steam_root: string | null;
  steam_running: boolean;
}

export interface ScanSummary {
  found: number;
  added: number;
  updated: number;
  skipped: number;
}

export interface GameStartedEvent {
  game_id: number;
  pid: number;
}

export interface GameTickEvent {
  game_id: number;
  seconds: number;
}

export interface GameExitedEvent {
  game_id: number;
  seconds: number;
}

export interface LibraryChangedEvent {
  reason: string;
}

export interface GameStat {
  game_id: number;
  name: string;
  playtime_seconds: number;
  favorite: boolean;
}

export interface DayStat {
  date: string;
  seconds: number;
}

export interface RecentSession {
  game_id: number;
  name: string;
  started_at: number;
  seconds: number;
}

export interface Stats {
  total_playtime_seconds: number;
  games: number;
  favorites: number;
  sessions: number;
  avg_session_seconds: number;
  longest_session_seconds: number;
  last_7_days_seconds: number;
  prev_7_days_seconds: number;
  install_bytes: number;
  per_game: GameStat[];
  daily: DayStat[];
  recent: RecentSession[];
}

export interface Toast {
  id: number;
  kind: ToastKind;
  message: string;
}

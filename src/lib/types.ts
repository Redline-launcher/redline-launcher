// TypeScript mirrors of every backend payload. Field names match the exact
// snake_case JSON that Rust serializes (no camelCase conversion on values).

export type CacheCategory =
  | "directx"
  | "nvidia"
  | "amd"
  | "steam"
  | "windows_temp"
  | "game_temp";

/** Display order and labels for cache categories. */
export const CATEGORY_ORDER: CacheCategory[] = [
  "directx",
  "nvidia",
  "amd",
  "steam",
  "windows_temp",
  "game_temp",
];

export const CATEGORY_LABELS: Record<CacheCategory, string> = {
  directx: "DirectX",
  nvidia: "NVIDIA",
  amd: "AMD",
  steam: "Steam",
  windows_temp: "Windows Temp",
  game_temp: "Game temp",
};

export type SortKey = "name" | "playtime" | "size" | "added" | "last_played";
export type PowerTarget = "ultimate" | "high";
export type HagsMode = "enabled" | "disabled" | "unknown";
export type View =
  | "dashboard"
  | "library"
  | "favorites"
  | "stats"
  | "monitor"
  | "benchmark"
  | "optimizer"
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

export interface CacheToggles {
  directx: boolean;
  nvidia: boolean;
  amd: boolean;
  steam: boolean;
  windows_temp: boolean;
  game_temp: boolean;
}

export interface BoostSettings {
  power_plan: boolean;
  process_priority: boolean;
  pcore_affinity: boolean;
  background_throttle: boolean;
  throttle_browsers: boolean;
  throttle_spotify: boolean;
  throttle_onedrive: boolean;
  throttle_rgb: boolean;
  throttle_launchers: boolean;
  game_mode: boolean;
  gpu_binding: boolean;
  ram_trim: boolean;
  cache_before_launch: boolean;
  power_target: PowerTarget;
  throttle_extra: string[];
  cache: CacheToggles;
}

export interface Settings {
  boost: BoostSettings;
  watched_folders: string[];
  steam_ignored_appids: string[];
  minimize_to_tray: boolean;
  startup_with_windows: boolean;
  tray_quick_launch: boolean;
  shader_warning_ack: boolean;
  helper_consent: boolean;
}

export interface CacheEntry {
  category: CacheCategory;
  path: string;
  size: number;
}

export interface CacheSkip {
  path: string;
  reason: string;
}

export interface CategoryTotal {
  files: number;
  bytes: number;
}

export interface CachePlan {
  id: string;
  created_at: number;
  entries: CacheEntry[];
  skipped: CacheSkip[];
  total_bytes: number;
  totals: Partial<Record<CacheCategory, CategoryTotal>>;
}

export interface CacheRun {
  id: number;
  started_at: number;
  files: number;
  bytes_freed: number;
  skipped: number;
}

export interface CacheResult {
  bytes_freed: number;
  files_deleted: number;
  files_skipped: number;
  skipped: CacheSkip[];
  run: CacheRun;
}

export interface CacheProgressEvent {
  category: CacheCategory;
  files_done: number;
  files_total: number;
  bytes_done: number;
  phase: "scan" | "clean";
}

export interface RunningInfo {
  game_id: number;
  pid: number;
  seconds: number;
  boosted: boolean;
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
  helper_connected: boolean;
  steam_root: string | null;
  steam_running: boolean;
}

export interface ScanSummary {
  found: number;
  added: number;
  updated: number;
  skipped: number;
}

export type BoostStep =
  | "snapshot"
  | "power_plan"
  | "ram_trim"
  | "game_mode"
  | "hags"
  | "gpu_binding"
  | "background_throttle"
  | "cache_clean"
  | "process_tune"
  | "restore";

export type StepStatus =
  | "pending"
  | "running"
  | "ok"
  | "warning"
  | "failed"
  | "skipped";

export interface BoostStepEvent {
  game_id: number;
  step: BoostStep;
  status: StepStatus;
  detail: string;
}

export interface GameStartedEvent {
  game_id: number;
  pid: number;
  boosted: boolean;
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

export interface HelperStatusEvent {
  connected: boolean;
}

export type QuickBoostMode = "safe" | "performance";

export interface PowerPlan {
  guid: string;
  name: string;
  active: boolean;
}

export interface BackgroundApp {
  pid: number;
  name: string;
  exe_path: string;
  priority: number | null;
  memory: number;
}

export interface StartupApp {
  name: string;
  command: string;
  hive: string;
  enabled: boolean;
  own: boolean;
}

export interface HistoryEntry {
  id: number;
  at: number;
  kind: string;
  summary: string;
  undo: unknown | null;
}

export interface GameStat {
  game_id: number;
  name: string;
  playtime_seconds: number;
  favorite: boolean;
}

export interface DayStat {
  /** `YYYY-MM-DD` (UTC). */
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

# Redline Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build Redline, a single-exe Tauri 2 Windows game launcher whose core is a toggleable boost pipeline, a Recycle-Bin-only cache cleaner, and playtime tracking for a thin library (manual `.exe` + Steam).

**Architecture:** One Rust crate `redline` (lib + bin). `main.rs` checks `--helper` before Tauri starts: helper mode runs a named-pipe server for the few admin-only Win32 ops; normal mode runs Tauri with a managed `AppState` (SQLite behind `Mutex<Connection>`, settings, running-game registry, helper client, current cache plan). Win32 calls are isolated in `win/*`; pure decisions (parsers, safety rules, P-core selection, throttle targets, restore logic, reconciliation) are plain functions with unit tests. A React 18 SPA talks to the backend only through typed `invoke` wrappers and Tauri events.

**Tech Stack:** Rust 1.100 (`tauri` 2, `rusqlite` 0.44 bundled, `windows` 0.101, `walkdir` 3, `notify` 9, `tokio` 1, `serde`), Vite 6, React 18.3, TypeScript 5.9, Tailwind 3.4, Framer Motion 12, zustand 5, lucide-react, `@tauri-apps/api` 2.13, `@tauri-apps/cli` 2.13, `@tauri-apps/plugin-dialog` 2.9.

**Spec:** `docs/superpowers/specs/2026-12-20-redline-design.md` (read alongside this plan).

## Global Constraints

- Launcher is **never** elevated; games spawn from the unelevated launcher. Only power-plan changes and standby purge go through the helper (`Redline.exe --helper --pipe <name> --token <token>`).
- No `powercfg`, `cmd`, or shell subprocesses for system changes — direct Win32 calls only. Games launch via `CreateProcessW` (no shell).
- DB at `%LOCALAPPDATA%\Redline\redline.db`; covers at `%LOCALAPPDATA%\Redline\covers\`. Product `Redline`, identifier `com.redline.launcher`, main window label `main`.
- Cache deletion goes through the Recycle Bin only (`SHFileOperationW` + `FOF_ALLOWUNDO`); no hard delete anywhere in the cleaner. Locked files and non-recyclable files are skipped and reported. Never touch `steamapps\common`, `steamapps\workshop\content`, `userdata`, Documents, Saved Games, `%APPDATA%`, `screenshots`/`saves`/`mods` folders, or `.sav/.save/.sfs/.slot` files.
- Job object for launched games has **no** kill-on-close; Stop is explicit `TerminateJobObject`.
- One boost at a time; snapshot persisted to settings key `boost.active` before any change; restores are idempotent and never block.
- Pinned versions: react/react-dom `18.3.1`, vite `6.4.6`, `@vitejs/plugin-react` `4.7.0`, typescript `5.9.3`, tailwindcss `3.4.19`, framer-motion `12.43.0`, zustand `5.1.0`, `@tauri-apps/api` `2.13.0`, `@tauri-apps/cli` `2.13.1`, `@tauri-apps/plugin-dialog` `2.9.0`, `lucide-react` `1.94.0`, `@types/react-dom` `18.3.7`, dev `vitest` `3.2.7` (script `"test": "vitest run"`). Rust: `tauri = "2"` features `["tray-icon","image-png"]`, `rusqlite = "0.44"` feature `bundled`, `windows = "0.101"`, `walkdir = "3"`, `notify = "9"`, `tokio = "1"`, `anyhow = "1"`, `thiserror = "2"`, `chrono = "0.4"`, `rand = "0.9"`, `base64 = "0.22"`, dev `tempfile = "3"`.
- In a fresh PowerShell session prepend cargo to PATH: `$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"`. npm scripts run as `npm.cmd` (`.ps1` shims are blocked by execution policy).
- Release profile: `opt-level = "z"`, `lto = true`, `codegen-units = 1`, `panic = "abort"`, `strip = true`. Final exe `src-tauri/target/release/redline.exe` must be < 30 MB.
- Design tokens: canvas `#08090c`, accents violet `#7c5cff` and cyan `#22d3ee`, glass cards `bg-white/[0.04] backdrop-blur-xl border border-white/[0.08]`, radii 16–20px.
- Event names (exact): `game:started`, `game:tick`, `game:exited`, `library:changed`, `boost:step`, `cache:progress`, `cache:done`, `helper:status`.
- Tauri command names (exact): `list_games`, `add_game`, `add_game_via_dialog`, `update_game`, `remove_game`, `set_cover_via_dialog`, `get_cover`, `scan_steam`, `boost_and_launch`, `launch_game`, `stop_game`, `running_games`, `cancel_pending_launch`, `get_settings`, `save_settings`, `get_system_report`, `scan_caches`, `clean_caches`, `get_cache_history`, `ensure_helper`, `pick_watched_folder`, `open_data_folder`.

## Review Focus

Five inputs/conditions the spec implies but no feature bullet names; each has a test pinned in the listed task.

1. **Reparse points and non-recyclable volumes** — a junction inside a cache root, or a Recycle Bin that refuses a file (removable volume, size limit, open handle). Expected: never followed, never hard-deleted, skipped with reason. (Task 7)
2. **Killing a game that has children or a launcher parent** — attached-mode Stop must kill the game PID and its descendants only, never Steam/Explorer above it; Stop on a launched game kills the job tree. (Task 5, Task 9)
3. **PID reuse before restore** — a throttled PID dies and is reused; restore must check the exe name matches the record before touching its priority. (Task 8)
4. **Launcher killed after the snapshot, before launch or mid-game** — `boost.active` survives and the next startup restores power plan and throttled priorities once. (Task 8, Task 10)
5. **Quoted args and non-ASCII paths** — `"C:\Récré Games\My Game\game.exe"` with arguments like `-lang "pt-BR" -dx12`: args split quote-aware, spawn path uses UTF-16, DB round-trips Unicode. (Task 2, Task 9)

---

## File Structure

```
redline/
  package.json  vite.config.ts  tsconfig.json  tsconfig.node.json
  tailwind.config.js  postcss.config.js  index.html  .gitignore  README.md
  build.ps1  dev.ps1  scripts/gen-icons.mjs
  src/
    main.tsx  App.tsx  index.css
    lib/types.ts  lib/ipc.ts  lib/format.ts  lib/store.ts  lib/select.ts
    lib/format.test.ts  lib/select.test.ts
    components/  TitleBar Sidebar Toggle Modal ProgressBar Toasts CoverArt
                 GameCard GameRow GameDetail LaunchProgressModal EmptyState StatPill
    components/optimizer/  SystemReportStrip BoostToggles CacheCleaner CachePlanModal
    views/  LibraryView OptimizerView SettingsView
  src-tauri/
    Cargo.toml  build.rs  tauri.conf.json  capabilities/default.json  icons/*
    src/
      main.rs  lib.rs  events.rs  state.rs  tray.rs  startup.rs
      db/      mod.rs games.rs sessions.rs settings.rs cache_runs.rs
      win/     mod.rs process.rs topology.rs gpu.rs power.rs memory.rs
               sysstate.rs recycle.rs
      helper/  mod.rs protocol.rs server.rs client.rs
      cache/   mod.rs categories.rs safety.rs scan.rs clean.rs
      library/ mod.rs vdf.rs steam.rs add.rs detect.rs watcher.rs
      launch/  mod.rs args.rs spawn.rs reconcile.rs tracker.rs
      boost/   mod.rs throttle.rs snapshot.rs restore.rs pipeline.rs
      commands/ mod.rs library.rs launch.rs optimizer.rs
```

Test modules live in `#[cfg(test)] mod tests` at the bottom of each pure source file.

---

### Task 1: Toolchain, scaffold, build scripts

**Files:**
- Create: all root config files, `scripts/gen-icons.mjs`, `src-tauri/{Cargo.toml,build.rs,tauri.conf.json,capabilities/default.json,icons/*}`, `src-tauri/src/{main.rs,lib.rs}`, `build.ps1`, `dev.ps1`, `.gitignore`, minimal `src/{main.tsx,App.tsx,index.css}`

**Interfaces:**
- Produces: a compiling Tauri app with one command `ping() -> String` returning `"pong"`, and a working `npm run build`, `cargo test`, `build.ps1`, `dev.ps1`.

- [ ] **Step 1: Establish a working Rust toolchain.** Try MSVC first (needs admin): `winget install --id Microsoft.VisualStudio.2022.BuildTools --override "--passive --wait --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"`, then verify `vswhere -latest -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64` returns a path. If admin is unavailable, try the no-admin fallback: `rustup toolchain install stable-x86_64-pc-windows-gnu; rustup default stable-x86_64-pc-windows-gnu` and use it for every cargo command. Record which toolchain is active in the README. Expected: `cargo new --bin t` + `cargo build` succeeds in a temp dir.
- [ ] **Step 2: `git init` inside `redline/`** (the workspace root is not a repo and holds unrelated projects). Add `.gitignore`: `node_modules/`, `dist/`, `src-tauri/target/`, `src-tauri/gen/`, `*.log`.
- [ ] **Step 3: Create the frontend config.** `package.json` scripts: `dev` = `vite`, `build` = `tsc --noEmit && vite build`, `preview` = `vite preview`, `tauri` = `tauri`. `vite.config.ts`: port 1420 strictPort, `clearScreen: false`, `envPrefix: ["VITE_","TAURI_"]`, `server.watch.ignored: ["**/src-tauri/**"]`. `tsconfig.json`: strict, `noUnusedLocals`, `noUnusedParameters`, `moduleResolution: "bundler"`, `jsx: "react-jsx"`, include `src`. Tailwind 3.4 config with `content: ["./index.html","./src/**/*.{ts,tsx}"]` and `darkMode: "class"`; `index.html` has `<html class="dark">`.
- [ ] **Step 4: Generate icons** with `scripts/gen-icons.mjs` (pure Node: zlib + manual CRC32 PNG writer; draws a 256px rounded-square violet→cyan gradient with a white "R"-like bolt; writes `icons/32x32.png`, `icons/128x128.png`, `icons/128x128@2x.png`, `icons/icon.ico` wrapping the 256px PNG). Run `node scripts/gen-icons.mjs` and confirm files exist and are non-empty.
- [ ] **Step 5: Create `src-tauri` config.** `Cargo.toml` per Global Constraints with `[lib] name = "redline_lib" crate-type = ["staticlib","cdylib","rlib"]` and `[[bin]] name = "redline" path = "src/main.rs"`. `tauri.conf.json` per the spec §7.1: window `main`, 1280×800, min 1024×680, `decorations: false`, `backgroundColor: "#08090c"`, `bundle.targets: ["nsis"]`, `frontendDist: "../dist"`, `devUrl: "http://localhost:1420"`. `capabilities/default.json` permissions: `core:default`, `dialog:default`, `core:window:allow-start-dragging`, `core:window:allow-minimize`, `core:window:allow-toggle-maximize`, `core:window:allow-close`, `core:window:allow-show`, `core:window:allow-set-focus`, `core:window:allow-is-maximized`.
- [ ] **Step 6: Minimal `lib.rs` / `main.rs`.** `lib.rs` exposes `#[tauri::command] fn ping() -> String { "pong".into() }` and `pub fn run() { tauri::Builder::default().plugin(tauri_plugin_dialog::init()).invoke_handler(tauri::generate_handler![ping]).run(tauri::generate_context!()).expect("error while running tauri application"); }`. `main.rs`: `#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]` and `fn main() { redline_lib::run() }` (helper branch arrives in Task 6). `build.rs`: `fn main() { tauri_build::build() }`.
- [ ] **Step 7: Build and verify.** Run `npm.cmd install`, `npm.cmd run build` (expect exit 0), `cargo test --manifest-path src-tauri/Cargo.toml` (expect 0 tests, exit 0), then `npm.cmd run tauri build -- --no-bundle` (expect `src-tauri/target/release/redline.exe`).
- [ ] **Step 8: Write `dev.ps1` and `build.ps1`.** `dev.ps1`: prepend cargo to PATH, `npm.cmd install` if `node_modules` missing, `npm.cmd run tauri dev`. `build.ps1`: prepend cargo to PATH; check `node`, `cargo`, and (for MSVC) `link.exe` / (for GNU) `gcc` on PATH, exiting with a clear message naming the missing piece; `npm.cmd ci` (fallback `npm.cmd install` if no lockfile); `npm.cmd run build`; `cargo test --manifest-path src-tauri/Cargo.toml`; `npm.cmd run tauri build -- --no-bundle`; print exe path and size; exit 1 if size > 30 MB.
- [ ] **Step 9: Commit.** `git add -A && git commit -m "chore: scaffold Tauri 2 + React 18 + Tailwind project with build scripts"`.

### Task 2: SQLite layer

**Files:**
- Create: `src-tauri/src/db/mod.rs`, `db/games.rs`, `db/sessions.rs`, `db/settings.rs`, `db/cache_runs.rs`; declare `pub mod db;` in `lib.rs`; add `tempfile` to dev-dependencies.

**Interfaces:**
- Produces:
  - `db::Db` with `open(path: &Path) -> Result<Db>`, `open_in_memory() -> Result<Db>`, `with_conn<T>(&self, f: impl FnOnce(&Connection) -> anyhow::Result<T>) -> anyhow::Result<T>`. `open` creates parent dirs and runs `migrate` guarded by `PRAGMA user_version` (version 1 = the four tables in spec §7.2; foreign keys ON).
  - `db::games`: `struct Game { id: i64, name: String, description: String, exe_path: String, args: String, cover_path: Option<String>, install_dir: Option<String>, install_size: i64, source: String, external_id: Option<String>, temp_dirs: Vec<String> (#[serde(with json string in DB]), added_at: i64, last_played: Option<i64>, playtime_seconds: i64, favorite: bool }` (Serialize + Deserialize + Clone + Debug + PartialEq); `struct NewGame { name: String, description: String, exe_path: String, args: String, cover_path: Option<String>, install_dir: Option<String>, install_size: i64, source: String, external_id: Option<String>, temp_dirs: Vec<String> }`; `struct GamePatch { name: Option<String>, description: Option<String>, args: Option<String>, cover_path: Option<Option<String>>, temp_dirs: Option<Vec<String>>, favorite: Option<bool> }` (Serialize + Deserialize; `#[serde(default)]` on every field).
  - `list_games(conn) -> Result<Vec<Game>>` (ordered by name COLLATE NOCASE), `get_game(conn, id) -> Result<Game>`, `find_by_exe(conn, exe_path: &str) -> Result<Option<Game>>` (case-insensitive on `exe_path`), `upsert_game(conn, new: &NewGame) -> Result<Game>` (on `exe_path` conflict updates only `name`, `install_dir`, `install_size`, `external_id`; never touches description/args/cover/favorite/temp_dirs), `update_game(conn, id, patch: &GamePatch) -> Result<Game>`, `delete_game(conn, id) -> Result<()>` (cascades sessions), `add_playtime(conn, id, seconds: i64, now: i64) -> Result<()>` (adds to `playtime_seconds`, sets `last_played = now`).
  - `db::sessions`: `struct Session { id: i64, game_id: i64, started_at: i64, ended_at: Option<i64>, seconds: i64 }`; `open_session(conn, game_id, started_at) -> Result<i64>`; `save_session(conn, session_id, seconds) -> Result<()>`; `close_session(conn, session_id, ended_at, seconds) -> Result<()>`; `open_sessions(conn) -> Result<Vec<Session>>`; `resume_session(conn, session_id, new_started_at: i64) -> Result<()>` (sets `started_at`, `ended_at = NULL`); `close_session_at_saved(conn, session_id) -> Result<()>` (sets `ended_at = started_at + seconds`).
  - `db::settings`: `struct Settings` (fields per spec: `boost: BoostSettings`, `watched_folders: Vec<String>`, `steam_ignored_appids: Vec<String>`, `minimize_to_tray: bool`, `startup_with_windows: bool`, `tray_quick_launch: bool`, `shader_warning_ack: bool`, `helper_consent: bool`), `struct BoostSettings { power_plan, process_priority, pcore_affinity, background_throttle, throttle_browsers, throttle_spotify, throttle_onedrive, throttle_rgb, throttle_launchers, game_mode, gpu_binding, ram_trim, cache_before_launch: bool, power_target: PowerTarget (Ultimate|High, serde snake_case), throttle_extra: Vec<String>, cache: CacheToggles }`, `struct CacheToggles { directx, nvidia, amd, steam, windows_temp, game_temp: bool }` with `CacheToggles::enabled_for(&self, cat: CacheCategory) -> bool`; both structs `#[serde(default)]`; `PowerTarget` is defined here (`#[serde(rename_all = "snake_case")]`, `Default` = `Ultimate`); `CacheCategory` is imported from `cache::categories` — Task 7 owns the real definition, so for Task 2 create `cache/mod.rs` (`pub mod categories;`) and `cache/categories.rs` holding only that enum with the serde attributes Task 7 specifies. Defaults: all boost toggles true except `throttle_rgb`, `throttle_launchers`, `cache_before_launch` false; `power_target = Ultimate`; `cache` all true; general: `minimize_to_tray = true`, `tray_quick_launch = true`, rest false/empty. Functions: `load_settings(conn) -> Result<Settings>` (key `"settings"` JSON, default if missing), `save_settings(conn, &Settings) -> Result<()>`, `get_json<T: DeserializeOwned + Default>(conn, key) -> Result<T>`, `set_json<T: Serialize>(conn, key, &T) -> Result<()>`, `delete_key(conn, key) -> Result<()>`.
  - `db::cache_runs`: `struct CacheRun { id: i64, started_at: i64, files: i64, bytes_freed: i64, skipped: i64 }`; `record_cache_run(conn, started_at, files, bytes_freed, skipped) -> Result<CacheRun>`; `list_cache_runs(conn, limit: u32) -> Result<Vec<CacheRun>>` newest first.
- Consumes: nothing (first backend module).

- [ ] **Step 1: Write failing tests** in `db/mod.rs` (tests) and per-repo test modules:
  - `open_creates_schema_and_sets_user_version`: in-memory `Db::open_in_memory()` then `PRAGMA user_version` == 1.
  - `round_trips_unicode_paths_and_json_temp_dirs`: `NewGame { exe_path: r"C:\Récré Games\My Game\game.exe", temp_dirs: vec![r"D:\tmp\spiel".into()], .. }` → `get_game` equals it.
  - `upsert_on_exe_path_preserves_manual_fields`: insert, `update_game` args `-dx12` + favorite true, upsert again with new name → args/favorite kept, name/install_size updated, still one row.
  - `update_game_patch_only_touches_some_fields`: patch `GamePatch { args: Some("-nojoy".into()), ..Default::default() }` (derive `Default`) leaves name/favorite intact.
  - `delete_game_cascades_sessions`.
  - `sessions_save_close_and_open_listing`: `open_session` → `save_session(30)` → `open_sessions` has 1 with `ended_at: None` → `close_session_at_saved` sets `ended_at == started_at + 30`.
  - `settings_defaults_and_round_trip`: `load_settings` on empty DB equals `Settings::default()`; mutate `throttle_rgb = true`, `throttle_extra = vec!["obs64.exe".into()]`, `power_target = High`; `save_settings` then `load_settings` equals it. Also assert defaults listed above explicitly.
  - `json_setting_round_trip_and_delete`: `set_json(conn, "boost.active", &json!({"game_id": 3}))` → `get_json::<serde_json::Value>` returns it → `delete_key` → `get_json::<Option<serde_json::Value>>` returns None.
  - `cache_run_records_and_lists_newest_first`.
- [ ] **Step 2: Run tests, expect failure** (`cargo test db::` → compile error / not yet implemented).
- [ ] **Step 3: Implement** the four repos and `Db` as specified. Use parameterized SQL only; store `temp_dirs` as a JSON TEXT column; convert `favorite`/booleans with `i64 != 0`.
- [ ] **Step 4: Run `cargo test db::` → all pass.**
- [ ] **Step 5: Commit** `feat: add SQLite schema, migrations, and repositories`.

### Task 3: Win32 wrappers — processes and CPU topology

**Files:**
- Create: `src-tauri/src/win/mod.rs`, `win/process.rs`, `win/topology.rs`

**Interfaces:**
- Produces (in `win::process`):
  - `#[derive(Clone, Debug, PartialEq)] pub struct ProcessEntry { pub pid: u32, pub parent_pid: u32, pub exe_path: String, pub name: String }` (`name` = lowercase file name, e.g. `chrome.exe`).
  - `pub fn snapshot_processes() -> Vec<ProcessEntry>` (Toolhelp32 snapshot + `QueryFullProcessImageNameW`; inaccessible processes skipped; never panics).
  - `pub fn find_by_exe_path<'a>(procs: &'a [ProcessEntry], exe_path: &str) -> Option<&'a ProcessEntry>` (case-insensitive, ignores trailing slash/whitespace differences).
  - `pub fn get_priority(pid: u32) -> anyhow::Result<u32>`; `pub fn set_priority(pid: u32, class: u32) -> anyhow::Result<()>`; constants `PRIORITY_IDLE = 0x40`, `PRIORITY_NORMAL = 0x20`, `PRIORITY_HIGH = 0x80`.
  - `pub fn kill_tree(pid: u32) -> anyhow::Result<()>` — collect descendants (transitive children) from `snapshot_processes()` and terminate them, then the root; loop until no new children appear (max 8 passes).
  - `pub fn descendants_of(procs: &[ProcessEntry], root_pid: u32) -> Vec<u32>` — **pure**, excludes the root.
  - `pub struct ProcHandle(pub HANDLE)` with `unsafe impl Send` + `unsafe impl Sync`; `pub fn raw(&self) -> HANDLE`; `pub fn from_raw(h: HANDLE) -> ProcHandle`; `pub fn current_exe_name(pid: u32) -> Option<String>` (lowercase exe file name via `open_process(pid)` + `QueryFullProcessImageNameW`).
  - `pub fn open_process(pid: u32) -> anyhow::Result<ProcHandle>` (access `PROCESS_QUERY_LIMITED_INFORMATION | SYNCHRONIZE | PROCESS_TERMINATE`); `pub fn wait_process(handle: &ProcHandle, timeout_ms: u32) -> bool` (true when the process has exited/signaled).
- Produces (in `win::topology`):
  - `#[derive(Clone, Copy, Debug, PartialEq)] pub struct CpuSet { pub id: u32, pub efficiency_class: u8 }`
  - `pub fn cpu_sets() -> Vec<CpuSet>` (via `GetSystemCpuSetInformation`, all sets in the system).
  - `pub fn select_pcore_sets(sets: &[CpuSet]) -> Option<Vec<u32>>` — **pure**: `None` when fewer than 2 distinct efficiency classes, or when the max class covers every set; otherwise `Some(ids with the maximum efficiency_class, ascending)`.
  - `#[derive(Clone, Debug, PartialEq)] pub struct PcoreResult { pub applied: bool, pub detail: String }`
  - `pub fn apply_pcore_affinity(pid: u32) -> anyhow::Result<PcoreResult>` — calls `select_pcore_sets(&cpu_sets())`; on `None` returns `applied: false, detail: "not a hybrid CPU"`; on `Some(ids)` uses `SetProcessDefaultCpuSets` when there are > 64 sets or more than one processor group, else `SetProcessAffinityMask` (group 0 mask built from ids); detail e.g. `"16 P-cores"`.
- Consumes: nothing.

- [ ] **Step 1: Write failing tests.** In `win/process.rs`: `descendants_returns_children_and_grandchildren_only` (tree 1→2→3, 2→4, 5 sibling → `descendants_of(&procs, 2) == [3, 4]` sorted, root excluded, unrelated 5 excluded); `find_by_exe_path_is_case_insensitive_and_exact` (`C:\Games\A\Game.exe` matches `c:\games\a\game.exe`, not `...\Game.exe.bak` or `OtherGame.exe`). In `win::topology`: `select_pcore_ignores_smt_siblings_and_ecores` (sets with class 1 ids 0,1 and class 0 ids 2..7 → `Some(vec![0,1])`); `select_pcore_returns_none_for_uniform_cpu` (all class 0 → `None`); `select_pcore_returns_none_when_single_class_covers_all`; `select_pcore_none_for_empty_and_single`.
- [ ] **Step 2: Run tests → fail to compile.**
- [ ] **Step 3: Implement** the wrappers with the `windows` crate (`Win32_System_Diagnostics_ToolHelp`, `Win32_System_Threading`, `Win32_System_ProcessStatus`, `Win32_System_SystemInformation`, `Win32_System_SystemServices` features). All unsafe blocks stay inside these two files.
- [ ] **Step 4: Run `cargo test win::` → pass; `cargo build` → clean.**
- [ ] **Step 5: Commit** `feat: add Win32 process and CPU topology wrappers`.

### Task 4: Win32 wrappers — power, memory, registry state, GPU, recycle

**Files:**
- Create: `src-tauri/src/win/power.rs`, `win/memory.rs`, `win/sysstate.rs`, `win/gpu.rs`, `win/recycle.rs`; add modules to `win/mod.rs`.

**Interfaces:**
- `win::power`: `pub const PLAN_HIGH_PERFORMANCE: &str = "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c";`, `pub const PLAN_ULTIMATE_PERFORMANCE: &str = "e9a42b02-d5df-448d-aa00-03f14749eb61";`, `pub fn active_plan_guid() -> anyhow::Result<String>` (lowercase braced-less GUID), `pub fn set_active_plan(guid: &str) -> anyhow::Result<()>`, `pub fn power_scheme_exists(guid: &str) -> bool`, `pub fn plan_friendly_name(guid: &str) -> Option<String>`.
- `win::memory`: `pub fn purge_standby_list() -> anyhow::Result<u64>` — enable `SeProfileSingleProcessPrivilege` on the current process token, call `NtSetSystemInformation(SystemMemoryListInformation, MemoryPurgeStandbyList=4)`, return pages freed (0 if the API does not report).
- `win::sysstate`: `pub fn game_mode_enabled() -> bool` (HKCU `Software\Microsoft\GameBar` `AutoGameModeEnabled` DWORD == 1), `pub fn ensure_game_mode() -> anyhow::Result<bool>` (returns `true` if it changed the value), `#[derive(Clone, Copy, Debug, PartialEq, Eq)] pub enum HagsMode { Enabled, Disabled, Unknown }`, `pub fn hags_mode() -> HagsMode` (HKLM `SYSTEM\CurrentControlSet\Control\GraphicsDrivers` `HwSchMode`: 2 → Enabled, 1 → Disabled, else Unknown), `pub fn hags_mode_from_value(v: Option<u32>) -> HagsMode` (**pure**).
- `win::gpu`: `#[derive(Clone, Debug, PartialEq, Serialize)] pub struct AdapterInfo { pub name: String, pub dedicated_vram: u64, pub is_software: bool }`; `pub fn enumerate_adapters() -> Vec<AdapterInfo>` (DXGI `CreateDXGIFactory1` → `EnumAdapters1`; software = `DXGI_ADAPTER_FLAG_SOFTWARE`); `pub fn needs_gpu_binding(adapters: &[AdapterInfo]) -> bool` (**pure**: `adapters.iter().filter(|a| !a.is_software).count() >= 2`); `pub fn gpu_preference_value() -> &'static str { "GpuPreference=2;" }`; `pub fn set_gpu_preference(exe_path: &str) -> anyhow::Result<()>` (HKCU `Software\Microsoft\DirectX\UserGpuPreferences`, value name = full exe path, REG_SZ `GpuPreference=2;`); `pub fn get_gpu_preference(exe_path: &str) -> Option<String>`.
- `win::recycle`: `#[derive(Clone, Debug, PartialEq)] pub enum RecycleOutcome { Recycled, Skipped(String) }`; `pub fn probe_deletable(path: &Path) -> Result<(), String>` (open with `DELETE` access and share mode READ|WRITE|DELETE; `Err(reason)` on sharing violation/access denied); `pub fn recycle_path(path: &Path) -> RecycleOutcome` (`SHFileOperationW`, `FOF_ALLOWUNDO | FOF_SILENT | FOF_NOCONFIRMATION | FOF_NOERRORUI | FOF_NORECURSION`, single path, double-NUL terminated; any failure → `Skipped`, **never** falls back to permanent delete).
- Registry helpers private to `sysstate`/`gpu`/`power` modules.
- Consumes: nothing.

- [ ] **Step 1: Write failing tests.** `win::sysstate`: `hags_mode_from_value_maps_2_enabled_1_disabled_else_unknown`; `win::gpu`: `needs_gpu_binding_true_for_igpu_plus_dgpu`, `false_for_single_adapter_or_software_only`, `gpu_preference_value_is_exact` (`"GpuPreference=2;"`). `win::power`: `plan_guids_are_lowercase_braced_less`. Integration (run on this machine, ignored if APIs unavailable): `active_plan_guid_returns_a_guid` asserting 36 chars.
- [ ] **Step 2: Run tests → fail.**
- [ ] **Step 3: Implement** with features `Win32_System_Power`, `Win32_Security`, `Win32_System_LibraryLoader` (for `NtSetSystemInformation` from `ntdll.dll`), `Win32_System_Memory`, `Win32_System_Registry`, `Win32_Graphics_Dxgi`, `Win32_Graphics_Dxgi_Common`, `Win32_UI_Shell`, `Win32_Storage_FileSystem`, `Win32_System_Threading`.
- [ ] **Step 4: Run `cargo test win::` → pass.**
- [ ] **Step 5: Commit** `feat: add Win32 power, memory, GPU, registry, and recycle wrappers`.

### Task 5: Library core — VDF/ACF parsing, Steam scan, add game

**Files:**
- Create: `src-tauri/src/library/{mod.rs,vdf.rs,steam.rs,add.rs,detect.rs}`, `src-tauri/src/win/fileinfo.rs`; declare modules in `lib.rs` / `win/mod.rs`.

**Interfaces:**
- `library::vdf`: `pub enum Vdf { Str(String), Obj(Vec<(String, Vdf)>) }`; `Vdf::parse(input: &str) -> anyhow::Result<Vdf>` (quoted strings with `\"` and `\\` escapes, bare tokens, `{`/`}` blocks, keys lowercased, `//` line comments skipped); `Vdf::get(&self, key: &str) -> Option<&Vdf>`; `Vdf::as_str(&self) -> Option<&str>`.
- `library::steam`: `pub struct SteamApp { pub appid: String, pub name: String, pub installdir: String, pub size_on_disk: u64 }`; `pub struct SteamGame { pub appid: String, pub name: String, pub install_dir: PathBuf, pub exe_path: PathBuf, pub size_on_disk: u64 }`; `pub fn parse_library_folders(text: &str) -> Vec<PathBuf>` (each `path` value under `libraryfolders`, as a library root, not yet joined with `steamapps`); `pub fn parse_appmanifest(text: &str) -> Option<SteamApp>`; `pub fn find_game_exe(install_dir: &Path, name: &str) -> Option<PathBuf>`; `pub fn steam_root() -> Option<PathBuf>` (HKCU `Software\Valve\Steam` `SteamPath`); `pub fn scan_steam(root: &Path) -> Vec<SteamGame>`.
- `win::fileinfo`: `pub fn file_description(path: &Path) -> Option<String>` (Win32 version info `FileDescription`, trimmed, `None` if empty/missing).
- `library::add`: `pub fn default_name_from(exe: &Path, file_description: Option<&str>) -> String` (use description unless empty; else stem split on `_`, `-`, spaces and camel-case boundaries → Title Case kept words; e.g. `eldenring` → `Eldenring`, `hollow_knight` → `Hollow Knight`); `pub fn dir_size(dir: &Path, max_depth: u32) -> u64` (walkdir, no symlink/reparse follow); `pub fn detect_cover(install_dir: &Path) -> Option<PathBuf>` (first of `cover.{jpg,jpeg,png,webp}`, `folder.{jpg,png}`, `header.{jpg,png}` directly in `install_dir`); `pub fn add_game_from_path(db: &Db, exe: &Path) -> anyhow::Result<Game>` (exe must exist with `.exe` extension; description from `file_description`; install dir = parent; size = `dir_size(parent, 2)`; cover = `detect_cover`; `source = "manual"`; `upsert_game`).
- `library::detect`: `#[derive(Clone, Debug, Default, PartialEq, Serialize)] pub struct ScanSummary { pub found: usize, pub added: usize, pub updated: usize, pub skipped: usize }`; `pub fn import_steam_games(db: &Db, games: &[SteamGame], ignored_appids: &[String]) -> anyhow::Result<ScanSummary>` (existing `exe_path` → updated; new → added; ignored appid or no exe → skipped; never touches manual fields because it goes through `upsert_game`); `pub fn scan_steam_into_db(db: &Db, ignored_appids: &[String]) -> anyhow::Result<ScanSummary>` (returns default summary if `steam_root()` is `None`).
- Consumes: `db::games` (Task 2), `db::Db`, `win::fileinfo` internals from Task 4's windows crate setup.

- [ ] **Step 1: Write failing tests.**
  - `vdf::tests::parses_library_folders_with_escaped_windows_paths`: text `"libraryfolders" { "0" { "path" "C:\\Program Files (x86)\\Steam" } "1" { "path" "D:\\SteamLibrary" "apps" { "570" "123" } } }` → `parse_library_folders` == `[C:\Program Files (x86)\Steam, D:\SteamLibrary]`.
  - `vdf::tests::parses_bare_tokens_and_comments`.
  - `steam::tests::parses_appmanifest_fields`: `AppState { "appid" "570" "name" "Dota 2" "installdir" "dota 2 beta" "SizeOnDisk" "51234567890" }` → `SteamApp { appid: "570", name: "Dota 2", installdir: "dota 2 beta", size_on_disk: 51234567890 }`; missing name → `None`.
  - `steam::tests::find_game_exe_skips_redist_and_picks_folder_match`: tempdir `Hades/` containing `Hades.exe`, `UnityCrashHandler64.exe`, `unins000.exe`, `_CommonRedist/vcredist/vc_redist.x64.exe` → `Some(Hades/Hades.exe)`; two levels deep `Elden Ring/Game/eldenring.exe` → found; largest-file tie-break when no name match.
  - `steam::tests::scan_steam_reads_all_libraries`: tempdir steam root with `steamapps/libraryfolders.vdf` pointing to a second tempdir; both have `appmanifest_*.acf` + fake exe → 2 games with resolved exe paths.
  - `add::tests::default_name_prefers_file_description_then_pretty_stem`: `(…\hollow_knight.exe, Some("Hollow Knight"))` → `"Hollow Knight"`; `(…\hollow_knight.exe, None)` → `"Hollow Knight"`; `(…\eldenring.exe, Some("  "))` → `"Eldenring"`.
  - `add::tests::dir_size_sums_files_within_depth`: tempdir nested files (sizes 100, 200 at depth 1–2, 50 at depth 4) with `max_depth 2` → 300.
  - `detect::tests::import_steam_is_idempotent_and_skips_ignored`: import twice → first `{found: 2, added: 2}`, second `{found: 2, added: 0, updated: 2}`, ignored appid → skipped 1, row count 1; pre-existing manual game with same exe keeps `args = "-dx12"`.
- [ ] **Step 2: Run `cargo test library::` → fail.**
- [ ] **Step 3: Implement** the modules per Interfaces. Excluded exe name substrings for `find_game_exe`: `unins`, `vcredist`, `vc_redist`, `dxsetup`, `dxwebsetup`, `dotnet`, `oalinst`, `prereq`, `easyanticheat`, `battleye`, `crash`, `redist`, `setup`, `install`; excluded directory names (lowercase): `_commonredist`, `redist`, `support`, `tools`, `engine`, `directx`, `easyanticheat`, `battleye`, `installers`. Ranking: normalized stem equals normalized folder name or normalized game name first, then largest file size.
- [ ] **Step 4: Run `cargo test library::` → pass.**
- [ ] **Step 5: Commit** `feat: add VDF/ACF parsing, Steam detection, and manual game add`.

### Task 6: Elevated helper — protocol, server, client

**Files:**
- Create: `src-tauri/src/helper/{mod.rs,protocol.rs,server.rs,client.rs}`; update `src-tauri/src/main.rs` to branch on `--helper`.

**Interfaces:**
- `helper::protocol`:
  - `#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)] #[serde(rename_all = "snake_case")] pub enum HelperOp { Ping, PowerGet, PowerSet, MemoryPurge, HagsGet }`
  - `pub struct HelperRequest { pub id: u64, pub op: HelperOp, #[serde(default)] pub guid: Option<String> }`
  - `pub struct HelperResponse { pub id: u64, pub ok: bool, #[serde(default)] pub value: Option<serde_json::Value>, #[serde(default)] pub error: Option<String> }`
  - `pub fn encode_frame<T: Serialize>(v: &T) -> Vec<u8>` (u32 LE length + JSON); `pub fn decode_frame<T: DeserializeOwned>(buf: &[u8]) -> anyhow::Result<(T, usize)>`; `pub trait HelperOps { fn power_get(&self) -> anyhow::Result<String>; fn power_set(&self, guid: &str) -> anyhow::Result<()>; fn memory_purge(&self) -> anyhow::Result<u64>; fn hags_get(&self) -> anyhow::Result<String>; }`; `pub fn dispatch(req: &HelperRequest, ops: &dyn HelperOps) -> HelperResponse` (Ping → value `"pong"`; PowerGet → guid string; PowerSet requires `guid` else error `"missing guid"`; MemoryPurge → pages freed number; HagsGet → `"enabled"|"disabled"|"unknown"`; any `Err` → `ok: false, error: Some(msg)`).
  - `pub struct WinHelperOps;` implementing `HelperOps` with `win::power`, `win::memory::purge_standby_list`, `win::sysstate::hags_mode`.
- `helper::server`: `pub fn run_helper(pipe_name: &str, token: &str) -> !` — `CreateNamedPipeW` on `\\.\pipe\<pipe_name>` (byte mode, one instance), wait for client, read the first line, compare to `token` (constant-time byte compare helper `pub fn tokens_match(a: &[u8], b: &[u8]) -> bool`, tested), reject mismatch by exiting; then loop: read frame → `dispatch` → write frame; track last activity; a watchdog thread exits the process after 15 min idle; exits on EOF/error.
- `helper::client`: `pub struct HelperClient { pipe_name: String, token: String, pipe: std::fs::File, next_id: u64 }` with `connect(pipe_name: &str, token: &str, timeout: Duration) -> anyhow::Result<HelperClient>` (retry opening `\\.\pipe\<pipe_name>` every 150 ms until timeout; first write `token\n`), `call(&mut self, op: HelperOp, guid: Option<&str>) -> anyhow::Result<HelperResponse>` (increments id; on io error returns Err so the caller drops the client). `pub fn spawn_helper(pipe_name: &str, token: &str) -> anyhow::Result<()>` (current_exe with `--helper --pipe <pipe_name> --token <token>`, `ShellExecuteExW` verb `runas`, `SW_HIDE`; error if the user declines UAC).
- `helper::mod`: `pub fn ensure_helper(app: &tauri::AppHandle, state: &AppState) -> bool` — if `state.helper` holds a live client (`ping` succeeds) return true; else pipe name `redline-helper-<std::process::id()>`, token = 64 hex chars from `rand`, `spawn_helper`, `HelperClient::connect(..., Duration::from_secs(20))`; on success store in `state.helper`, emit `helper:status { connected: true }`, return true. Emits `{ connected: false }` on failure. `pub fn call_helper(state: &AppState, op: HelperOp, guid: Option<&str>) -> Option<HelperResponse>` — returns `None` when no helper or the call fails (drops dead client).
- `main.rs`: parse args; `--helper --pipe <p> --token <t>` → `redline_lib::helper::server::run_helper(&p, &t)`; otherwise `redline_lib::run()`.
- `AppState` (defined in `state.rs` in this task with what exists so far: `helper: Mutex<Option<HelperClient>>`; later tasks add fields).
- Consumes: `win::power`, `win::memory`, `win::sysstate` (Task 4).

- [ ] **Step 1: Write failing tests** in `protocol.rs`: `frame_round_trip_and_incomplete_buffer_rejected` (`decode_frame::<HelperRequest>` on a buffer missing the last 2 bytes → `Err`); `dispatch_maps_each_op_with_mock_ops` (mock returns fixed values; assert `Ping` → `ok, "pong"`; `PowerGet` → `"381b4222-f694-41f0-9685-ff5bb260df2e"`; `PowerSet { guid: None }` → `ok: false` error contains `guid`; `MemoryPurge` → numeric 1234; `HagsGet` → `"enabled"`); `dispatch_turns_op_errors_into_failed_response`; `tokens_match_is_length_and_content_sensitive`.
- [ ] **Step 2: Run `cargo test helper::` → fail.**
- [ ] **Step 3: Implement** protocol, ops, server, client, `ensure_helper`, and the `main.rs` branch. Server uses `windows` named-pipe APIs (`Win32_System_Pipes`, `Win32_Storage_FileSystem`, `Win32_Security`); client uses `std::fs::OpenOptions` on the pipe path.
- [ ] **Step 4: `cargo test helper::` → pass; `cargo build` → clean.**
- [ ] **Step 5: Commit** `feat: add elevated helper with named-pipe protocol`.

### Task 7: Cache cleaner — categories, safety, scan, clean

**Files:**
- Create: `src-tauri/src/cache/{mod.rs,categories.rs,safety.rs,scan.rs,clean.rs}`. (`cache::categories::CacheCategory` is referenced by Task 2's settings; if Task 2 stubbed it, move the real definition here.)

**Interfaces:**
- `cache::categories`: `#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)] #[serde(rename_all = "snake_case")] pub enum CacheCategory { #[serde(rename = "directx")] DirectX, Nvidia, Amd, Steam, WindowsTemp, GameTemp }` — JSON literals are exactly `"directx"`, `"nvidia"`, `"amd"`, `"steam"`, `"windows_temp"`, `"game_temp"`; `#[derive(Clone, Debug, Default)] pub struct CacheRoots { pub local_app_data: PathBuf, pub temp: PathBuf, pub steam_root: Option<PathBuf>, pub steam_running: bool, pub steam_appid: Option<String>, pub game_temp_dirs: Vec<PathBuf> }`; `#[derive(Clone, Debug, PartialEq)] pub struct CacheRoot { pub path: PathBuf, pub recursive: bool }`; `pub fn roots_for(cat: CacheCategory, ctx: &CacheRoots) -> Vec<CacheRoot>`:
  - DirectX → `local_app_data/D3DSCache` recursive
  - Nvidia → `local_app_data/NVIDIA/DXCache`, `local_app_data/NVIDIA/GLCache` recursive
  - Amd → `local_app_data/AMD/DxCache`, `local_app_data/AMD/GLCache`, `local_app_data/AMD/DxcCache` recursive
  - Steam → only if `steam_root` is `Some` and `!steam_running`: `<steam>/steamapps/workshop/temp` recursive, plus `<steam>/steamapps/downloading/<appid>` recursive when `steam_appid` is `Some`
  - WindowsTemp → `temp` recursive
  - GameTemp → each `game_temp_dirs` entry recursive
  - `pub fn roots_from_env(steam_root: Option<PathBuf>, steam_running: bool, steam_appid: Option<String>, game_temp_dirs: Vec<PathBuf>) -> CacheRoots` (reads `LOCALAPPDATA`/`TEMP`).
- `cache::safety`: `pub fn is_protected(path: &Path) -> bool`; `pub fn validate_root(root: &Path) -> Result<(), String>`; `pub fn path_is_under(path: &Path, root: &Path) -> bool` (component-wise, case-insensitive on Windows, no string-prefix false positives like `D3DSCache2`).
  Protected (lowercased, backslash-normalized, trailing slash stripped): any path containing the segment pairs `steamapps\common`, `steamapps\workshop\content`, `\userdata\`, `\documents\`, `\saved games\`, `\appdata\roaming\`; any component equal to `screenshots`, `saves`, `savegames`, `mods`; any extension in `sav`, `save`, `sfs`, `slot`. `validate_root` = `Err` when `is_protected(root)` is true or the path is not absolute.
- `cache::scan`: `#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)] pub struct CacheEntry { pub category: CacheCategory, pub path: String, pub size: u64 }`; `#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)] pub struct CacheSkip { pub path: String, pub reason: String }`; `#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)] pub struct CategoryTotal { pub files: usize, pub bytes: u64 }`; `#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)] pub struct CachePlan { pub id: String, pub created_at: i64, pub entries: Vec<CacheEntry>, pub skipped: Vec<CacheSkip>, pub total_bytes: u64, pub totals: std::collections::BTreeMap<CacheCategory, CategoryTotal> }`; `pub fn scan(ctx: &CacheRoots, toggles: &CacheToggles) -> CachePlan` — for each enabled category, each root: missing root → silent; `validate_root` error → `skipped` entry with the reason; walk files with `WalkDir::new(root).follow_links(false)` skipping any entry where `file_type().is_symlink()`; skip `is_protected(file)` into `skipped`; add regular files as entries. Missing `cache` id: 16 hex chars from `rand`, `created_at` = now unix.
- `cache::clean`: `#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)] pub struct CacheResult { pub bytes_freed: u64, pub files_deleted: u64, pub files_skipped: u64, pub skipped: Vec<CacheSkip>, pub run: CacheRun }`; `#[derive(Clone, Debug, PartialEq)] pub struct CacheProgress { pub category: CacheCategory, pub files_done: usize, pub files_total: usize, pub bytes_done: u64 }`; `pub fn clean_with(plan: &CachePlan, ctx: &CacheRoots, selected: &[CacheCategory], started_at: i64, deleter: &mut dyn FnMut(&Path) -> RecycleOutcome, progress: &mut dyn FnMut(CacheProgress), db: &Db) -> CacheResult` — for each entry whose category is in `selected`: re-check `is_protected(entry.path)` and `path_is_under(entry.path, some root from roots_for(entry.category, ctx))`; if it fails → skipped `"outside cache root"`; else call `deleter`; `Recycled` adds size & count, `Skipped(reason)` records; call `progress` after every file with `files_total` = number of selected entries; finally `record_cache_run`. `pub fn clean(plan, ctx, selected, started_at, progress, db) -> CacheResult` = `clean_with` with real deleter `|p| { if let Err(r) = win::recycle::probe_deletable(p) { RecycleOutcome::Skipped(r) } else { win::recycle::recycle_path(p) } }`.
- `cache::mod`: `pub fn parse_category(s: &str) -> Option<CacheCategory>`; helper `pub fn env_roots(...)`.
- Consumes: `db::cache_runs` (Task 2), `win::recycle::{RecycleOutcome, probe_deletable, recycle_path}` (Task 4).

- [ ] **Step 1: Write failing tests.**
  - `categories::tests::directx_nvidia_amd_roots_match_spec` (exact paths under a fake `local_app_data`); `steam_roots_empty_when_steam_running_or_no_root` (running → `[]`; stopped with appid `"440"` → `[workshop/temp, downloading/440]`; stopped without appid → only `workshop/temp`; `workshop/content` never appears in any result); `game_temp_roots_are_the_given_dirs`.
  - `safety::tests::rejects_protected_locations` (table: `D:\Steam\steamapps\common\X\a.bin`, `...\steamapps\workshop\content\440\x`, `...\steamapps\workshop\temp\mods\x`, `C:\Users\U\Documents\tmp\a`, `C:\Users\U\Saved Games\G\a`, `C:\Users\U\AppData\Roaming\Spotify\a`, `...\Game\Screenshots\a.png`, `...\Screenshots\a`, `...\save\a`, `...\mods\a`, `...\x.SAV`, `...\x.save`, `...\x.sfs`, `...\x.slot` all true; `C:\Users\U\AppData\Local\Temp\a.tmp`, `C:\Users\U\AppData\Local\D3DSCache\ab\cd`, `C:\Users\U\AppData\Local\NVIDIA\DXCache\x` false); `validate_root_rejects_documents_and_relative_paths`; `path_is_under_is_component_wise` (`...\D3DSCache2\x` not under `...\D3DSCache`).
  - `scan::tests::scan_sums_only_enabled_categories_and_reports_missing_roots_silently`: fake local app data with `D3DSCache` (2 files, 10+20 bytes), `NVIDIA\DXCache` (1 file, 5), `AMD` absent, `Temp` (1 file, 7); `CacheRoots { local_app_data, temp, steam_root: None, .. }`; toggles all on except `steam`, `game_temp` → entries 4, `total_bytes == 42`, `totals[Nvidia] == {files:1, bytes:5}`, no `Amd`/`Steam` key; disabling `windows_temp` removes the 7.
  - `scan::tests::scan_excludes_protected_files_into_skipped`: a `D3DSCache\screenshots\keep.png` and `D3DSCache\mods\x.bin` → not in entries, present in `skipped`.
  - `scan::tests::scan_does_not_follow_junctions` (test-only `cmd /C mklink /J` junction to an outside dir holding `outside.bin`; return early if creation fails) → `outside.bin` absent from entries.
  - `clean::tests::skips_locked_files_and_reports_them`: deleter returns `Skipped("in use".into())` for the second file → `files_deleted == 1`, `files_skipped == 1`, `bytes_freed` = first size only, `skipped[0].reason == "in use"`, `run.files == 1`, `run.skipped == 1`.
  - `clean::tests::only_deletes_selected_categories`.
  - `clean::tests::revalidates_protection_and_root_before_deleting`: tampered plan entry `D:\Steam\steamapps\common\G\a.dll` and an entry outside every root → deleter is never called for them, both in `skipped`.
  - `clean::tests::progress_is_reported_after_every_selected_file_with_full_totals` (last callback `files_done == files_total`, `bytes_done == bytes_freed`).
- [ ] **Step 2: Run `cargo test cache::` → fail.**
- [ ] **Step 3: Implement** categories, safety, scan, clean, mod per Interfaces.
- [ ] **Step 4: Run `cargo test cache::` → pass.**
- [ ] **Step 5: Commit** `feat: add safe cache scanner and Recycle-Bin cleaner`.

### Task 8: Boost core — throttle lists, snapshot, restore, pipeline

**Files:**
- Create: `src-tauri/src/boost/{mod.rs,throttle.rs,snapshot.rs,restore.rs,pipeline.rs}`

**Interfaces:**
- `boost::throttle`: `pub const BROWSERS: &[&str] = &["chrome.exe","msedge.exe","firefox.exe","brave.exe","opera.exe","vivaldi.exe"];` `SPOTIFY = &["spotify.exe"]`; `ONEDRIVE = &["onedrive.exe"]`; `RGB = &["lightingservice.exe","rgbfusion.exe","openrgb.exe","icue.exe"]`; `LAUNCHERS = &["steam.exe","epicgameslauncher.exe","battle.net.exe","eadesktop.exe","ubisoftconnect.exe","galaxyclient.exe"]`; `pub fn throttle_targets(procs: &[ProcessEntry], boost: &BoostSettings, game_exe: &str, self_pid: u32, helper_pid: Option<u32>) -> Vec<ProcessEntry>` — include a process when `boost.background_throttle` is true, its lowercase `name` is in an enabled list (`throttle_browsers` → BROWSERS, `throttle_spotify` → SPOTIFY, `throttle_onedrive` → ONEDRIVE, `throttle_rgb` → RGB, `throttle_launchers` → LAUNCHERS) or in `throttle_extra` (lowercased, non-empty entries), and not `pid == self_pid`, not `Some(pid) == helper_pid`, and `exe_path` (case-insensitive) != `game_exe`.
- `boost::snapshot`: `#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)] pub struct ThrottleRecord { pub pid: u32, pub name: String, pub previous: u32 }`; `#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)] pub struct BoostSnapshot { pub game_id: i64, pub started_at: i64, pub previous_power_guid: Option<String>, pub game_mode_changed: bool, pub throttled: Vec<ThrottleRecord>, pub gpu_pref_written: bool }`; `pub const ACTIVE_KEY: &str = "boost.active";` `save_active(conn, &BoostSnapshot) -> anyhow::Result<()>`, `load_active(conn) -> anyhow::Result<Option<BoostSnapshot>>`, `clear_active(conn) -> anyhow::Result<()>` over `db::settings::{set_json,get_json,delete_key}`.
- `boost::restore`: `pub trait RestoreEnv { fn current_exe_name(&self, pid: u32) -> Option<String>; fn restore_priority(&self, pid: u32, class: u32) -> bool; fn set_power_plan(&self, guid: &str) -> bool; }`; `#[derive(Serialize, Clone, Debug, Default, PartialEq)] pub struct RestoreReport { pub throttles_restored: usize, pub throttles_skipped: usize, pub power_plan_restored: Option<bool> }`; `pub fn should_restore(record: &ThrottleRecord, current_name: Option<&str>) -> bool` (Some, equal ignoring ASCII case); `pub fn apply_restore(snapshot: &BoostSnapshot, env: &dyn RestoreEnv) -> RestoreReport` (for each record: `should_restore` with `env.current_exe_name(pid)` → `restore_priority(pid, previous)`; else count skipped; then if `previous_power_guid` is `Some(g)` → `set_power_plan(g)` recorded in `power_plan_restored`); `pub fn recover_with(db: &Db, env: &dyn RestoreEnv) -> anyhow::Result<Option<RestoreReport>>` (load → apply → clear → `Some(report)`; `None` if no snapshot).
- `boost::pipeline`: `pub struct LiveRestoreEnv<'a> { pub state: &'a AppState }` implementing `RestoreEnv` on top of `snapshot_processes`, `win::process::{set_priority}`, `helper::call_helper(state, PowerSet, Some(guid))`; `#[derive(Clone, Copy, Debug, PartialEq, Eq)] #[serde(rename_all = "snake_case")] pub enum BoostStep { Snapshot, PowerPlan, RamTrim, GameMode, Hags, GpuBinding, BackgroundThrottle, CacheClean, ProcessTune, Restore }`; `#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)] #[serde(rename_all = "snake_case")] pub enum StepStatus { Pending, Running, Ok, Warning, Failed, Skipped }`; `#[derive(Clone, Debug, Serialize)] pub struct BoostStepEvent { pub game_id: i64, pub step: BoostStep, pub status: StepStatus, pub detail: String }`; `pub fn emit_step(app: &AppHandle, game_id: i64, step: BoostStep, status: StepStatus, detail: impl Into<String>)` (emits `boost:step`); `pub fn restore_pending(app: &AppHandle, state: &AppState)` (loads `boost.active` if any, `apply_restore` with `LiveRestoreEnv`, clears, emits `Restore` step, toast on helper failure); `pub fn recover_on_startup(app: &AppHandle, state: &AppState)` (calls `recover_with(&state.db, &LiveRestoreEnv { state })`, emits step + `library:changed`-independent log only when a snapshot existed); `pub fn prelaunch_guard(db: &Db) -> Result<(), String>` — **pure DB check**: `Err(format!("game {} is already running with a boost active — stop it first", id))` when `load_active` returns `Some`, else `Ok(())`; `pub fn apply_prelaunch(app: &AppHandle, state: &AppState, game: &Game, settings: &BoostSettings) -> anyhow::Result<BoostSnapshot>` (calls `prelaunch_guard` first) and `pub fn apply_postlaunch(app: &AppHandle, state: &AppState, game: &Game, pid: u32, settings: &BoostSettings)` implementing spec §7.4 steps 1–9 and 9a–b exactly in order, each wrapped so a step failure emits `Failed`/`Warning` and continues (except a failed launch, handled by the caller).
- Consumes: `db::settings`, `db::Db` (Task 2), `win::process` (Task 3), `win::{power,sysstate,gpu}` + `helper::call_helper` + `cache` (Tasks 4, 6, 7). `apply_prelaunch` step 8 (cache clean) calls `cache::scan` + `cache::clean` synchronously when `settings.cache_before_launch`, emitting `cache:progress`/`cache:done` through the app handle; the launch command checks `state.launch_cancel` between steps and aborts before spawning (Task 10).

- [ ] **Step 1: Write failing tests.**
  - `throttle::tests::throttles_only_enabled_categories`: procs chrome.exe, spotify.exe, code.exe with browsers on, spotify off, extras `["OBS64.exe"]` → chrome + obs64 only.
  - `throttle::tests::never_throttles_game_self_or_helper`: process list containing the game itself named `chrome.exe` with `exe_path == game_exe`, the self pid and helper pid all named chrome.exe → excluded; a second chrome.exe with another path included.
  - `throttle::tests::disabled_master_toggle_returns_empty`; `throttle::tests::defaults_leave_rgb_and_launchers_out` (uses `BoostSettings::default()`).
  - `snapshot::tests::active_snapshot_round_trips_and_clears` (via in-memory `Db`; `load_active` → `None` initially; save → equal; clear → `None`).
  - `restore::tests::skips_priority_when_pid_now_belongs_to_another_exe` (`current_exe_name` returns `Some("notepad.exe")` → `throttles_skipped == 1`, mock env records zero priority calls); `restores_power_plan_once_when_previous_guid_present` (`power_plan_restored == Some(true)`, guid passed through; `None` snapshot guid → `None` and no call); `recover_with_applies_and_clears_snapshot` then a second call returns `None` and mock sees one priority call total.
  - `pipeline::tests::prelaunch_guard_refuses_when_snapshot_exists` (in-memory DB with `boost.active` saved for game 7 → `Err` whose message contains `"7"` and `"boost active"`; empty DB → `Ok(())`).
- [ ] **Step 2: Run `cargo test boost::` → fail.**
- [ ] **Step 3: Implement** throttle, snapshot, restore, and pipeline per Interfaces and spec §7.4 order. Keep every Win32/helper side effect behind a small `fn` in `pipeline.rs` so the step bodies read as the spec list.
- [ ] **Step 4: Run `cargo test boost::` → pass; `cargo build` → clean.**
- [ ] **Step 5: Commit** `feat: add boost profile snapshot, throttle, restore, and pipeline`.

### Task 9: Game launching, tracking, stopping, reconciliation

**Files:**
- Create: `src-tauri/src/launch/{mod.rs,args.rs,spawn.rs,reconcile.rs,tracker.rs}`

**Interfaces:**
- `launch::args`: `pub fn split_args(s: &str) -> Vec<String>` — whitespace splits, double quotes group (quotes removed), `\"` inside a quoted run is a literal `"`, an empty quoted pair `""` yields an empty argument.
- `launch::spawn`: `#[derive(Clone, Debug, PartialEq)] pub struct LaunchSpec { pub exe_path: String, pub args: String, pub working_dir: String }`; `pub struct SpawnedGame { pub pid: u32, pub process: ProcHandle, pub job: ProcHandle }`; `pub fn build_command_line(exe: &str, args: &str) -> String` (**pure**: quote `exe` in `"` when it contains a space, append ` args` trimmed when non-empty, otherwise leave args verbatim); `pub fn spawn(spec: &LaunchSpec) -> anyhow::Result<SpawnedGame>` — `CreateProcessW` with `lpApplicationName = exe`, `lpCommandLine = build_command_line(...)` (wide, mutable), `lpCurrentDirectory = working_dir`, `CREATE_UNICODE_ENVIRONMENT`, no `CREATE_NEW_CONSOLE`, inherit standard handles only; create a Job Object with **no** `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`, `AssignProcessToJobObject`, keep both handles open; `pub fn stop_launched(spawned_job: &ProcHandle) -> anyhow::Result<()>` (`TerminateJobObject(job, 1)`). Needs `Win32_System_JobObjects`.
- `launch::reconcile`: `#[derive(Clone, Copy, Debug, PartialEq, Eq)] pub enum ReconcileAction { Resume, CloseAtSaved }`; `#[derive(Clone, Debug, PartialEq)] pub struct ReconcileDecision { pub session_id: i64, pub game_id: i64, pub action: ReconcileAction }`; `pub fn decide_reconciliation(open: &[Session], games: &[Game], procs: &[ProcessEntry]) -> Vec<ReconcileDecision>` — `Resume` when the session's game exe is present in `procs` (`find_by_exe_path`), else `CloseAtSaved`; unknown game id → `CloseAtSaved`.
- `launch::tracker`: `#[derive(Clone, Debug, PartialEq, Serialize)] pub struct RunningInfo { pub game_id: i64, pub pid: u32, pub seconds: i64, pub boosted: bool }`; `#[derive(Clone, Debug)] pub enum StopHandle { Job(isize), Attached(u32) }` (raw job handle value or pid); `pub struct RunningEntry { pub pid: u32, pub started: Instant, pub base_seconds: i64, pub boosted: bool, pub attached: bool, pub stop: StopHandle }`; `pub struct RunningRegistry { inner: Mutex<HashMap<i64, RunningEntry>> }` with `new()`, `snapshot() -> Vec<RunningInfo>` (uses `elapsed_seconds`), `contains(game_id) -> bool`, `get_stop(game_id) -> Option<StopHandle>`, `boosted_game(&self) -> Option<i64>`, `insert(game_id, entry)`, `remove(game_id) -> Option<RunningEntry>`; `pub fn elapsed_seconds(started: Instant, base: i64) -> i64` (`base + started.elapsed().as_secs() as i64`).
  Orchestration (needs `AppHandle` + `AppState`): `pub fn track_launched(app: AppHandle, game: Game, spawned: SpawnedGame, boosted: bool, session_id: i64)` — registers entry (`attached: false`, `stop: StopHandle::Job(job raw)`), emits `game:started { game_id, pid, boosted }`, spawns a `std::thread`: loop `wait_process(&process, 500)`; every 30 s (`save_session`, emit `game:tick { game_id, seconds: elapsed_seconds(...) }`); when exited → `close_session(session_id, now, elapsed)`, `add_playtime(game_id, elapsed, now)`, remove from registry, if `boosted` call `boost::pipeline::restore_pending(&app, &state)`, emit `game:exited { game_id, seconds: elapsed }`. Dropping the job handle when the thread ends is safe (no kill-on-close).
  `pub fn start_attached(app: AppHandle, game: Game, pid: u32, session_id: i64)` — same thread loop but waits by polling `win::process::current_exe_name(pid)` every 500 ms (no handle needed), `stop: StopHandle::Attached(pid)`, `attached: true`, never boosts and never restores.
  `pub fn stop_game(state: &AppState, game_id: i64) -> anyhow::Result<()>` — `Job(raw)` → `stop_launched(&ProcHandle::from_raw(HANDLE(raw as *mut c_void)))`; `Attached(pid)` → `kill_tree(pid)`.
  `pub fn start_poller(app: AppHandle)` — `std::thread` loop every 2 s: `snapshot_processes()`, for each game in DB not in the registry: `find_by_exe_path` → `open_process` → `open_session` → `start_attached`.
  `pub fn resume_sessions_on_startup(app: &AppHandle)` — `open_sessions`, `list_games`, `snapshot_processes`, `decide_reconciliation`; `Resume` → `resume_session(session_id, now - seconds)` then `start_attached`; `CloseAtSaved` → `close_session_at_saved`.
- Consumes: `db::{games,sessions}`, `win::process::{ProcHandle, open_process, wait_process, snapshot_processes, find_by_exe_path, kill_tree}`, `boost::pipeline::restore_pending`, `state::AppState`.

- [ ] **Step 1: Write failing tests.**
  - `args::tests::splits_quoted_arguments_and_preserves_inner_quotes`: `split_args(r#"-lang "pt-BR" -dx12"#) == ["-lang","pt-BR","-dx12"]`; `split_args(r#"--title "My ""Game""" --fullscreen"#)` → `["--title","My \"Game\"","--fullscreen"]` per the `\"` rule (write the test input as `r#"--title "My \"Game\"" --fullscreen"#`); `split_args("") == []`; `split_args(r#""" x"#) == ["", "x"]`; `split_args("  -a   -b  ") == ["-a","-b"]`.
  - `spawn::tests::command_line_quotes_exe_only_when_needed`: `build_command_line(r"C:\Games\My Game\game.exe", "-dx12") == r#""C:\Games\My Game\game.exe" -dx12"#`; `build_command_line(r"C:\Games\game.exe", "") == r"C:\Games\game.exe"`; unicode exe path preserved.
  - `reconcile::tests::resumes_running_games_and_closes_the_rest`: two open sessions, game A's exe in procs, game B's not → decisions `[Resume(A), CloseAtSaved(B)]`; session for deleted game id → `CloseAtSaved`.
  - `tracker::tests::registry_snapshot_uses_base_plus_elapsed_and_reports_boosted`: insert entry with `base_seconds: 90`, `started: Instant::now() - Duration::from_secs(5)` → snapshot entry `seconds >= 95`, `boosted == true`; `boosted_game()` returns its id; `remove` makes `contains` false.
- [ ] **Step 2: Run `cargo test launch::` → fail.**
- [ ] **Step 3: Implement** args, spawn, reconcile, tracker, poller, startup resume per Interfaces.
- [ ] **Step 4: Run `cargo test launch::` → pass; `cargo build` → clean.**
- [ ] **Step 5: Commit** `feat: add game launching, playtime tracking, and stop handling`.

### Task 10: App state, Tauri commands, events, wiring

**Files:**
- Create: `src-tauri/src/state.rs`, `commands/{mod.rs,library.rs,launch.rs,optimizer.rs}`, `events.rs`; modify `src-tauri/src/lib.rs`.

**Interfaces:**
- `events.rs`: constants `EVT_GAME_STARTED`, `EVT_GAME_TICK`, `EVT_GAME_EXITED`, `EVT_LIBRARY_CHANGED`, `EVT_BOOST_STEP`, `EVT_CACHE_PROGRESS`, `EVT_CACHE_DONE`, `EVT_HELPER_STATUS` with the exact names from Global Constraints, plus payload structs `GameStartedEvent { game_id, pid, boosted }`, `GameTickEvent { game_id, seconds }`, `GameExitedEvent { game_id, seconds }`, `LibraryChangedEvent { reason }`, `CacheProgressEvent { category, files_done, files_total, bytes_done, phase: CachePhase }` (`#[serde(rename_all = "snake_case")] pub enum CachePhase { Scan, Clean }` → `"scan"`/`"clean"`), `HelperStatusEvent { connected }`. All payload structs serialize with **snake_case field names** (no `rename_all`) — the frontend mirrors them verbatim.
- `state.rs`: `pub struct AppState { pub db: Db, pub settings: Mutex<Settings>, pub running: RunningRegistry, pub helper: Mutex<Option<HelperClient>>, pub cache_plan: Mutex<Option<CachePlan>>, pub launch_cancel: AtomicBool }`; `pub fn data_dir() -> PathBuf` (`%LOCALAPPDATA%\Redline`, created); `AppState::new() -> anyhow::Result<AppState>` (open DB at `data_dir()/redline.db`, load settings, defaults for the rest). Task 11 adds `pub watcher: Mutex<Option<FolderWatcher>>` here and initializes it to `None`.
- `commands::library` (`#[tauri::command]`, all return `Result<_, String>` mapping errors with `to_string()` unless noted):
  - `list_games(state: State<AppState>) -> Result<Vec<Game>, String>`
  - `add_game(app: AppHandle, state: State<AppState>, exe_path: String) -> Result<Game, String>` → `add_game_from_path`, `notify_library_changed(&app, "added")`
  - `add_game_via_dialog(app: AppHandle, state: State<AppState>) -> Result<Option<Game>, String>` (dialog filter `exe`; `None` on cancel)
  - `update_game(state: State<AppState>, id: i64, patch: GamePatch) -> Result<Game, String>`
  - `remove_game(app: AppHandle, state: State<AppState>, id: i64, delete_cover: bool) -> Result<(), String>` (error `"game is running"` when in registry; deletes cover file only if `delete_cover` and file is under `data_dir()/covers`)
  - `set_cover_via_dialog(app: AppHandle, state: State<AppState>, id: i64) -> Result<Option<Game>, String>` (dialog filter `jpg/jpeg/png/webp`; copy to `data_dir()/covers/<id>.<ext>`; update `cover_path`)
  - `scan_steam(app: AppHandle, state: State<AppState>) -> Result<ScanSummary, String>`
  - `get_cover(state: State<AppState>, id: i64) -> Option<String>` — reads `games.cover_path` only when it is under `data_dir()/covers`, returns `data:image/<ext>;base64,<…>` (base64 crate); `None` when no cover or unreadable.
- `commands::mod`: `pub fn notify_library_changed(app: &AppHandle, reason: &str)` — emits `library:changed { reason }` (Task 11 extends it to rebuild the tray).
- `commands::launch`:
  - `pub fn boost_and_launch_inner(app: &AppHandle, state: &AppState, game_id: i64) -> Result<(), String>` and its command `boost_and_launch(app: AppHandle, state: State<AppState>, game_id: i64) -> Result<(), String>` (delegates to the inner function; the tray calls the inner one in Task 11) — errors: `"already running"` if in registry; `"<name> is already running with a boost active — stop it first"` if `state.running.boosted_game()` is `Some`; else: if `settings.boost.power_plan || settings.boost.ram_trim` call `helper::ensure_helper(&app, &state)`; reset `launch_cancel`; `boost::pipeline::apply_prelaunch(&app, &state, &game, &settings.boost)` (on error → `restore_pending` → return Err); if `launch_cancel` was set during the cache step → `restore_pending`, Err `"launch cancelled"`; spawn via `launch::spawn::spawn` (on error → `restore_pending` → Err); `open_session`; `track_launched(..., boosted: true, session_id)`; `boost::pipeline::apply_postlaunch(&app, &state, &game, pid, &settings.boost)`.
  - `launch_game(app, state, game_id) -> Result<(), String>` — plain spawn + `open_session` + `track_launched(boosted: false)`.
  - `stop_game(state: State<AppState>, game_id: i64) -> Result<(), String>` → `tracker::stop_game`.
  - `running_games(state: State<AppState>) -> Vec<RunningInfo>`.
  - `cancel_pending_launch(state: State<AppState>)` (sets `launch_cancel = true`).
- `commands::optimizer`:
  - `get_settings(state) -> Settings`; `save_settings(state, settings: Settings) -> Result<Settings, String>` (persist then update the in-memory copy).
  - `get_system_report(state) -> SystemReport` built by **pure** `pub fn build_system_report(sets: &[CpuSet], adapters: &[AdapterInfo], hags: HagsMode, game_mode: bool, active_plan: Option<String>, helper_connected: bool, steam_root: Option<String>, steam_running: bool) -> SystemReport` with `#[derive(Serialize)] pub struct SystemReport { pub pcore_count: usize, pub logical_cpus: usize, pub is_hybrid: bool, pub adapters: Vec<AdapterInfo>, pub needs_gpu_binding: bool, pub hags: HagsMode, pub game_mode: bool, pub active_power_plan: Option<String>, pub helper_connected: bool, pub steam_root: Option<String>, pub steam_running: bool }`; live version gathers `cpu_sets()`, `enumerate_adapters()`, `hags_mode()`, `game_mode_enabled()`, `active_plan_guid().ok()`, helper ping, `steam::steam_root()`, steam.exe in `snapshot_processes()`.
  - `ensure_helper(app, state) -> bool` → `helper::ensure_helper`.
  - `scan_caches(state: State<AppState>, game_id: Option<i64>) -> Result<CachePlan, String>` — roots from `%LOCALAPPDATA%`, `%TEMP%`, `steam_root()`, steam running check, `steam_appid` from the game's `external_id`, `game_temp_dirs` from the game's `temp_dirs`; `cache::scan(&roots, &settings.boost.cache)`; store in `state.cache_plan`.
  - `async clean_caches(app: AppHandle, state: State<'_, AppState>, plan_id: String, categories: Vec<CacheCategory>, game_id: Option<i64>) -> Result<CacheResult, String>` — plan must exist and `plan.id == plan_id` else Err `"cache plan expired — scan again"`; runs `cache::clean` in `tauri::async_runtime::spawn_blocking`, forwarding `CacheProgress` as `cache:progress { phase: Clean }` and result as `cache:done`.
  - `get_cache_history(state) -> Result<Vec<CacheRun>, String>`
  - `open_data_folder(state) -> Result<(), String>` — `std::process::Command::new("explorer").arg(data_dir()).spawn()`.
- `lib.rs`: `pub fn run()` — `tauri::Builder::default().plugin(tauri_plugin_dialog::init()).setup(|app| { app.manage(AppState::new().map_err(|e| -> Box<dyn std::error::Error> { e.into() })?); let handle = app.handle().clone(); boost::pipeline::recover_on_startup(&handle, &handle.state::<AppState>()); launch::tracker::resume_sessions_on_startup(&handle); launch::tracker::start_poller(handle); Ok(()) }).invoke_handler(tauri::generate_handler![...all commands...]).build(tauri::generate_context!())` then `.run(|app, event| if let tauri::RunEvent::Exit = event { boost::pipeline::restore_pending(app, &app.state::<AppState>()); })`. `.expect("error while running Redline")`.
- Consumes: everything from Tasks 2–9.

- [ ] **Step 1: Write failing tests.** `optimizer::tests::build_system_report_reports_pcores_hybrid_and_gpu_binding`: sets `[CpuSet{id:0,1},{id:1,1},{id:2,0},{id:3,0}]` → `pcore_count == 2`, `logical_cpus == 4`, `is_hybrid == true`; uniform sets → `pcore_count == 4`, `is_hybrid == false`; two hardware adapters → `needs_gpu_binding == true`.
- [ ] **Step 2: Run `cargo test commands::` → fail.**
- [ ] **Step 3: Implement** `events.rs`, `state.rs`, the three command modules, and `lib.rs` wiring per Interfaces. Dialog calls use `tauri_plugin_dialog::DialogExt` (`app.dialog().file()...blocking_pick_file()`).
- [ ] **Step 4: `cargo test` → all pass; `cargo build` → clean; `npm.cmd run tauri build -- --no-bundle` → exe exists.**
- [ ] **Step 5: Commit** `feat: wire Tauri state, commands, events, and startup recovery`.

### Task 11: Tray, folder watcher, start-with-Windows, quit handling

**Files:**
- Create: `src-tauri/src/tray.rs`, `src-tauri/src/library/watcher.rs`, `src-tauri/src/startup.rs`; modify `lib.rs`, `state.rs` (add `pub watcher: Mutex<Option<FolderWatcher>>`, initialized to `None` in `AppState::new`), `commands/mod.rs`, `commands/optimizer.rs`, `commands/library.rs` (add `pick_watched_folder`).

**Interfaces:**
- `tray`: `pub fn favorites_for_tray(games: &[Game], enabled: bool) -> Vec<Game>` (**pure**: empty when `!enabled`; favorites only, sorted by name case-insensitive, at most 8); `pub fn setup_tray(app: &tauri::AppHandle) -> tauri::Result<()>` and `pub fn rebuild_tray(app: &tauri::AppHandle)` — menu with ids `"open"` (label `Open Launcher`), separator, one item per favorite with id `"launch:<id>"`, separator, `"quit"` (`Quit`); tray icon = `app.default_window_icon().cloned()` with tooltip `Redline`; left click opens the window (`show` + `unminimize` + `set_focus` on window `main`). Menu events: `"open"` → open; `"launch:<id>"` → run `commands::launch::boost_and_launch` logic via a public non-command function `commands::launch::boost_and_launch_inner(&app, &app.state::<AppState>(), id)` (refactor Task 10's command to call it); `"quit"` → `boost::pipeline::restore_pending` then `app.exit(0)`. Register tray in `lib.rs` setup.
- `commands::mod::notify_library_changed(app, reason)` → also calls `tray::rebuild_tray(app)` after emitting.
- `library::watcher`: `pub fn is_candidate_exe(path: &Path) -> bool` (**pure**: extension `exe` case-insensitive; lowercased stem must not contain `unins`, `vcredist`, `vc_redist`, `dxsetup`, `dxwebsetup`, `setup`, `install`, `crash`, `update`, `redist`); `pub fn handle_new_path(db: &Db, path: &Path) -> anyhow::Result<Option<Game>>` (`None` unless candidate + existing file + not under any known game's `install_dir` via `cache::safety::path_is_under`; otherwise `add_game_from_path(db, path).map(Some)`); `pub struct FolderWatcher { _watcher: notify::RecommendedWatcher }`; `pub fn sync(app: &tauri::AppHandle, state: &AppState)` — replaces `state.watcher` with a watcher over `settings.watched_folders` (`RecursiveMode::Recursive`, existing dirs only); a worker thread with an `mpsc` channel receives changed paths, debounces 2 s after the last event, and for each unique path calls `handle_new_path`; on `Some(game)` emits `library:changed { reason: "watcher" }` and rebuilds the tray.
- `commands::optimizer::save_settings` additionally: `watcher::sync(&app, &state)` when `watched_folders` changed; `startup::apply(settings.startup_with_windows)` when that flag changed, where `src-tauri/src/startup.rs` exposes `pub fn apply(enabled: bool) -> anyhow::Result<()>` (HKCU `Software\Microsoft\Windows\CurrentVersion\Run`, value `Redline` = quoted current exe path, or delete value when disabled) and `pub fn startup_command_line(exe: &Path) -> String` (**pure**: `format!("\"{}\"", exe.display())`).
- `commands::library::pick_watched_folder(app, state) -> Result<Option<String>, String>` — folder dialog; on pick: push to `watched_folders` if absent, persist, `watcher::sync`. (Register both new commands in `generate_handler!`.)
- `lib.rs`: window `CloseRequested` handler — if `state.settings.minimize_to_tray` then `api.prevent_close(); window.hide();` else allow (the `RunEvent::Exit` handler runs `restore_pending`).
- Consumes: `tray` uses `tauri::tray::{TrayIconBuilder}`, `tauri::menu::{Menu, MenuItem, PredefinedMenuItem}`; watcher uses `notify` (Task 1 dep).

- [ ] **Step 1: Write failing tests.** `tray::tests::favorites_for_tray_takes_at_most_eight_sorted` (10 favorites named `G1..G10` + 1 non-favorite → 8 entries, sorted, no non-favorite); `tray::tests::favorites_for_tray_empty_when_disabled`; `watcher::tests::accepts_plain_game_exe_and_rejects_installers_and_helpers` (`NewGame.exe`, `notepad.exe` → true; `unins000.exe`, `vcredist_x64.exe`, `DXSETUP.exe`, `UnityCrashHandler64.exe`, `UE4PrereqSetup.exe`, `update.exe`, `notes.txt` → false); `watcher::tests::handle_new_path_ignores_exe_inside_known_game_dir` (tempdir known game install dir with `bin/tool.exe`; insert game row; → `Ok(None)`), `watcher::tests::handle_new_path_adds_outside_exe` (tempdir `NewGame/NewGame.exe` → `Some` with `source == "manual"`); `startup::tests::startup_command_line_quotes_exe_path`.
- [ ] **Step 2: Run `cargo test` → fail.**
- [ ] **Step 3: Implement** tray, watcher, startup, quit/close handling, and the `save_settings` hooks.
- [ ] **Step 4: `cargo test` → all pass; `cargo build` → clean.**
- [ ] **Step 5: Commit** `feat: add system tray quick launch, folder watcher, and startup setting`.

### Task 12: Frontend foundation — types, IPC, store, shell, primitives

**Files:**
- Create: `src/lib/{types.ts,ipc.ts,format.ts,store.ts}`, `src/components/{TitleBar.tsx,Sidebar.tsx,Toasts.tsx,Toggle.tsx,Modal.tsx,ProgressBar.tsx,CoverArt.tsx,StatPill.tsx}`, `src/App.tsx`, `src/index.css`

**Interfaces:**
- `types.ts`: TypeScript mirrors of every backend payload with the **exact snake_case field names** Rust serializes (e.g. `exe_path`, `install_size`, `playtime_seconds`, `last_played`, `temp_dirs`, `game_id`, `pcore_count`, `cache_before_launch`); enums are their serde literals. `CacheCategory = "directx" | "nvidia" | "amd" | "steam" | "windows_temp" | "game_temp"` with a `CATEGORY_LABELS: Record<CacheCategory, string>` map (`DirectX`, `NVIDIA`, `AMD`, `Steam`, `Windows Temp`, `Game temp`); `SortKey = "name" | "playtime" | "size" | "added" | "last_played"`; `PowerTarget = "ultimate" | "high"`; `HagsMode = "enabled" | "disabled" | "unknown"`. Structs: `Game`, `GamePatch` (all optional, `cover_path?: string | null`), `Settings`, `BoostSettings`, `CacheToggles`, `CachePlan`, `CacheEntry`, `CacheSkip`, `CategoryTotal` (`{ files, bytes }`), `CacheResult`, `CacheRun`, `CacheProgressEvent` (`phase: "scan" | "clean"`), `RunningInfo`, `SystemReport`, `AdapterInfo`, `ScanSummary`, `BoostStepEvent`, `BoostStep`, `StepStatus` (`"pending"|"running"|"ok"|"warning"|"failed"|"skipped"`), `GameStartedEvent`, `GameTickEvent`, `GameExitedEvent`, `HelperStatusEvent`.
- `ipc.ts`: one wrapper per command in Global Constraints, e.g. `listGames: () => invoke<Game[]>("list_games")`, `updateGame: (id, patch: GamePatch) => invoke<Game>("update_game", { id, patch })`, `scanCaches: (gameId: number | null) => invoke<CachePlan>("scan_caches", { gameId })`, `cleanCaches: (planId, categories, gameId) => invoke<CacheResult>("clean_caches", { planId, categories, gameId })`, `boostAndLaunch: (gameId) => invoke<void>("boost_and_launch", { gameId })`, `pickWatchedFolder: () => invoke<string | null>("pick_watched_folder")`, `getCover: (id) => invoke<string | null>("get_cover", { id })`. **Invoke argument keys are camelCase** (Tauri maps `gameId` → Rust `game_id`); values inside `patch`/`settings` are snake_case JSON objects.
- `format.ts`: `formatBytes(n: number): string` (units B/KB/MB/GB/TB, 1 decimal below 10 units, `"0 B"` for 0), `formatDuration(seconds: number): string` (`< 60` → `"<1m"`, minutes → `"45m"`, hours → `"12h 05m"`), `formatRelative(unixSeconds: number | null): string` (`"Never"` for null; `"Today"`, `"Yesterday"`, `"N days ago"`, else `toLocaleDateString()`), `formatDateTime(unixSeconds: number): string`.
- `store.ts` (zustand `create<AppStore>()`): state `view: View` (`"library"|"favorites"|"optimizer"|"settings"`), `games: Game[]`, `running: Record<number, RunningInfo>`, `settings: Settings | null`, `report: SystemReport | null`, `selectedGameId: number | null`, `search: string`, `sort: SortKey` (imported from `types.ts`), `layout: "grid"|"list"`, `toasts: Toast[]`, `cachePlan: CachePlan | null`, `cacheProgress: CacheProgressEvent | null`, `cacheResult: CacheResult | null`, `launching: number | null`, `boostSteps: BoostStepEvent[]`; actions `setView`, `refreshGames` (`api.listGames`), `refreshRunning` (`api.runningGames`), `refreshSettings` (`api.getSettings`), `refreshReport` (`api.getSystemReport`), `saveSettings(next: Settings)` (optimistic set + `api.saveSettings`), `selectGame`, `toast(kind, message)`, `dismissToast(id)`, `setCachePlan`, `setCacheResult`, `resetCacheFlow`, `setLaunching`.
- `index.css`: Tailwind layers; `:root` tokens (`--accent-violet: #7c5cff; --accent-cyan: #22d3ee; --canvas: #08090c`); body background canvas with two fixed radial-gradient glows (violet top-left, cyan bottom-right at low alpha); `.glass` utility (`@apply bg-white/[0.04] backdrop-blur-xl border border-white/[0.08] rounded-2xl`); thin custom scrollbars; `html, body, #root { height: 100% }`; font stack `"Segoe UI Variable Text", "Inter", system-ui, sans-serif`; `.numeric { font-family: "JetBrains Mono", "Cascadia Mono", ui-monospace, monospace; font-variant-numeric: tabular-nums }`; `@media (prefers-reduced-motion: reduce)` disables transitions.
- Components: `TitleBar` (h-11, `data-tauri-drag-region` on the bar, small gradient logo dot + "Redline", right-side window buttons using `getCurrentWindow()` from `@tauri-apps/api/window`: minimize, toggle maximize, close); `Sidebar` (w-56, nav items Library `Library` icon, Favorites `Star`, Optimizer `Zap`, Settings `Settings` from lucide-react; active item gets a motion `layoutId="nav-pill"` highlight; badge with running count on Library; version `v0.1.0` footer); `Toasts` (AnimatePresence, bottom-right, auto-dismiss 4 s, kinds info/success/error); `Toggle` (`{ checked, onChange, disabled?, label }`, `role="switch"`); `Modal` (`{ open, onClose, title, children, wide? }`, backdrop `bg-black/60 backdrop-blur-sm`, click-outside closes, Escape closes); `ProgressBar` (`{ value: number }` 0..1, gradient fill, animated width); `CoverArt` (`{ game: Game, className? }` — module-level `Map<number,string|null>` cache filled via `api.getCover(game.id)`, renders `<img>` when present else a deterministic gradient from the name hash with the game's initials); `StatPill` (`{ label, value, icon? }`).
- `App.tsx`: on mount `refreshGames`, `refreshRunning`, `refreshSettings`, `refreshReport`; subscribes (via `@tauri-apps/api/event` `listen`) to all events and updates the store: `game:started` → add running entry + clear `launching`, `game:tick` → update seconds, `game:exited` → remove running + `refreshGames` + toast, `library:changed` → `refreshGames`, `boost:step` → append + toast for `failed`/`warning`, `helper:status` → `refreshReport`, `cache:progress` → set `cacheProgress`, `cache:done` → set `cacheResult` + clear progress; unlisten on unmount. Layout: `<div class="flex h-screen flex-col"><TitleBar/><div class="flex min-h-0 flex-1"><Sidebar/><main class="min-w-0 flex-1 overflow-y-auto p-6">…</main><Toasts/></div></div>`; `<main>` renders a placeholder heading of the current view until Tasks 13–16 fill the views.
- Consumes: Task 10's command and event names.

- [ ] **Step 1: Write failing tests** `src/lib/format.test.ts` (vitest, node environment): `formatBytes(0) === "0 B"`, `formatBytes(1536) === "1.5 KB"`, `formatBytes(524288000) === "500 MB"`, `formatBytes(1099511627776) === "1 TB"`; `formatDuration(30) === "<1m"`, `formatDuration(2700) === "45m"`, `formatDuration(43500) === "12h 05m"`; `formatRelative(null) === "Never"`.
- [ ] **Step 2: Run `npm.cmd test` → fail (module missing).**
- [ ] **Step 3: Implement** types, ipc, format, store, css, primitives, App shell per Interfaces.
- [ ] **Step 4: `npm.cmd test` → pass; `npm.cmd run build` → exit 0 (tsc + vite).**
- [ ] **Step 5: Commit** `feat: add frontend foundation — types, IPC, store, shell, primitives`.

### Task 13: Library views — grid, list, search, sort, add, Steam scan

**Files:**
- Create: `src/lib/select.ts`, `src/lib/select.test.ts`, `src/components/{GameCard.tsx,GameRow.tsx,EmptyState.tsx}`, `src/views/LibraryView.tsx`; modify `src/App.tsx` (render `LibraryView` for `view` `"library"` and `"favorites"`).

**Interfaces:**
- `select.ts` (imports `SortKey`, `Game` from `./types`): `export function selectGames(games: Game[], opts: { favoritesOnly: boolean; search: string; sort: SortKey }): Game[]` — filters on `favorite` when `favoritesOnly`; search is a case-insensitive substring of `name` (trimmed; empty → all); sorts: `name` `localeCompare` ascending; `playtime` (`playtime_seconds`) descending; `size` (`install_size`) descending; `added` (`added_at`) descending; `last_played` descending with `null` last; stable tie-break by name.
- `LibraryView` (`{ favoritesOnly?: boolean }`): header row — title (`Library` / `Favorites`), search input (placeholder `Search games…`, lucide `Search`), sort `<select>` with the five options labelled Name / Playtime / Size / Recently added / Last played, grid/list toggle buttons (`LayoutGrid`, `List` icons), actions `Add game` (calls `api.addGameViaDialog()`, refreshes, selects the new game, toast) and `Scan Steam` (calls `api.scanSteam()`, toast `Added X, updated Y`, refreshes). Body: loading skeleton-free; when `games.length === 0` → `EmptyState` (icon, `No games yet`, copy, two buttons `Add game` and `Scan Steam`); when filtered result is empty → smaller `No matches` state; grid (`grid-cols-[repeat(auto-fill,minmax(220px,1fr))] gap-4`) of `GameCard` or list of `GameRow`, with framer-motion `layout` + `AnimatePresence`. Card/row click → `selectGame(id)`; star button → `api.updateGame(id, { favorite: !favorite })` then `refreshGames`.
- `GameCard`: glass card, `CoverArt` 16:10 with overlay gradient, running pulse dot + `Stop` affordance? (no — stop lives in detail panel), `GameCard` hover: `whileHover={{ y: -4 }}` + ring `ring-1 ring-[#7c5cff]/50` + shadow glow; name (truncate), meta line `formatBytes(size) · formatDuration(playtime)`, source badge (`STEAM` cyan chip when `source === "steam"`), star button top-right (filled amber when favorite, `aria-label`).
- `GameRow`: 64px row, 96×56 cover thumb, name, source badge, size, playtime, last played (`formatRelative`), star; hover bg `white/[0.06]`.
- `EmptyState`: `{ icon: LucideIcon, title, message, children? }`.
- Consumes: store, `api`, `format`, primitives (Task 12).

- [ ] **Step 1: Write failing tests** `select.test.ts`: builds `Game` fixtures with names `Alpha` (favorite, playtime 100, size 500, added 3, lastPlayed 30), `Beta` (not favorite, playtime 900, size 100, added 5, lastPlayed null), `Gamma` (favorite, playtime 0, size 900, added 1, lastPlayed 10). Asserts: `favoritesOnly` → `[Alpha, Gamma]`; `search: "  BET "` → `[Beta]`; sort `playtime` → `[Beta, Alpha, Gamma]`; `size` → `[Gamma, Alpha, Beta]`; `added` → `[Beta, Alpha, Gamma]`; `last_played` → `[Alpha, Gamma, Beta]` (null last); `name` ascending → `[Alpha, Beta, Gamma]`.
- [ ] **Step 2: `npm.cmd test` → fail.**
- [ ] **Step 3: Implement** select, GameCard, GameRow, EmptyState, LibraryView, App wiring.
- [ ] **Step 4: `npm.cmd test` → pass; `npm.cmd run build` → exit 0.**
- [ ] **Step 5: Commit** `feat: add library grid/list views with search, sort, add, and Steam scan`.

### Task 14: Game detail panel, launch / stop / Boost & Launch, pre-launch cache modal

**Files:**
- Create: `src/components/{GameDetail.tsx,LaunchProgressModal.tsx}`; modify `src/App.tsx` (render `GameDetail` when `selectedGameId` is set and the game exists, and render `LaunchProgressModal` at the root).

**Interfaces:**
- `GameDetail`: `AnimatePresence` right slide-over (`fixed inset-y-0 right-0 w-[460px] max-w-full`, glass panel, spring `x: 0 → 100%`), backdrop click / `X` closes (`selectGame(null)`). Content: `CoverArt` banner, name (inline editable input on click, saves via `api.updateGame(id, { name })` on blur), source badge + install dir (mono, copyable), description `<textarea>` (saved on blur via `{ description }`), `StatPill`s: Total playtime (`formatDuration`), Last played (`formatRelative`), Size (`formatBytes`), Launch count not tracked → omit; **Launch arguments** input (mono, placeholder `-dx12 -high`, saved on blur via `{ args }`); **Temp folders to clean** list with remove buttons and an "Add folder" text input (saved via `{ tempDirs }`); cover button `Change cover` → `api.setCoverViaDialog(id)`; actions: primary gradient **Boost & Launch** (`Zap` icon) → `handleBoostAndLaunch`; secondary **Launch**; when running (from store `running[id]`): **Stop** button (danger, `Square` icon, live elapsed `formatDuration(running[id].seconds)`) → `api.stopGame(id)`; **Remove** (ghost, danger text) opens `Modal` confirmation with a checkbox `Also delete Redline's cover copy` → `api.removeGame(id, deleteCover)` → refresh + `selectGame(null)`.
- `handleBoostAndLaunch` (in GameDetail): if any other game is running with `boosted` → toast error `"<name> is already running with a boost active — stop it first"`; else `setLaunching(id)`; if `settings.boost.cache_before_launch` open `LaunchProgressModal`; `await api.boostAndLaunch(id)`; on success the `game:started` event clears `launching`; on rejection → `setLaunching(null)`, toast error with the message, `resetCacheFlow`.
- `LaunchProgressModal`: `{ open: boolean }` driven by store `launching !== null && settings.boost.cache_before_launch`; title `Cleaning caches before launch`; shows current category label (`CATEGORY_LABELS[progress.category]`), `ProgressBar` value `files_done / max(files_total, 1)`, `formatBytes(bytes_done)`; buttons: `Cancel launch` → `api.cancelPendingLaunch()` then `setLaunching(null)` (backend aborts before spawning); when `launching === null` closes. Also reads `cachePlan?.total_bytes` to show `of {formatBytes(total_bytes)}` when a plan is present.
- Consumes: Task 12 store/ipc/primitives, Task 10 commands and cache events.

- [ ] **Step 1: Implement** GameDetail and LaunchProgressModal per Interfaces (UI task; no unit tests — verified by `tsc` and the manual smoke checklist).
- [ ] **Step 2: `npm.cmd run build` → exit 0.**
- [ ] **Step 3: Commit** `feat: add game detail panel with launch, stop, boost, and cache progress modal`.

### Task 15: Optimizer page — system report, boost toggles, cache cleaner

**Files:**
- Create: `src/components/optimizer/{SystemReportStrip.tsx,BoostToggles.tsx,CacheCleaner.tsx,CachePlanModal.tsx}`, `src/views/OptimizerView.tsx`; modify `src/App.tsx` (render `OptimizerView` for `view === "optimizer"`).

**Interfaces:**
- `SystemReportStrip` (`{ report: SystemReport | null }`): six glass stat cards — CPU (`{pcore_count} P-cores` + `Hybrid` chip when `is_hybrid`, else `{logical_cpus} logical CPUs`), GPU (adapter names, `Hybrid — discrete binding available` when `needs_gpu_binding`), HAGS chip (`hags`: enabled green / disabled amber / unknown gray), Game Mode (`game_mode` On/Off), Power plan (`active_power_plan` or `Unknown`), Admin helper (`helper_connected` → `Connected` green, else `Not connected` + `Enable` button → `api.ensureHelper()` → `refreshReport`). Hint under HAGS when disabled: `Enable Hardware-Accelerated GPU Scheduling in Windows Settings → System → Display → Graphics (requires reboot).`
- `BoostToggles` (`{ settings, onSave }`): list of glass rows, each with title, one-line description, and `Toggle`; changes spread a copy of `settings.boost` with one snake_case key changed and call `onSave` (store `saveSettings`). Rows and keys (all under `boost.`): `power_plan` (+ segmented control for `power_target`, values `"ultimate"` → label `Ultimate (fallback High)` and `"high"` → `High`), `process_priority` (`High priority`), `pcore_affinity` (`P-cores only — skipped on non-hybrid CPUs`), `background_throttle` with indented sub-toggles `throttle_browsers`, `throttle_spotify`, `throttle_onedrive`, `throttle_rgb`, `throttle_launchers`, and an extra-process editor (chips from `throttle_extra`, add input placeholder `obs64.exe`, add lowercases and appends on Enter, X removes), `ram_trim` (`Purge standby memory list`), `game_mode` (`Ensure Game Mode is on`), HAGS row (info only: `Checked before launch, never changed`), `gpu_binding` (`Bind discrete GPU via UserGpuPreferences (applies to the next launch too)`), `cache_before_launch` (`Clean caches before launch — runs the cleaner synchronously with a Cancel launch option`).
- `CacheCleaner`: header `Cache Cleaner`, description, static amber warning `Cleaning shaders causes a brief stutter on the first launch while shaders rebuild.`; button **Scan caches** → `api.scanCaches(selectedGameId)` → `setCachePlan(plan)`; if `!settings.shader_warning_ack` → show first a warning confirm `Modal` (`I understand — show me the files`) that saves `shader_warning_ack: true` via `saveSettings`; then `CachePlanModal`. While scanning: spinner text `Scanning caches…`. When `cacheResult` exists: result card `Reclaimed {formatBytes(result.bytes_freed)} · {result.files_deleted} files recycled · {result.files_skipped} skipped` with expandable skipped list (`path — reason`), button `Close` → `resetCacheFlow()`. History list from `api.getCacheHistory()` (refreshed when `cacheResult` changes): last 5 runs (`formatRelative(started_at)`, `formatBytes(bytes_freed)`, `{files} files`, `{skipped} skipped`).
- `CachePlanModal` (`{ plan, open, onClose }`): dry-run preview — title `Cache clean preview`; total `formatBytes(plan.total_bytes)` and `{plan.entries.length} files`; per-category group (in `CATEGORY_LABELS` order) with checkbox (default checked, disabled when the category has 0 entries), file count + bytes from `plan.totals`, and a scrollable file list (`max-h-40 overflow-y-auto`, mono paths, size right-aligned; render up to 200 per category with `… and N more`); skipped entries count line; footer warning `Files are moved to the Recycle Bin. Locked or in-use files are skipped.`; buttons `Cancel` and primary `Move {selectedCount} files ({formatBytes(selectedBytes)}) to Recycle Bin` (disabled at 0) → `api.cleanCaches(plan.id, selectedCategories, selectedGameId)`; on reject → toast error + `resetCacheFlow`. While `cacheProgress` is non-null and `cacheResult` is null the modal switches body to a progress view: current category label, `ProgressBar`, `{files_done}/{files_total}`, `formatBytes(bytes_done)`; `cache:done` sets `cacheResult` and the modal/result card shows the outcome.
- `OptimizerView`: page title `Optimizer` + subtitle `Boost profile`, `SystemReportStrip`, two-column layout on `xl` (`BoostToggles` left, `CacheCleaner` right), single column below. Loads settings/report on mount if null.
- Consumes: store, `api`, primitives, Tasks 10, 12.

- [ ] **Step 1: Implement** the four optimizer components and the view per Interfaces.
- [ ] **Step 2: `npm.cmd run build` → exit 0.**
- [ ] **Step 3: Commit** `feat: add optimizer page with system report, boost toggles, and cache cleaner flow`.

### Task 16: Settings page, README, full build verification

**Files:**
- Create: `src/views/SettingsView.tsx`; modify `src/App.tsx`, `README.md`, `build.ps1` (add `npm.cmd test` before `npm.cmd run build`).

**Interfaces:**
- `SettingsView`: sections as glass cards — **General**: toggles `minimize_to_tray` (`Close button hides to tray`), `tray_quick_launch` (`Show favorites in the tray menu`), `startup_with_windows` (`Start Redline when I sign in`), info row admin helper status (`report.helper_connected`) with `Enable admin helper` button (`api.ensureHelper` → refresh report), button `Open data folder` (`api.openDataFolder()`), button `Refresh system report`. **Steam**: `Scan Steam library` button → `api.scanSteam()` → toast summary + `refreshGames`; ignored apps list (`settings.steam_ignored_appids`, chips with X that removes and saves). Note: removing an ignored appid only makes the next scan reconsider it. **Watched folders**: list of `settings.watched_folders` with remove X (saves → backend re-syncs watcher); `Add folder` → `api.pickWatchedFolder()` → refresh settings; helper text `New .exe files that appear in these folders are added to your library automatically.` Every control saves through store `saveSettings` and shows an error toast on failure.
- `App.tsx`: render `SettingsView` for `view === "settings"`; remove placeholder.
- `README.md`: what Redline is; feature list; prerequisites (Windows 10/11, WebView2 runtime, Rust + cargo, Node 20+, MSVC Build Tools or the GNU toolchain described in Task 1, and which one this machine used); `dev.ps1` / `build.ps1` usage; where data lives; how the admin helper works (one UAC prompt per session, only when power plan or RAM trim is enabled; nothing else elevated); safety notes for the cache cleaner; manual smoke checklist: add a game via dialog, add via Steam scan, toggle favorite, edit args, launch without boost, Boost & Launch and watch step toasts, verify power plan restored after exit, kill Redline while the game runs and relaunch (game alive, tracking resumed, no second boost), run cache dry-run → clean → confirm files in Recycle Bin → confirm `Reclaimed` total, check tray quick launch, folder watch adds a copied exe; known limitations (throttled processes keep lower priority if Redline is killed hard and never reopened; HAGS is check-only; only Steam is auto-detected).
- `build.ps1`: insert `npm.cmd test` after `npm.cmd ci`.
- Consumes: Task 10/11 commands, Task 12 store.

- [ ] **Step 1: Implement** `SettingsView` and wire it in `App.tsx`.
- [ ] **Step 2: `npm.cmd run build` and `npm.cmd test` → pass.**
- [ ] **Step 3: Run full `./build.ps1`** (or `powershell -ExecutionPolicy Bypass -File build.ps1`). Expected: all cargo tests pass, release exe built, printed size < 30 MB, script exits 0. If size > 30 MB, report the measured size and trim (e.g. confirm `strip`/`lto` are active) before committing.
- [ ] **Step 4: Write README** per Interfaces and confirm the smoke checklist matches every section of the spec.
- [ ] **Step 5: Commit** `feat: add settings page, README, and verified build script`.

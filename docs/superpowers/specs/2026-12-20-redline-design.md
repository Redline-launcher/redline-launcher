# Redline — Windows game launcher with a performance-focused boost pipeline

Date: 2026-12-20
Status: draft for approval

## 1. Intent and why

A native Windows launcher for one person's own desktop, used daily to start games
with less friction and better 1% lows than double-clicking an exe from an
overloaded desktop. The optimizer is the product; the library exists to serve it.

The user picked approach **C — optimizer first, library thin**: the boost pipeline
and cache cleaner are built to depth; the library starts with manual `.exe` paths
(plus Steam detection, because it is exact and cheap) and grows adapters later.

## 2. Goals

- One click ("Boost & Launch") applies a configurable boost profile, starts the
  game, keeps tuning it while it runs, and restores the machine when it exits.
- A cache cleaner that is genuinely safe: dry-run preview first, Recycle Bin only,
  locked files skipped, never touches saves, mods, or screenshots.
- Playtime tracked in SQLite and written at least every 30 s.
- A launcher you would leave running in the tray: dark glass UI, quick-launch from
  tray, favorites.
- Single portable `Redline.exe` under 30 MB, WebView2 only, no Electron.

## 3. Non-goals (this version)

- Store adapters beyond Steam and manual paths. Epic, GOG, EA, Ubisoft,
  Battle.net, Xbox/Game Pass land later as separate modules. The `games.source`
  column and a detector trait leave room for them.
- Store sign-in, installs, updates, cloud saves, friend lists.
- Anti-cheat compatibility engineering. The launcher never injects into a game.
- Overlay, FPS counter, screenshots, controller support.

## 4. Anti-goals (failure modes to avoid)

- Launching games with elevated rights (breaks overlays, trips anti-cheat).
- A cache cleaner that deletes anything a user would miss, or hard-deletes on
  failure.
- Boost changes left behind after a crash, exit, or power loss.
- Detection that claims games exist when it is guessing.
- A UAC prompt on every launch.

## 5. Constraints and environment findings

- Tauri 2, Rust 1.100 (installed at `%USERPROFILE%\.cargo\bin`, not on PATH in a
  fresh shell), React 18 + TypeScript + Tailwind + Framer Motion, system WebView2
  (runtime 159 is installed).
- **Blocking for compilation, not for writing code:** no MSVC linker and no
  Windows SDK on this machine today. `cargo build` of any `windows`/Tauri crate
  fails until Visual Studio Build Tools (VCTools workload) are installed.
  C: has ~10.4 GB free; Build Tools need roughly 5–7 GB installed. Installing them
  needs admin. Until then, verification is limited to `cargo check`-less static
  review, frontend `tsc` / `vite build`, and unit tests that do not link Win32.
- Workspace root is not a git repo and holds other unrelated projects. Redline
  lives in its own folder: `<workspace>/redline/`.
- Privileges: launcher runs unelevated. Only the power-plan step and the standby
  memory purge need admin; both go through an elevated helper (§8). GPU binding
  is a per-user HKCU setting and needs no admin (§7.5).

## 6. Approaches considered

- **A — All eight stores on day one.** Rejected: Battle.net `product.db` is
  protobuf, Game Pass lives behind `WindowsApps` permissions; the library would
  be partly guessed, and the optimizer — the point — would arrive late.
- **B — Steam + manual solid, other stores as adapters.** Workable, but the user
  does not need eight stores to get daily value.
- **C — Optimizer first, library thin. Chosen.** Full boost pipeline, cache
  cleaner, tray, playtime, manual exe adds, Steam scan. Adapters later.
- **Elevation: whole app always elevated.** Rejected: child games inherit the
  token and break overlays/anti-cheat.
- **Elevation: elevated helper process with a named pipe, started on demand and
  kept for the app session. Chosen.** One UAC prompt per session, only when a
  boost feature that needs it is enabled; helper exits when the launcher exits.

Calls made by the builder (correct any of them):

1. Steam detection stays in scope despite "manual paths only" — it is one exact
   parser and was in the original spec.
2. Product name **Redline**, folder `redline/`, identifier `com.redline.launcher`.
3. HAGS is checked and reported, never changed automatically (toggling it needs a
   reboot).
4. "Steam Workshop cache" means download temp/partial data only, never
   `workshop/content` (see §7.6) — the literal reading would delete mods.
5. Games outlive the launcher: the job object does not kill on close; Stop is
   explicit (§7.3).
6. Games started outside Redline are tracked for playtime and can be stopped,
   but get no boost (§7.3).
7. Background throttle covers only processes already running at boost time (§7.4).
8. A second Boost & Launch while a boosted game is running is refused (§7.4).
9. Pre-launch cache cleaning blocks the launch, with a Cancel launch button (§7.4).

## 7. Design

### 7.1 Process and crate layout

```
redline/
  package.json  vite.config.ts  tsconfig.json  tailwind.config.js  index.html
  build.ps1  dev.ps1  README.md
  src/                          React frontend
  src-tauri/
    Cargo.toml  tauri.conf.json  build.rs  capabilities/default.json
    icons/
    src/
      main.rs        entry: parses --helper, else runs Tauri app
      lib.rs         Tauri builder, plugin/state wiring, tray
      helper/        elevated helper mode (named-pipe server, Win32 ops)
      commands/      tauri::command handlers grouped by domain
      db/            rusqlite pool wrapper, schema, migrations, repositories
      library/       game model, add/update, steam detector, folder watcher
      launch/        CreateProcess, job object, tracker, playtime
      boost/         pipeline, steps, snapshot/restore, background throttle
      cache/         scanner, exclusions, recycle-bin delete, categories
      win/           thin safe wrappers over Win32 (priority, affinity, cpusets,
                     power, memory, dxgi, registry, processes, recycle)
      events.rs      event name constants + payload structs
```

Backend: `tokio` runtime via Tauri, `rusqlite` (bundled) behind a
`Mutex<Connection>` inside `AppState` (single user, low write rate; no pool
needed), `windows` crate for Win32, `walkdir`, `notify`, `serde`, `serde_json`,
`anyhow`, `thiserror`, `chrono`. No async SQLite wrapper.

Frontend: Vite, React 18, TypeScript strict, Tailwind (dark-only), Framer Motion,
`lucide-react` icons, `zustand` for UI state. No router: a `view` enum in the
store. Typed `invoke` wrappers live in `src/lib/ipc.ts`; every event payload type
is mirrored there.

### 7.2 SQLite schema (migrations via `PRAGMA user_version`)

```sql
games(
  id INTEGER PK, name TEXT NOT NULL, description TEXT NOT NULL DEFAULT '',
  exe_path TEXT NOT NULL UNIQUE,
  args TEXT NOT NULL DEFAULT '', cover_path TEXT, install_dir TEXT,
  install_size INTEGER NOT NULL DEFAULT 0, source TEXT NOT NULL DEFAULT 'manual',
  external_id TEXT, temp_dirs TEXT NOT NULL DEFAULT '[]',
  added_at INTEGER NOT NULL, last_played INTEGER, playtime_seconds INTEGER NOT NULL DEFAULT 0,
  favorite INTEGER NOT NULL DEFAULT 0
)
sessions(id INTEGER PK, game_id INTEGER NOT NULL REFERENCES games(id) ON DELETE CASCADE,
  started_at INTEGER NOT NULL, ended_at INTEGER, seconds INTEGER NOT NULL DEFAULT 0)
settings(key TEXT PK, value TEXT NOT NULL)           -- JSON-encoded values
cache_runs(id INTEGER PK, started_at INTEGER NOT NULL, files INTEGER NOT NULL,
  bytes_freed INTEGER NOT NULL, skipped INTEGER NOT NULL)
```

DB file: `%LOCALAPPDATA%\Redline\redline.db`. Settings include `boost.*` toggles,
power plan target, background throttle lists, watched folders, helper consent,
and `boost.active` (the crash-recovery snapshot, §7.4).

### 7.3 Launching, process tracking, stop

- Launch through `CreateProcessW` (no shell), cwd = exe directory, args appended
  from `games.args`, `CREATE_UNICODE_ENVIRONMENT`, no `CREATE_NEW_CONSOLE` for GUI
  subsystems. The process is assigned to a Job Object **without**
  `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`: "Stop" calls `TerminateJobObject`
  explicitly (killing the tree), while closing Redline — or Redline crashing —
  leaves the game running. A game must outlive the launcher.
- Handle inheritance: only standard handles are passed. No elevation.
- Tracker task per running game: 500 ms `WaitForSingleObject` on the process
  handle, plus a 30 s tick that writes elapsed seconds to `sessions` and emits
  `game:tick`. On exit: finalize session, update `last_played` and
  `playtime_seconds`, run restore (§7.4), emit `game:exited`.
- **Externally started games are tracked too** (started from Steam or Explorer).
  A polling loop runs every 2 s while any library game has no live session:
  snapshot processes (`CreateToolhelp32Snapshot` + `QueryFullProcessImageNameW`),
  match full exe path against `games.exe_path`. On a match it opens the PID,
  starts a session in *attached* mode, and tracks it exactly like a launched game
  (live elapsed time, 30 s saves, Stop, exit finalize). Stop in attached mode kills
  that PID and its descendants by walking the parent-PID chain from a snapshot
  (no job handle exists for it). External starts get tracking only — no boost.
  A game launched by Redline is tracked by handle and is skipped by the poller
  once its session exists.
- Crash reconciliation on startup: sessions with `ended_at IS NULL` are closed
  at their last saved `seconds` (not wall-clock to now), so a powered-off PC does
  not inflate playtime. If such a game's exe is still running at startup, its
  session is resumed instead.
- A drop-down on the detail panel: Boost & Launch (default), Launch without
  boost. Favorites double-click in grid = Boost & Launch.

### 7.4 Boost pipeline

Ordered, each step independently toggleable in Settings → Optimizer. Each emits
`boost:step { step, status: skipped|pending|running|ok|failed|warning, detail }`.

Rules that hold for the whole pipeline:

- **One boost at a time.** Boost & Launch while a boosted game is live is refused
  with a message naming the running game ("… is running with a boost active —
  stop it first"). There is one snapshot and one power plan; plain Launch without
  boost stays allowed. A game started externally does not hold a boost.
- **The pre-launch cache clean is synchronous.** If "Clean caches before launch"
  is on, Redline scans, shows the progress modal, cleans, then launches. The
  modal has "Cancel launch", which aborts before `CreateProcessW`. Typical
  duration is seconds; delete happens before the game starts, which is the point.
- **Background throttle is a point-in-time action.** Only processes running when
  the boost is applied are throttled. Processes started later (a browser opened
  mid-session) are left alone; there is no watcher and no per-process hook. This
  keeps restore exact and behavior predictable.

Pre-launch:

1. **Snapshot** (always on): current power plan GUID, throttle targets with their
   current priority class, Game Mode value, start time. Persisted to settings key
   `boost.active` *before* the first change, so a crash is recoverable.
2. **Power plan**: if enabled and helper is available, set Ultimate Performance
   GUID `e9a42b02-d5df-448d-aa00-03f14749eb61`; if that scheme does not exist on
   the machine, High Performance `8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c`. Target
   selectable in Settings (Ultimate (fallback High) | High). No powercfg subprocess:
   `PowerSetActiveScheme` via helper.
3. **RAM trim**: `NtSetSystemInformation(SystemMemoryListInformation, …)` with
   `MemoryPurgeStandbyList (4)` via helper; reports pages freed. Failures (e.g.
   privilege missing) are a `warning`, never fatal.
4. **Game Mode**: write `HKCU\Software\Microsoft\GameBar\AutoGameModeEnabled = 1`
   if not already 1 (unelevated). Also read GameDVR state for the system report.
5. **HAGS check**: read `HKLM\SYSTEM\CurrentControlSet\Control\GraphicsDrivers\HwSchMode`.
   `2` = enabled, `1` = disabled. Surface as a step warning + a link to
   Settings → System if disabled. Never modified.
6. **GPU binding**: if enabled and more than one hardware adapter is present
   (DXGI enumeration; laptops/hybrids), write
   `HKCU\Software\Microsoft\DirectX\UserGpuPreferences` value name = full exe
   path, data `GpuPreference=2;`. DXGI reads this at process start, so writing it
   immediately before `CreateProcessW` applies to this launch too. The value stays
   in the registry for launches from Steam/desktop afterwards; the UI says so.
7. **Background throttle**: snapshot and lower to `IDLE_PRIORITY_CLASS` every
   running user process whose exe name is in the enabled default lists —
   browsers (chrome, msedge, firefox, brave, opera, vivaldi), Spotify, OneDrive,
   RGB/motherboard utilities (LightingService, RGBFusion, OpenRGB, iCUE and
   similar), and idle launchers (Steam, EpicGamesLauncher, Battle.net, EADesktop,
   UbisoftConnect, GalaxyClient). Lists editable in Settings. Never touches the
   game, Redline, or the helper.
8. **Cache cleaner** (opt-in toggle "Clean caches before launch", or manual from
   the Optimizer page): runs the dry-run silently and deletes only if the user
   enabled auto-clean; shows the shader-stutter warning once, remembered.

Launch, then post-launch:

9. **Process tune** (async task): poll for the game PID (already known from
   `CreateProcessW`; also picks up games started via Steam). Then
   a. `SetPriorityClass(HIGH_PRIORITY_CLASS)` (if enabled);
   b. P-core affinity (if enabled): `GetSystemCpuSetInformation` →
      `SYSTEM_CPU_SET_INFORMATION.EfficiencyClass`; take the CPU sets with the
      highest class. If there is only one class (non-hybrid) or only one class
      with a single core, leave affinity untouched. Apply via
      `SetProcessDefaultCpuSets` when the machine has multiple processor groups
      or >64 logical CPUs, otherwise `SetProcessAffinityMask` (group 0).

Restore:

- On **game exit** (tracked by handle or attached): throttle targets get their
  original priority class back by PID, verifying the PID still holds the same exe
  name; power plan is set back to the snapshot GUID via helper; `boost.active` is
  cleared. The game's own priority/affinity need no undo — the process is gone.
- On **launcher exit or crash while a game is running**: the game keeps running
  (no kill-on-close, §7.3). Redline restores the machine-wide state before
  exiting — throttled processes and the power plan — and clears `boost.active`.
  The game's priority/affinity simply persist until it exits. On next startup the
  open session is resumed by the poller or closed at its last saved seconds.
- On **next startup with `boost.active` still present** (launcher was killed
  hard): restore runs from the snapshot as above; PIDs are matched only when the
  exe name still matches. If the launcher is never restarted, throttled processes
  keep their lower priority until they exit or the machine reboots — accepted
  limitation, and the only state that can outlive a crash.
- Restores are idempotent and best-effort; each failure is logged and shown as a
  toast, never blocking.

### 7.5 Elevated helper

- Same binary, mode selected in `main.rs` before Tauri starts:
  `Redline.exe --helper --pipe <name> --token <random>`.
- Started by the parent with `ShellExecuteExW` (`runas`, hidden window) the first
  time an admin step is actually needed (power plan enabled, or RAM trim
  enabled). The user sees one UAC prompt per launcher session; declining it turns
  the affected steps into `skipped: needs admin` and the rest of the boost still
  runs. Consent is remembered but re-prompted at most once per session
  automatically; manual "Enable admin helper" button in Settings.
- Transport: `\\.\pipe\redline-helper-<pid>` with a 32-byte token as the first
  message (prevents other local processes from driving it). Length-prefixed JSON
  request/response:
  `{ "id": 1, "op": "power.set" | "power.get" | "memory.purge" | "hags.get" | "ping", ... }`.
- Helper exits when the pipe breaks, or after 15 min idle with no game running.
- Ops are implemented with direct Win32 calls (`PowerSetActiveScheme`,
  `NtSetSystemInformation`, registry HKLM read). No `powercfg` / `cmd` / shell.

### 7.6 Cache cleaner

Two phases, always: `cache_scan` returns a `CachePlan` (list of entries with
category, path, size; totals; skipped roots with reason). UI shows the plan,
grouped by category, checkboxes per category, warning text. `cache_clean(plan_id)`
deletes only paths present in that plan (re-validated against the exclusion
rules at delete time).

Categories and roots:

| Category | Root(s) | Notes |
|---|---|---|
| DirectX shaders | `%LOCALAPPDATA%\D3DSCache` | |
| NVIDIA | `%LOCALAPPDATA%\NVIDIA\DXCache`, `…\GLCache` | `NV_Cache` under ProgramData skipped (driver-owned, needs admin) |
| AMD | `%LOCALAPPDATA%\AMD\DxCache`, `…\GLCache`, `…\DxcCache` | missing dirs skipped silently |
| Steam | `<steam>\steamapps\workshop\temp\*`, `<steam>\steamapps\downloading\<appid>` for the selected game's appid | only when `steam.exe` is not running; never `workshop\content`, `common`, `userdata` |
| Windows Temp | `%TEMP%` (`%LOCALAPPDATA%\Temp`) | files currently open are skipped |
| Game temp | each path in `games.temp_dirs` for that game | user-added only; validated against exclusions |

Safety rules, enforced in a pure function `is_protected(path, context)` that is
unit-tested:

- Never follow junctions or symlinks; skip reparse points during walk.
- Never delete a path that is, or is inside: `steamapps\common`, `steamapps\workshop\content`, `userdata`,
  `Documents`, `Saved Games`, `%APPDATA%`, any folder named `screenshots`, `saves`, `savegames`, `mods`,
  or any file with extension `.sav`, `.save`, `.sfs`, `.slot`. A root that resolves inside a protected
  path is rejected before scanning.
- Directories are removed only if empty after deletions; no recursive directory delete.
- Delete via `SHFileOperationW` with `FOF_ALLOWUNDO | FOF_SILENT | FOF_NOCONFIRMATION | FOF_NOERRORUI`
  (Recycle Bin). If the Recycle Bin does not accept a file (e.g. removable
  volume, file open elsewhere), the file is skipped and reported — never retried
  with a hard delete. Files larger than the Recycle Bin's configured limit are
  likewise skipped, not permanently deleted.
- Files open with a write handle (games running, shaders in use) are detected by
  a share-mode probe before the recycle call and skipped gracefully.
- The scan is a snapshot; delete re-runs `is_protected` and re-checks that the
  path is under its category root and still exists.

Progress: `cache:progress { category, files_done, files_total, bytes_done }` at
most every 100 ms; `cache:done { bytes_freed, files_deleted, files_skipped, skipped }`.
"Space reclaimed" is the sum of sizes of files actually recycled, shown on
completion and stored in `cache_runs`.

### 7.7 Library (thin scope)

- Add game: native file dialog (`tauri-plugin-dialog`) filtered to `.exe`.
  Name defaults to the exe's `FileVersionInfo`/file description or file stem;
  install dir = exe's parent, install size = parent folder walked (bounded,
  skips reparse points); cover auto-picked from common cover filenames in the
  install dir, otherwise a generated gradient placeholder from the name hash.
- Steam scan: locate Steam root from `HKCU\Software\Valve\Steam\SteamPath`, parse
  `steamapps\libraryfolders.vdf` (all library roots), then each
  `appmanifest_*.acf` (`appid`, `name`, `installdir`, `SizeOnDisk`); exe resolved
  from `installdir` by preferring the exe matching the folder name, else the
  largest `.exe` outside `_CommonRedist`, `redist`, `Support`, `Tools`. Games added
  with `source = 'steam'`, `external_id = appid`. Re-scan is idempotent (upsert
  on `exe_path`, never overwrite manual args/cover/favorite). A game the user
  removed is remembered in settings as ignored so re-scan does not resurrect it.
- Folder watch: user-configured folders, non-recursive per configured folder plus
  one level deep; `notify` recommended watcher, 2 s debounce. A new `.exe` is
  added as `manual` if its path is not inside any known game's install dir and
  its name is not a known helper/uninstaller (`unins*`, `vcredist*`, `dxsetup*`,
  `*setup*`). Emits `library:changed`.
- Edit: name, args, cover (choose image → copied into
  `%LOCALAPPDATA%\Redline\covers\<id>.<ext>`), temp dirs, favorite. Remove asks
  whether to also delete Redline's cover copy; never touches game files.

### 7.8 Frontend

Sidebar: **Library**, **Favorites**, **Optimizer**, **Settings**, with running-game
indicator. Main views:

- **Library / Favorites**: header with search, sort (name, playtime, size,
  recently added, last played), grid/list toggle. Grid cards: cover (16:10,
  gradient fallback), name, source badge, size, playtime, last played, favorite
  star, hover lift + glow + quick actions. List rows: same data compactly.
  Empty state offers "Add game", "Scan Steam", "Watch a folder".
- **Detail panel**: right slide-over (Framer Motion spring), cover, description
  (auto-filled from the exe's file description at add time, editable plain-text
  notes stored on the game), stats
  (playtime total, last played, size, install dir), launch args input (saved on
  blur), temp dirs, source, buttons: **Boost & Launch**, Launch without boost,
  **Stop** (shown while running, with live elapsed time), Remove.
- **Optimizer**: system report strip (CPU P-core count, hybrid yes/no, GPUs,
  HAGS on/off, Game Mode, active power plan, admin helper connected or not).
  Toggle cards for each boost step: Power plan (+ target select), Process
  priority, P-core affinity, Background throttle (+ category lists), RAM trim,
  Game Mode, HAGS check (always-on info), GPU binding, Clean caches before
  launch. Cache cleaner card: "Scan caches" → dry-run plan modal (grouped list,
  per-category checkboxes, estimated size, shader-rebuild warning) → "Move N
  files to Recycle Bin" with progress bar → result (space reclaimed, skipped
  list). Last-run history from `cache_runs`.
- **Settings**: general (start with Windows optional — registry Run key; minimize
  to tray on close; theme is fixed dark), admin helper status + enable button,
  background throttle lists, Steam scan button + ignored games, watched folders,
  data (open DB folder). All settings persisted to SQLite via
  `get_settings`/`set_setting`.

Design language: near-black canvas (`#08090c`) with two soft radial accent glows
(violet `#7c5cff`, cyan `#22d3ee`); glass cards `bg-white/[0.04]`,
`backdrop-blur-xl`, 1px `white/[0.08]` border, 16–20px radii; accent gradient for
primary actions; tabular numerals for stats; Inter/Segoe UI Variable for text,
JetBrains Mono for numbers and paths. Motion: 180–240 ms ease-out transitions,
`AnimatePresence` for panel/modal, layout animation on grid/list switch, respects
`prefers-reduced-motion`. Window: 1280×800 default, min 1024×680, custom title
bar (decorations off) with drag region and window controls.

### 7.9 Tray

Tauri built-in tray: left click → show/focus window; menu: **Open Launcher**,
separator, quick-launch entries for up to 8 favorites (Boost & Launch), separator,
**Quit**. Menu rebuilt on `library:changed`/favorite change. Closing the window
hides to tray (setting); Quit stops helper, restores any pending boost, and exits.

### 7.10 Build, size, and delivery

- `dev.ps1`: adds `%USERPROFILE%\.cargo\bin` to PATH for the session, starts
  `npm run tauri dev`.
- `build.ps1`: checks node, cargo, MSVC link.exe, Windows SDK; runs `npm ci`,
  frontend `tsc --noEmit`, `cargo test` (lib tests), `npm run tauri build`;
  prints exe path and size and fails if > 30 MB.
- Release profile: `opt-level = "z"`, `lto = true`, `codegen-units = 1`,
  `panic = "abort"`, `strip = true`; `bundle.targets = ["nsis"]` optional,
  primary deliverable is `src-tauri/target/release/redline.exe`.
- Icons: generated app icon set (PNG/ICO) checked in.

### 7.11 Testing and verification

- Rust unit tests (no Win32 linking needed where avoidable): VDF/ACF parsers,
  `is_protected` and category-root rules, cache scan against synthetic temp dirs
  with injected roots, DB migrations and repositories, playtime reconciliation,
  settings JSON round-trip, helper protocol framing, P-core selection given
  synthetic `EfficiencyClass` arrays, GPU-preference string building.
- Frontend: `tsc --noEmit`, `vite build`.
- Integration: `cargo test` plus `cargo build --release` only once MSVC is
  installed. Manual smoke checklist in README (add game, Steam scan, boost
  launch + restore on exit, kill launcher mid-game and relaunch to confirm
  restore, cache dry-run → clean → verify files in Recycle Bin, tray quick
  launch).
- Win32 calls are isolated in `win/` behind small functions; destructive ones
  (recycle delete, process tune) are only exercised by the manual checklist.

## 8. Left to the builder

- Exact internal module boundaries within the crates listed, async task
  structure, and error type shapes.
- Concrete visual composition of each view within the design language.
- Icon artwork.
- Choosing the zustand store shape and event subscription plumbing.
- Anything not listed here that does not change observable behavior or safety.

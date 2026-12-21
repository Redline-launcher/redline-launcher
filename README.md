# Redline

Redline is a native Windows game launcher with a performance optimizer at its
core. It keeps your games in one library, tracks playtime, and applies a
configurable set of boost steps while a game runs, then restores everything
when the game exits.

Built with Tauri 2 (Rust backend) and React 18 + TypeScript + Tailwind
frontend. There is no Electron and no bundled browser: the UI runs in the
system WebView2 runtime, which keeps the single `.exe` small.

## Features

- **Library** - add games manually (`.exe` picker) or auto-detect from Steam;
  featured game, shelves, search, favorites, and sorting.
- **Game detail panel** - edit name, description, launch arguments, and extra
  temp folders; Launch, Boost & Launch, and Stop.
- **Real game icons** - each game shows its own icon, taken from its
  executable (the same icon its desktop shortcut shows), with the Redline icon
  as fallback.
- **Playtime tracking** - live timer while a game runs, saved every 30 s and on
  exit, including games started outside Redline (tracked, not boosted).
- **Dashboard** - library and system at a glance: playtime, running games,
  quick actions, boost profile, live system status, and recent sessions.
- **Stats page** - total playtime, most played game and its share, average and
  longest session, this week vs last week, per-game ranking, a 14-day activity
  chart, and recent sessions, all computed from the local database.
- **Performance Center** - Quick Boost in *Safe* or *Performance* mode, Revert,
  power plan switching, a background process manager with priority controls,
  a startup application manager (reversible), and a change history with Undo.
- **System monitor** - live CPU, RAM, GPU, disk, and network readings, plus a
  compact always-on-top overlay window.
- **Benchmark center** - a repeatable CPU / memory / disk benchmark with score,
  history, and before/after comparison (FPS capture is not included; see
  Known limitations).
- **Per-game profiles** - a game can have its own boost profile, applied
  automatically whenever it launches from Redline.
- **Boost profile** - each step can be toggled:
  - Power plan (High performance, or Ultimate Performance with High fallback;
    the previous plan is restored on exit)
  - Process priority (High) and P-core affinity on hybrid CPUs
  - Background throttle (browsers, Spotify, OneDrive, RGB software, launchers,
    plus your own extra process names)
  - Game Mode check and Hardware-Accelerated GPU Scheduling (HAGS) check
  - GPU binding for hybrid laptops/desktops (`GpuPreference` in
    `HKCU\...\UserGpuPreferences`)
  - Cache cleaner before launch (optional, cancellable)
  - RAM trim (standby list purge)
- **Cache cleaner** - dry-run preview of shader, download, and temp caches,
  per-category selection, progress, history, and a result summary. Everything
  is moved to the Recycle Bin and locked files are skipped.
- **System tray** - quick-launch favorites and "Open Launcher"; the window
  hides to the tray instead of closing when that setting is on.
- **Folder watching** - new `.exe` files that appear in watched folders are
  added to the library automatically.
- **Settings** - tray behavior, start with Windows, Steam scan and ignored
  apps, watched folders, and admin helper status.

All settings and library data live in a local SQLite database. Nothing is sent
anywhere.

## Prerequisites

- Windows 10 or 11 (x64).
- **WebView2 runtime** - preinstalled on current Windows 10/11; otherwise
  install the Evergreen runtime from Microsoft.
- **Rust + cargo** (<https://rustup.rs>). The default MSVC toolchain needs the
  Visual Studio C++ build tools (see next item). A GNU toolchain also works if
  `gcc` is available.
- **Node.js 20+** (with `npm`).
- **MSVC Build Tools** - "Visual Studio Build Tools" with the *Desktop
  development with C++* workload, or an installed Visual Studio with the C++
  workload. This machine built with the `stable-x86_64-pc-windows-msvc`
  toolchain from Rust 1.100.

## Develop and build

From the `redline` folder:

```powershell
./dev.ps1     # Vite dev server + Tauri window
./build.ps1   # full build: npm ci, tests, cargo tests, release exe
```

`build.ps1` runs the frontend type-check and bundle, the frontend unit tests,
the Rust test suite, and a release build (`tauri build --no-bundle`). It fails
if `src-tauri/target/release/redline.exe` is missing or larger than 30 MB.

The scripts prepend `%USERPROFILE%\.cargo\bin` to `PATH` automatically, so a
fresh terminal works even if cargo isn't on `PATH`.

## Where data lives

- Database: `%LOCALAPPDATA%\Redline\redline.db` (games, settings, playtime,
  cache history)
- Cover art: `%LOCALAPPDATA%\Redline\covers\`

Use **Settings -> Open data folder** to open this location. Delete it to reset
Redline completely (games and settings are lost; installed games are not).

**Backup / restore:** with Redline closed, copy this folder somewhere safe. To
restore, close Redline and copy the backup back into place (the database plus
the covers folder). Crash logs are written to `crash.log` in the same folder
and are never uploaded.

## The admin helper

Redline itself always runs unelevated. A few Windows operations need
administrator rights:

- changing the power plan
- purging the standby memory list (RAM trim)

Only when one of those steps is enabled does Boost & Launch start a small
elevated helper (`Redline.exe --helper ...`) through one UAC prompt. The helper
talks to the launcher over a named pipe and exits with the launcher session.
Everything else - priority, affinity, background throttle, GPU preference,
cache cleaning, Game Mode/HAGS checks - runs without elevation.

## Cache cleaner safety

- Nothing is deleted until you review the preview and confirm.
- Files are moved to the **Recycle Bin**, so a mistaken clean can be undone.
- Locked or in-use files are skipped, never forced.
- Saves, mods, and screenshots are never touched. Steam scanning is limited to
  download/temp data (`steamapps\workshop\temp`, `steamapps\downloading`), never
  `workshop\content`.
- Cleaning shader caches causes a brief stutter on the first launch afterwards
  while shaders rebuild - Redline warns you once and remembers.

## Manual smoke checklist

1. Add a game via the file dialog.
2. Add games via **Settings -> Scan Steam library**.
3. Toggle a favorite and check it appears under Favorites and in the tray
   menu.
4. Edit launch arguments and save.
5. Launch without boost.
6. Boost & Launch and watch the step toasts.
7. After exit, verify the original power plan is restored.
8. Kill Redline while a game runs, relaunch: the game is still alive, tracking
   resumes, and no second boost is applied.
9. Run a cache dry-run, clean a category, confirm files are in the Recycle Bin,
   and check the "Reclaimed" total.
10. Check tray quick launch.
11. Copy an `.exe` into a watched folder and confirm it is added to the
    library.

## Known limitations

- Throttled processes keep their lowered priority if Redline is killed hard and
  never reopened (normal exit restores them).
- HAGS is checked and reported only, never changed by Redline.
- Only Steam is auto-detected; Epic, GOG, and others are added manually.
- Playtime for games started outside Redline is tracked only while Redline
  runs.
- FPS, frame times and 1% lows are not captured: that needs a capture driver
  such as PresentMon. The Benchmark page measures CPU, memory and disk
  throughput instead.
- CPU/GPU temperatures are not available through the standard Windows APIs, so
  the monitor shows "No temperature sensor available" instead of a guess.
- Automatic updates need a hosted update endpoint and are not enabled; install a
  new build from the NSIS installer.
- Crash reports are written locally (`%LOCALAPPDATA%\\Redline`) and are never
  uploaded without consent.

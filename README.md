# Redline

Redline is a native Windows game launcher. It keeps your games in one place,
tracks playtime, shows live system information, and records benchmarks and FPS
history.

Built with Tauri 2 (Rust backend) and React 18 + TypeScript + Tailwind. No
Electron: the UI runs in Windows' WebView2 runtime, keeping the single exe
small.

## Features

- **Library** - add games manually (`.exe` picker) or auto-detect from Steam;
  watched folders, automatic detection of games started outside Redline,
  favorites, search, editing name/description/launch arguments, real game icons
  from each `.exe`.
- **Dashboard** - library and hardware at a glance, running games, quick
  actions, recent sessions.
- **Stats page** - total playtime, most played game and its share, average and
  longest session, this week vs last week, per-game ranking, a 14-day activity
  chart, and recent sessions.
- **System monitor** - live CPU, RAM, GPU (VRAM), disk and network readings,
  plus a compact always-on-top overlay window.
- **Benchmark center** - repeatable CPU / memory / disk test with score and
  history, plus an FPS chart for lowest / average / highest FPS per game and
  overall.
- **Settings and tray** - tray quick launch, start with Windows, Steam ignored
  apps, watched folders, local data folder.

All settings and library data live in a local SQLite database. Nothing is sent
anywhere; Redline runs completely unelevated and needs no administrator rights.

## Prerequisites

- Windows 10 or 11 (x64).
- WebView2 runtime (preinstalled on current Windows 10/11).
- Rust + cargo (<https://rustup.rs>) with either the MSVC Build Tools
  ("Desktop development with C++" workload) or a GNU toolchain with gcc.
- Node.js 20+ with npm.

This machine builds with `stable-x86_64-pc-windows-msvc` (Rust 1.100).

## Develop and build

From the `redline` folder:

```powershell
./dev.ps1     # Vite dev server + Tauri window
./build.ps1   # npm ci, tests, cargo tests, signed release exe + installer
```

`build.ps1` prepends `%USERPROFILE%\.cargo\bin` to `PATH` and signs the update
artifacts using the key stored outside the repo at
`%USERPROFILE%\.redline-updater\`.

## Where data lives

- Database: `%LOCALAPPDATA%\Redline\redline.db` (games, settings, playtime,
  benchmarks, FPS records)
- Cover art: `%LOCALAPPDATA%\Redline\covers\`
- Crash logs: `%LOCALAPPDATA%\Redline\crash.log` (local only)

Use **Settings -> Open data folder** to open this location. Delete it to reset
Redline completely (games and settings are lost; installed games are not).

**Backup / restore:** with Redline closed, copy this folder somewhere safe. To
restore, close Redline and copy the backup back into place.

## Automatic updates

Redline checks the configured GitHub release endpoint on launch. If a newer
signed version is available, it shows a popup, installs the update and restarts.
The update signing private key never lives in the repo.

## Known limitations

- Only Steam is auto-detected; Epic, GOG, and others are added manually or via
  watched folders.
- Playtime for games started outside Redline is tracked only while Redline
  runs.
- FPS, frame times and 1% lows are not captured automatically; enter them in
  the FPS chart after playing.
- The build is unsigned, so Windows may show an "unknown publisher" warning and
  some antivirus products may flag it as a false positive.

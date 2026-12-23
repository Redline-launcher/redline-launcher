# Redline roadmap

Features are shipped in small releases so each update is worth installing.

## 0.1 - current release

- Library: Steam scan, watched folders, external game detection, game details,
  launch arguments, favorites, real game icons.
- Dashboard: library and system at a glance.
- Optimizer: boost profile, Quick Boost (safe / performance), power plans,
  background process manager, startup manager, change history with Undo,
  cache cleaner, per-game boost profiles.
- Monitor: CPU, RAM, GPU (VRAM), disks, network, plus the compact overlay.
- Stats: playtime totals, per-game ranking, 14-day activity, recent sessions.
- Benchmark: CPU / memory / disk score with history, and the FPS chart.
- Settings, tray quick launch, NSIS installer, local crash log.

## Held for later updates

### 0.2 - FPS capture
- Automatic FPS capture with PresentMon is already wired, but it only works
  when Windows allows the trace session (admin, or the "Performance Log Users"
  group). 0.2 adds a guided one-time setup, 1% low FPS, and before/after
  reports built on the captured data.

### 0.3 - Sensors
- CPU/GPU temperature when a driver-free source is available
  (LibreHardwareMonitor/HWiNFO shared memory or vendor libraries).

### 0.4 - Trust and updates
- Built-in updater (popup on open, automatic install, restart) with signed
  packages - done in code; hosting the `latest.json` endpoint is what remains.
- Code signing certificate (removes the antivirus false positives).

### 0.5 - Library breadth
- Epic, GOG, Ubisoft and Xbox game detection.
- Backup/restore of the data folder from inside the app.
- Cloud sync of profiles (opt-in).

## Rules

- Each release keeps the exe under 30 MB.
- Only add a feature to a release when it can be verified.
- Update this file when a feature moves between releases.

# Redline roadmap

Features are shipped in small releases so each update is worth installing.

## 0.1 - current release

- Library: Steam scan, watched folders, external game detection, game details,
  launch arguments, real game icons, favorites.
- Dashboard: library and hardware at a glance.
- Stats: playtime totals, per-game ranking, 14-day activity, recent sessions.
- System monitor: CPU, RAM, GPU/VRAM, disks, network, compact overlay.
- Benchmark: CPU / memory / disk score with history, FPS chart.
- Settings, tray quick launch, NSIS installer, automatic signed updates.

## Held for later updates

### 0.2 - FPS capture
- Optional automatic FPS capture (external capture driver), 1% lows, and
  before/after reports built on the captured data.

### 0.3 - Sensors
- CPU/GPU temperature when a driver-free source is available.

### 0.4 - Trust
- Code signing certificate (removes the antivirus false positives).

### 0.5 - Library breadth
- Epic, GOG, Ubisoft and Xbox game detection.
- In-app backup/restore of the data folder.
- Optional cloud sync.

## Rules

- Each release keeps the exe under 30 MB.
- Only add a feature to a release when it can be verified.
- Update this file when a feature moves between releases.

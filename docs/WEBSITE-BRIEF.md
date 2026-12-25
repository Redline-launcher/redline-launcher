# Redline website brief

Paste this into any new chat, or use it as the site's content source.

## One liner

Redline is a native Windows game launcher that keeps your games together and
tracks your playtime and PC performance.

## Short description

Redline brings your games into one clean library (manual `.exe` or Steam
auto-detect), shows playtime stats and live system usage, and lets you log FPS
and run benchmarks. Everything is local, with no account and no telemetry.

## Key facts

- Platform: Windows 10/11, x64.
- Built with Tauri 2 (Rust) and React - small and fast, no Electron.
- Single exe, under 30 MB.
- Everything is local: no account, no cloud, no telemetry. Data lives in
  `%LOCALAPPDATA%\Redline`.
- Runs completely unelevated; no administrator rights or background services.
- Free download; unsigned build (Windows may show an "unknown publisher"
  warning).
- Automatic signed updates from GitHub Releases.

## Features (0.1)

- Library: Steam scan, watched folders, automatic detection of games started
  elsewhere, real game icons, favorites, search, launch arguments.
- Dashboard: library and hardware at a glance, running games, recent sessions.
- Stats: total playtime, per-game ranking, 14-day activity, recent sessions.
- System monitor: live CPU, RAM, GPU/VRAM, disk and network, plus a compact
  always-on-top overlay.
- Benchmark: repeatable CPU / memory / disk test with history, and an FPS chart
  for lowest / average / highest FPS per game and overall.
- Settings, tray quick launch, automatic updates, NSIS installer.

## Roadmap (from ROADMAP.md)

- 0.2: Optional automatic FPS capture, 1% lows, before/after reports.
- 0.3: CPU/GPU temperature sensors.
- 0.4: Code signing certificate.
- 0.5: More store detection, in-app backup/restore, optional cloud sync.

## Suggested website structure

1. Hero: name, one liner, Download button, screenshot of the library.
2. "Why Redline": clean library, playtime insight, live system info, local-only.
3. Features grid (library, stats, monitor, benchmark).
4. Screenshots (library, stats, monitor overlay, benchmark).
5. Roadmap timeline.
6. Safety: local data, no telemetry, no admin rights, unsigned-build note.
7. Download + requirements (Windows 10/11, WebView2).
8. FAQ.

## FAQ answers

- **Is it free?** Yes.
- **Does it send my data anywhere?** No. Everything is stored locally.
- **Why does antivirus warn me?** The build is unsigned, so Windows and some
  antivirus products show an "unknown publisher" warning. Microsoft Defender
  scans the file as clean; a code-signing certificate is on the roadmap.
- **Does it work on any PC?** Windows 10/11 x64. It reads hardware info with
  standard Windows APIs.
- **Does it change my system settings?** No. Redline never elevates and never
  modifies Windows power, registry, or process settings.

## Tone

Clean, confident, gamer-friendly. Short sentences. No hype words like
"revolutionary". Use dark visuals with the Redline red accent.

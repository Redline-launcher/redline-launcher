# Redline website brief

Paste this into any new chat, or use it as the site's content source.

## One liner

Redline is a native Windows game launcher with a performance optimizer built in.

## Short description

Redline keeps your games in one place and makes your PC faster before they
launch: it applies a boost profile (power plan, process priority, GPU binding,
background throttling, RAM trim, cache cleaning), then restores everything
when the game exits. It also tracks playtime, shows live system stats, and keeps
per-game profiles.

## Key facts

- Platform: Windows 10/11, x64.
- Built with Tauri 2 (Rust) and React - small and fast, no Electron.
- Single exe, under 30 MB.
- Everything is local: no account, no cloud, no telemetry. Data lives in
  `%LOCALAPPDATA%\Redline`.
- The launcher never runs as administrator; a narrow helper handles only the
  power plan and RAM trim.
- Free download; unsigned build (Windows may show an "unknown publisher"
  warning).

## Features (0.1)

- Library: Steam scan, folder watching, automatic detection of games started
  elsewhere, real game icons, favorites, search, launch arguments.
- Dashboard: library and system at a glance.
- Optimizer: boost profile, Quick Boost (Safe / Performance), power plan
  control, background app manager, startup manager, change history with Undo,
  cache cleaner with preview, per-game boost profiles.
- Monitor: live CPU, RAM, GPU/VRAM, disk and network, plus a compact overlay.
- Stats: total playtime, per-game ranking, 14-day activity, recent sessions.
- Benchmark: repeatable CPU / memory / disk test with history, FPS chart.
- Tray quick launch, settings, NSIS installer.

## Roadmap (from ROADMAP.md)

- 0.2: FPS capture setup, 1% lows, before/after reports.
- 0.3: CPU/GPU temperature sensors.
- 0.4: Code signing and auto-updates.
- 0.5: More store detection, in-app backup/restore, optional cloud sync.

## Suggested website structure

1. Hero: name, one liner, Download button, screenshot of the library.
2. "Why Redline": boost before launch, restore after exit, all local.
3. Features grid (library, optimizer, monitor, stats, benchmark).
4. Screenshots (library, optimizer, monitor overlay, stats).
5. Roadmap timeline.
6. Safety: local data, no telemetry, launcher not elevated, admin helper scope,
   unsigned-build note and antivirus false-positive explanation.
7. Download + requirements (Windows 10/11, WebView2).
8. FAQ.

## FAQ answers

- **Is it free?** Yes.
- **Does it send my data anywhere?** No. Everything is stored locally.
- **Why does antivirus warn me?** The build is unsigned and Redline optimizes
  system settings, which heuristics flag. Microsoft Defender scans it clean;
  the fix is code signing (roadmap 0.4).
- **Does it work on any PC?** Windows 10/11 x64. Boost steps that the hardware
  does not support are reported as skipped, never forced.
- **Can I play without boosting?** Yes - the details panel has "No boost", and
  every boost step can be turned off.

## Tone

Clean, confident, gamer-friendly. Short sentences. No hype words like
"revolutionary". Use dark visuals with the Redline red accent.

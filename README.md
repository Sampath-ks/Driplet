# Driplet

**A native Dynamic Island for Windows 10 & 11.**

Driplet adds a small, customizable island to the top edge of your screen. Rest your pointer on it and it expands into a hub for your media, files, system controls, widgets and games. It has a Rust core with a small web UI, it is light on resources, and everything stays on your PC.

## Why Driplet
- **Lightweight.** A Rust core with a small WebView2 UI, built for a low memory footprint and close to 0% CPU at idle.
- **Private by design.** No account, no telemetry, no ads. Clipboard, notifications and settings never leave your machine.
- **One island instead of many apps.** It replaces a pile of separate utilities.
- **Cleaner flows.** The same feature set as other island apps, with the rough parts of their UX reworked (see [Improved Flows](#improved-flows)).

## Features

### Interface & Customization
- **Placement:** top-center notch, floating island, or left/right screen edge
- **Tuning:** size, corner radius and hover-open delay
- **Themes:** Black, Graphite, Acrylic (Win 11), soft color themes, and a live glass effect that refracts and blurs what is behind it
- **Hover-only mode:** stays hidden until you hover, but still surfaces alerts (volume, calls, reminders)
- **Optional taskbar mode:** a bottom bar that replaces the Windows taskbar, with Start, pinned and running apps, tray icons, media, quick settings and the clock

### Media & Controls
- Universal now-playing for Spotify, YouTube, Apple Music and browser media: artwork, play/pause, skip, scrub
- Synced lyrics (LRCLIB)
- Replaces the Windows volume, brightness, battery and headset flyouts with top-center versions
- Quick settings: volume, brightness, Wi-Fi, Bluetooth, Night Light, Focus Assist, power mode
- Screenshot, snip and screen recording
- A global mic-mute hotkey that works across every app, plus a live call timer whenever any app uses the mic

### Productivity
- **File shelf:** drop files on the island, switch folders or apps, then drag them back out
- **Send to phone:** a QR code sends files to and from your phone over local Wi-Fi, with no phone app and no account
- **Phone remote:** use your phone as a trackpad, media remote and app launcher over local Wi-Fi
- **Clipboard history:** text, links, images and files in tabs, with pinning, stored locally
- **Widgets:** clock, world clock, weather, to-do, photos, device batteries, focus timer, PC stats; each can be pinned to the desktop
- **Reminders:** recurring, with snooze and done inside the island
- **Notifications:** Windows notifications mirrored into one local list
- **Web drawer:** pin websites to a dropdown drawer that also opens over games
- **AI agent monitor:** live status and "needs you" alerts for coding agents (Claude Code, Codex and others)

### Gaming & Streaming
- A game strip that shrinks into a slim FPS / CPU / GPU / RAM / temperature overlay in fullscreen, borderless and windowed games
- Reminders that still show over fullscreen games
- A movable Twitch and YouTube chat drawer, plus an OBS recording timer pill

## Improved Flows
<!-- TODO: list the flows Driplet changes compared to existing island apps -->
- ...

## Requirements
- Windows 10 (2004+) or Windows 11
- WebView2 Runtime (preinstalled on Windows 11)

## Tech Stack
- **Core:** Rust + [Tauri 2](https://tauri.app)
- **UI:** React 19 + TypeScript + Vite, state in Zustand
- **Glass:** [`liquid-glass`](https://github.com/alphamerics/liquid-glass) (MIT): D3D11 + Windows Graphics Capture, refraction and dual-Kawase blur
- **Windows APIs:** `windows` crate (GSMTC media sessions, Core Audio, shell state)

## Project Structure
```
src/                    React UI (runs inside the island window)
  island/               mode machine (compact / peek / expanded) and views
  features/<name>/      one folder per feature panel + registry.tsx
  state/                live store + backend event subscriptions
  lib/                  typed IPC (ipc.ts), shared types, helpers
  styles/               tokens, themes, island styles
src-tauri/              Rust core
  src/island/           host window, glass surface, hover tracking
  src/features/         one module per feature: service + commands
  src/bin/glass-broker.rs  the shared capture/blur process
docs/ARCHITECTURE.md    how the pieces fit together
```

## Development
Prerequisites: Node 20+, Rust stable (MSVC toolchain), Visual Studio Build Tools with "Desktop development with C++".

```powershell
npm install
npm run tauri dev      # runs the island with hot reload
npm run tauri build    # installer in src-tauri/target/release/bundle
```

## Roadmap
- [ ] Per-monitor islands
- [ ] Usage limits for AI agents
- [ ] Live video wallpapers
- [ ] Calendar in the island

## License
<!-- TODO: choose a license. Keep liquid-glass's MIT notice in any distribution. -->
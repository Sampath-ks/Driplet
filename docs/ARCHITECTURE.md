# Driplet architecture

## Processes and windows

```
driplet.exe ──────────────┐
  island window (Tauri)   │  transparent 720×480 canvas, always on top,
    WebView2: React UI    │  click-through except over the island
  glass surface window    │  D3D11 window stacked under the island
                          │
glass-broker.exe ─────────┘  one per session: captures the monitor with
                             Windows Graphics Capture, blurs it once, and
                             shares the result with every glass surface
```

The webview runs with `--force-device-scale-factor=1`, so CSS pixels are
physical pixels. Rust and React share the same coordinates with no DPI math.

## The island loop

1. **Hover.** `island/hover.rs` polls the cursor (30–60 Hz, ~0% CPU). When
   the pointer enters the island rect, it turns click-through off and emits
   `island://hover`. When the pointer leaves, it turns click-through back on.
2. **Mode.** `useIslandMode` turns hover and alerts into a mode:
   `compact` → `peek` (an alert, a few seconds) → `expanded` (hover after
   the open delay).
3. **Rect.** `geometry.ts` maps the mode to a rect. `Island.tsx` animates
   the DOM with a CSS transition and calls `island_set_rect` with the same
   duration and cubic-bezier.
4. **Glass.** Rust moves the hover hit-area to the new rect at once and calls
   `GlassSurface::set_shape_rect_px_eased`. The glass shape then glides on
   the same curve as the DOM. Each frame is one constant-buffer update, with
   no window resize.

## Backend → UI data flow

Each feature module in `src-tauri/src/features/` owns:

- a **service** (a background thread) that emits `<feature>://<event>`;
- **commands** (`#[tauri::command]`) for actions.

The frontend subscribes once in `state/useBackendSync.ts`, writes into the
Zustand store `state/live.ts`, and panels read from the store. All calls go
through `lib/ipc.ts`; payload types live in `lib/types.ts` and mirror the
Rust structs (serde `camelCase`).

| Event | Source | Payload |
|---|---|---|
| `island://hover` | island/hover.rs | `boolean` |
| `media://update` | features/media.rs | `NowPlaying \| null` |
| `audio://volume` | features/audio.rs | `VolumeState` |
| `mic://muted` | features/audio.rs | `boolean` |
| `mic://in-use` | features/mic_monitor.rs | `string[]` (apps) |
| `stats://update` | features/system_stats.rs | `Stats` |
| `game://fullscreen` | features/system_stats.rs | `boolean` |
| `clipboard://update` | features/clipboard.rs | `ClipItem[]` |
| `shelf://update` | lib.rs (drag-drop) | `ShelfItem[]` |
| `reminders://due` | features/reminders.rs | `Reminder` |
| `settings://changed` | lib.rs | `Settings` |

## Feature status

`features::CATALOG` (Rust) is the source of truth for what works. The UI
dims tabs whose backends are all `planned`. Update the catalog when a
feature lands.

## Adding a feature

1. `src-tauri/src/features/<name>.rs`: service `spawn(app)` + commands.
2. Register it in `features/mod.rs` (module + catalog entry) and `lib.rs`
   (spawn + `generate_handler!`).
3. Add the types to `src/lib/types.ts` and the wrappers to `src/lib/ipc.ts`.
4. Subscribe to its events in `state/useBackendSync.ts`.
5. `src/features/<name>/<Name>Panel.tsx` + one entry in `features/registry.tsx`.

## Storage

Everything is stored in `%APPDATA%\Driplet\` (`settings.json`,
`clipboard.json`, `reminders.json`). Nothing is sent off the machine. The
glass material is shared by every glass app and lives in
`%LOCALAPPDATA%\LiquidGlass\material.json`, which the broker owns.

## Shipping

`glass-broker.exe` must sit beside `driplet.exe`. In dev, Cargo builds both
into the same `target/` folder. For installers, add it to
`bundle.externalBin` (Tauri expects a target-triple suffix) or copy it in a
build step.

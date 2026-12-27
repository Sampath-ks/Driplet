# Driplet roadmap: system integration, interaction and motion

Audit of the codebase as of 2026-12-22, and the phases that turn the
integration brief into working features. Each phase ships on its own and is
verified before the next one starts. Function and reliability come before
visual polish.

## Audit

| Area | State today | Gap |
|---|---|---|
| Taskbar apps | `taskbar/apps.rs`: running windows grouped by AppUserModelID or exe; shell icons (`icons.rs`) | No pins at all (`TODO(taskbar): pinned apps`): closed apps vanish, Windows pins are never read |
| Taskbar menus | Glass menu window (`menu.rs`, `src/menu`): window commands, new window | No pin/unpin, no open-when-closed |
| Tray icon | `lib.rs::build_tray`: Settings, Taskbar mode, Glass Lab, Quit | Brief asks for three sections of working actions and toggles |
| Volume | `features/audio.rs`: get/set level and mute on the default endpoint | No change events (keyboard keys, other apps): the UI polls or goes stale |
| Brightness | none | WMI (internal panels) and DDC/CI (external monitors) |
| Audio output switching | none | Enumerating endpoints is documented; *setting* the default endpoint has no documented API |
| Power mode | none | `PowerGetEffectiveOverlayScheme` / `PowerSetActiveOverlayScheme` (powrprof) |
| OBS | none | obs-websocket v5 on localhost:4455 (may need a password) |
| Focus timer | none | |
| Icons | emoji glyphs in island panels | One SVG icon set with state-driven geometry |
| Motion | `lib/spring.ts` springs drive the dock and island shape | No shared tokens for the rest of the UI |
| Island size | expanded 400 × 168, radius 44 (settings) | Brief: 440–500 × 200–260, radius 45–60, per-widget height |
| Settings | General, Glass, Water, Taskbar, Island, Performance | Brief adds Widgets, Motion, Notifications, Audio and Display, Advanced, About (done in phase 5) |

## Pins: how Windows stores them, and what Driplet reads

* `%APPDATA%\Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar\*.lnk`:
  one shortcut per pinned desktop app (target, arguments, icon, AppUserModelID).
* `HKCU\...\Explorer\Taskband\Favorites`: an undocumented binary list that
  holds the pin **order** and the pins that have **no shortcut** (Store apps,
  listed by AppUserModelID).

Driplet only reads both, never writes them. The import takes the
shortcuts and the Store-app ids in the order they appear in `Favorites`,
copies each shortcut into `%APPDATA%\Driplet\pins\` (so unpinning in Windows
later does not break Driplet's pin), and keeps its own list in
`%APPDATA%\Driplet\pins.json`. When the binary list cannot be read, the
shortcuts are still imported in folder order: nothing is dropped silently.

A pin is matched to running windows by AppUserModelID first, then by
executable path when the window carries no id of its own.

## Phases

1. **Taskbar pins and app interactions** (brief §8, §9, §10 functions):
   pin store, Windows import, pin/unpin from menus, open closed pins,
   drag to reorder, add by file picker, unavailable apps shown as such,
   no duplicate icons for a pinned app that is running.
   **Tray menu** with the sections of §1, listing only actions that work today;
   the rest join as their phase lands.
2. **System integrations** (§5, §6, §7 data): volume change events, brightness
   (WMI + DDC/CI, unsupported state), power modes, audio endpoints, OBS
   connection and recording state, focus timer. Each one is added to the tray menu
   when it works.
   *Status: built.* `features/audio_devices.rs` (endpoint volume and device
   callbacks, output list, default output through the undocumented
   `IPolicyConfig`, approved by the owner), `brightness.rs` (WMI for internal
   panels, DDC/CI for external monitors, an unsupported state otherwise),
   `power.rs`, `focus.rs` and `obs.rs` (obs-websocket v5, password kept with
   DPAPI). The tray menu has Focus timer, Audio output, Power mode and OBS
   submenus, and the island's Controls panel drives them all. Checked on this
   PC: real readings, brightness changed and restored through the panel, focus
   timer started and stopped. Not checked yet: switching between two outputs
   (only one is connected here), OBS with OBS running, the tray submenus on screen.
3. **Icon system and motion tokens** (§3, §4, §7 visuals): one SVG icon set
   (speaker waves, sun rays, Wi-Fi arcs, battery fill, play/pause morph),
   shared spring presets, toggles and sliders.
   *Status: built.* `src/lib/icons.tsx` is the one icon set (no emoji left in
   the UI); speaker waves, sun rays, mute slash, focus ring, record dot and
   play/pause morph follow state through `styles/icons.css`. Motion tokens
   (`--ease-*`, `--dur-*` in `tokens.css`) and named springs (`lib/motion.ts`)
   replace the scattered literals. Settings > Animations off now stops all
   CSS motion and the island morph, not only the dock. Pending: Wi-Fi arcs
   and battery fill (they need the Wi-Fi/battery backends).
4. **Island sizing** (§2): larger expanded island, per-widget heights,
   DPI-aware limits, one morphing surface.
   *Status: built.* Island sizes are logical pixels now: `island/geometry.ts`
   multiplies them by the monitor scale (sent by `island_info`), the content
   is zoomed to match, and the canvas (`island/geometry.rs`) grows with the
   scale (720 x 480 at 125 %, as before). New defaults inside the brief's
   ranges: line 136 x 4, pill 240 x 38, expanded 470 x 224, radius 52; the
   settings sliders and `LIMITS` keep every value inside those ranges. Each
   tab declares a size (compact -20 px, regular, tall +30 px) and the one
   surface morphs to it. Settings saved at the old defaults migrate once
   (`settings::migrate`, layout 1); customised values are kept.
5. **Settings expansion** (§11), done: twelve sections. General, Appearance
   (theme swatches, light/dark, notch or floating), Liquid Glass, Taskbar
   (now with the water deformation), Dynamic Island, Widgets (clipboard
   history length, OBS), Motion (a preview driven by the real springs),
   Notifications, Audio and Display (volume, mics, output device,
   brightness, power mode), Performance, Advanced (diagnostic report, data
   folder, restart, factory reset) and About (`about.rs`: version, Windows
   build, WebView2). Theme and placement apply live: the island switches its
   glass and moves without a restart. The clipboard reads its history limit
   on every copy. Each section with settings has its own reset. Lyrics and
   the game strip have no implementation yet, so they have no toggles.
6. **Performance pass** (§12): measured CPU, GPU, memory and frame timing,
   idle and active, on charger and on battery, before/after.

## Regression checklist (§13)

Run after every phase: transparent glass with no dark frame (window style
`0x94000000`), no duplicate cursor, wave only on the bar, wave settles after
exit, smart auto-hide and bottom-edge reveal, thin island line over apps,
screenshot hand-off (`[screenshot] N/N Driplet windows made capturable`),
quality tier switches on AC/battery.

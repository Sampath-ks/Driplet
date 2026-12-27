// Typed wrappers over Tauri commands. Every backend call goes through here.

import { invoke } from "@tauri-apps/api/core";
import type {
  AppGroup,
  AudioOutput,
  BrightnessState,
  FocusState,
  ObsStatus,
  PowerModeId,
  PowerModeState,
  ClipItem,
  FeatureInfo,
  GlassMaterial,
  GlassQualityStatus,
  IslandInfo,
  IslandRect,
  Pin,
  RectTransition,
  Reminder,
  Repeat,
  Settings,
  ShelfItem,
  TaskbarInfo,
  VolumeState,
} from "./types";

export type WindowCommand = "restore" | "minimize" | "maximize" | "close";
export type ShellAction = "start" | "power-menu" | "quick-settings" | "notifications" | "language" | "tray-settings";
export type MenuKind = "shell" | "island" | "app";
export type SettingsSection =
  | "general"
  | "appearance"
  | "glass"
  | "taskbar"
  | "island"
  | "widgets"
  | "motion"
  | "notifications"
  | "audio"
  | "performance"
  | "advanced"
  | "about"
  /** Old id for the water settings, which now live under Taskbar. */
  | "water";
export type AboutInfo = { version: string; windows: string; webview: string; dataDir: string };

export const ipc = {
  settings: {
    get: () => invoke<Settings>("settings_get"),
    set: (settings: Settings) => invoke<void>("settings_set", { settings }),
    defaults: () => invoke<Settings>("settings_defaults"),
  },
  features: () => invoke<FeatureInfo[]>("features_catalog"),

  island: {
    info: () => invoke<IslandInfo>("island_info"),
    setRect: (rect: IslandRect, transition?: RectTransition) =>
      invoke<void>("island_set_rect", { rect, transition }),
    reposition: () => invoke<void>("island_reposition"),
    setGlass: (enabled: boolean) => invoke<void>("island_set_glass", { enabled }),
    /** True on the desktop, false while an app window is in front. */
    desktop: () => invoke<boolean>("island_desktop"),
  },

  taskbar: {
    info: () => invoke<TaskbarInfo>("taskbar_info"),
    /** `hit`: the capsule on screen this frame, used for hover hit-testing. */
    setShape: (balls: number[][], tension: number, hit?: IslandRect) =>
      invoke<void>("taskbar_set_shape", { balls, tension, hit: hit ?? null }),
    setHitRect: (rect: IslandRect) => invoke<void>("taskbar_set_hit_rect", { rect }),
    setEnabled: (enabled: boolean) => invoke<void>("taskbar_set_enabled", { enabled }),
    apps: () => invoke<AppGroup[]>("taskbar_apps"),
    /** Pins in order (with their windows when running), then unpinned running apps. */
    items: () => invoke<AppGroup[]>("taskbar_items"),
    activate: (hwnd: number) => invoke<void>("taskbar_activate", { hwnd }),
    launch: (id: string, exe: string) => invoke<void>("taskbar_launch", { id, exe }),
    windowCommand: (hwnd: number, command: WindowCommand) =>
      invoke<void>("taskbar_window_command", { hwnd, command }),
  },

  /** Driplet's pinned apps (src-tauri/src/taskbar/pins.rs). Changes emit `pins://changed`. */
  pins: {
    list: () => invoke<Pin[]>("pins_list"),
    pin: (request: { name: string; aumid: string | null; exe: string | null; at?: number }) =>
      invoke<void>("pins_pin", { request: { at: null, ...request } }),
    unpin: (id: string) => invoke<void>("pins_unpin", { id }),
    reorder: (ids: string[]) => invoke<void>("pins_reorder", { ids }),
    importWindows: () => invoke<number>("pins_import"),
    restoreWindows: () => invoke<number>("pins_restore_windows"),
    launch: (id: string) => invoke<void>("pins_launch", { id }),
    addFile: () => invoke<string | null>("pins_add_file"),
  },

  /** Native shell surfaces (Start, Quick Settings, Notification Center…). */
  shell: {
    action: (action: ShellAction) => invoke<void>("shell_action", { action }),
    /** True while Start, search or another shell flyout is in front. */
    overlay: () => invoke<boolean>("shell_overlay"),
    /** The real hidden-icons flyout, centred on `x` above `top` (physical screen px). */
    trayOverflow: (x: number, top: number) => invoke<void>("shell_tray_overflow", { x, top }),
  },

  menu: {
    open: (x: number, y: number, width: number, height: number, kind: MenuKind, target?: string) =>
      invoke<void>("menu_open", { x, y, width, height, kind, target: target ?? null }),
    close: () => invoke<void>("menu_close"),
  },

  app: {
    openSettings: (section?: SettingsSection) =>
      invoke<void>("settings_open", { section: section ?? null }),
    closeSettingsLens: () => invoke<void>("settings_close_lens"),
    restart: () => invoke<void>("app_restart"),
    exit: () => invoke<void>("app_exit"),
    about: () => invoke<AboutInfo>("about_info"),
    openDataFolder: () => invoke<void>("open_data_folder"),
    /** Writes the diagnostic report, reveals it, and returns its path. */
    saveDiagnostics: () => invoke<string>("diagnostics_save"),
  },

  glassLab: {
    open: () => invoke<void>("glasslab_open"),
    resetLens: () => invoke<void>("glasslab_reset_lens"),
    getMaterial: () => invoke<GlassMaterial>("glass_material_get"),
    setMaterial: (material: GlassMaterial) => invoke<void>("glass_material_set", { material }),
    resetMaterial: () => invoke<GlassMaterial>("glass_material_reset"),
    dripletMaterial: () => invoke<GlassMaterial>("glass_material_driplet"),
    qualityStatus: () => invoke<GlassQualityStatus>("glass_quality_status"),
  },

  media: {
    control: (action: "toggle-play" | "next" | "previous") =>
      invoke<void>("media_control", { action }),
    seek: (positionMs: number) => invoke<void>("media_seek", { positionMs }),
  },

  audio: {
    getVolume: () => invoke<VolumeState>("audio_get_volume"),
    setVolume: (level: number) => invoke<void>("audio_set_volume", { level }),
    setMuted: (muted: boolean) => invoke<void>("audio_set_muted", { muted }),
    getMicMuted: () => invoke<boolean>("mic_get_muted"),
    setMicMuted: (muted: boolean) => invoke<void>("mic_set_muted", { muted }),
    /** Active output devices; changes emit `audio://outputs`. */
    outputs: () => invoke<AudioOutput[]>("audio_outputs"),
    setOutput: (id: string) => invoke<void>("audio_set_output", { id }),
  },

  /** Changes made anywhere emit `display://brightness`. */
  brightness: {
    get: () => invoke<BrightnessState>("brightness_get"),
    set: (level: number) => invoke<BrightnessState>("brightness_set", { level }),
  },

  power: {
    get: () => invoke<PowerModeState>("power_mode_get"),
    set: (mode: PowerModeId) => invoke<PowerModeState>("power_mode_set", { mode }),
  },

  /** Every change emits `focus://state`; the end emits `focus://done`. */
  focus: {
    get: () => invoke<FocusState>("focus_get"),
    start: (minutes: number) => invoke<FocusState>("focus_start", { minutes }),
    toggle: () => invoke<FocusState>("focus_toggle"),
    stop: () => invoke<FocusState>("focus_stop"),
  },

  /** OBS Studio over obs-websocket v5 (localhost). Changes emit `obs://status`. */
  obs: {
    status: () => invoke<ObsStatus>("obs_status"),
    toggleRecord: () => invoke<void>("obs_toggle_record"),
    /** An empty password forgets the saved one. */
    setPassword: (password: string) => invoke<void>("obs_set_password", { password }),
    hasPassword: () => invoke<boolean>("obs_has_password"),
  },

  clipboard: {
    list: () => invoke<ClipItem[]>("clipboard_list"),
    pin: (id: string, pinned: boolean) => invoke<ClipItem[]>("clipboard_pin", { id, pinned }),
    remove: (id: string) => invoke<ClipItem[]>("clipboard_delete", { id }),
    copy: (id: string) => invoke<void>("clipboard_copy", { id }),
  },

  shelf: {
    list: () => invoke<ShelfItem[]>("shelf_list"),
    remove: (path: string) => invoke<ShelfItem[]>("shelf_remove", { path }),
    clear: () => invoke<void>("shelf_clear"),
  },

  reminders: {
    list: () => invoke<Reminder[]>("reminders_list"),
    add: (text: string, dueAt: number, repeat: Repeat) =>
      invoke<Reminder[]>("reminders_add", { text, dueAt, repeat }),
    snooze: (id: string, minutes: number) =>
      invoke<Reminder[]>("reminders_snooze", { id, minutes }),
    done: (id: string) => invoke<Reminder[]>("reminders_done", { id }),
    remove: (id: string) => invoke<Reminder[]>("reminders_delete", { id }),
  },
};

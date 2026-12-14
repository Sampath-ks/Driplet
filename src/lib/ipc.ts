// Typed wrappers over Tauri commands. Every backend call goes through here.

import { invoke } from "@tauri-apps/api/core";
import type {
  AppGroup,
  ClipItem,
  FeatureInfo,
  IslandInfo,
  IslandRect,
  RectTransition,
  Reminder,
  Repeat,
  Settings,
  ShelfItem,
  TaskbarInfo,
  VolumeState,
} from "./types";

export const ipc = {
  settings: {
    get: () => invoke<Settings>("settings_get"),
    set: (settings: Settings) => invoke<void>("settings_set", { settings }),
  },
  features: () => invoke<FeatureInfo[]>("features_catalog"),

  island: {
    info: () => invoke<IslandInfo>("island_info"),
    setRect: (rect: IslandRect, transition?: RectTransition) =>
      invoke<void>("island_set_rect", { rect, transition }),
    reposition: () => invoke<void>("island_reposition"),
    setGlass: (enabled: boolean) => invoke<void>("island_set_glass", { enabled }),
  },

  taskbar: {
    info: () => invoke<TaskbarInfo>("taskbar_info"),
    setShape: (balls: number[][], tension: number) =>
      invoke<void>("taskbar_set_shape", { balls, tension }),
    setHitRect: (rect: IslandRect) => invoke<void>("taskbar_set_hit_rect", { rect }),
    setEnabled: (enabled: boolean) => invoke<void>("taskbar_set_enabled", { enabled }),
    apps: () => invoke<AppGroup[]>("taskbar_apps"),
    activate: (hwnd: number) => invoke<void>("taskbar_activate", { hwnd }),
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

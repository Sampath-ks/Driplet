// Mirrors of the Rust payloads (serde camelCase). Keep in sync with src-tauri.

export type Placement = "notch" | "island" | "left" | "right";
export type Theme = "liquid-glass" | "black" | "graphite" | "acrylic" | "soft";

export interface Settings {
  placement: Placement;
  theme: Theme;
  compactWidth: number;
  compactHeight: number;
  cornerRadius: number;
  hoverOpenDelayMs: number;
  hoverOnly: boolean;
  replaceSystemFlyouts: boolean;
  micMuteHotkey: string;
  lyricsEnabled: boolean;
  clipboardHistoryLimit: number;
  gameStripEnabled: boolean;
  launchAtLogin: boolean;
  taskbarMode: boolean;
}

export interface IslandRect {
  x: number;
  y: number;
  width: number;
  height: number;
  radius: number;
}

export interface RectTransition {
  durationMs: number;
  easing: [number, number, number, number];
}

export interface IslandInfo {
  canvasWidth: number;
  canvasHeight: number;
  glass: boolean;
}

export interface NowPlaying {
  appId: string;
  title: string;
  artist: string;
  album: string;
  playing: boolean;
  positionMs: number;
  durationMs: number;
  artwork: string | null;
}

export interface VolumeState {
  level: number;
  muted: boolean;
}

export interface Stats {
  cpuPercent: number;
  ramUsedMb: number;
  ramTotalMb: number;
  gpuPercent: number | null;
  cpuTempC: number | null;
  gpuTempC: number | null;
  fps: number | null;
}

export type ClipKind = "text" | "link" | "image" | "files";
export interface ClipItem {
  id: string;
  kind: ClipKind;
  text: string;
  pinned: boolean;
  copiedAt: number;
}

export interface ShelfItem {
  path: string;
  name: string;
  sizeBytes: number;
  isDir: boolean;
}

export type Repeat = "never" | "daily" | "weekdays" | "weekly";
export interface Reminder {
  id: string;
  text: string;
  dueAt: number;
  repeat: Repeat;
  fired: boolean;
}

export type FeatureStatus = "ready" | "partial" | "planned";
export interface FeatureInfo {
  id: string;
  status: FeatureStatus;
  note: string;
}

export interface TaskbarInfo {
  canvasWidth: number;
  canvasHeight: number;
  glass: boolean;
}

export interface AppGroup {
  /** AppUserModelID when the window has one, else the exe path. */
  id: string;
  exe: string;
  name: string;
  /** PNG data URL from the shell, when available. */
  icon: string | null;
  title: string;
  windows: number[];
}

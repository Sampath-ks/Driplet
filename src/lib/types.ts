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
  glassQuality: GlassQualityChoice;
  lineWidth: number;
  lineThickness: number;
  expandedWidth: number;
  expandedHeight: number;
  expandedRadius: number;
  // General
  islandEnabled: boolean;
  animationsEnabled: boolean;
  appearance: Appearance;
  screenshotVisible: boolean;
  // Water
  waterEnabled: boolean;
  /** Largest outward swell of the glass, logical px (2–4 recommended). */
  waterMaxDisplacement: number;
  waterRadius: number;
  waterPeriod: number;
  waterDamping: number;
  /** 0 = corners swell freely, 1 = corners hold still. */
  waterCornerSensitivity: number;
  // Taskbar
  taskbarVisibility: TaskbarVisibility;
  taskbarHideDelayMs: number;
  taskbarRevealMs: number;
  taskbarIconSize: number;
  taskbarBottomMargin: number;
  taskbarShowTray: boolean;
  taskbarShowMedia: boolean;
  taskbarShowClock: boolean;
  taskbarShowIndicators: boolean;
  // Island
  islandAppAware: boolean;
  /** Island and taskbar step aside over fullscreen apps and games. */
  hideInFullscreen: boolean;
  // Performance
  showDiagnostics: boolean;
}

export type Appearance = "system" | "light" | "dark";
export type TaskbarVisibility = "smart" | "always" | "auto-hide";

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
  /** Empty for a pinned app that is closed. */
  windows: number[];
  aumid: string | null;
  /** Set when the app is pinned: it stays on the bar while closed. */
  pinId: string | null;
  /** False for a pinned app that is no longer installed. */
  available: boolean;
}

export interface Pin {
  id: string;
  name: string;
  aumid: string | null;
  exe: string | null;
  shortcut: string | null;
}

/** The shared liquid-glass material (`%LOCALAPPDATA%\LiquidGlass\material.json`). */
export type GlassQuality = "auto" | "high" | "balanced" | "efficiency";
export interface GlassMaterial {
  quality: GlassQuality;
  refractionStrength: number;
  blurRadius: number;
  blurSamples: number;
  tintStrength: number;
  tintColor: [number, number, number];
  vibrancy: number;
  vibrancySaturation: number;
  edgeBand: number;
  chromaticOffset: number;
  chromaticBlend: number;
  outlineStrength: number;
  outlineThickness: number;
  outlineAngle: number;
  outlineMirror: number;
  outlineFade: number;
  borderThickness: number;
  borderOpacity: number;
  rimShadow: number;
  turbulenceStrength: number;
  turbulenceScale: number;
  wobble: number;
}

/** The user's glass quality choice (Auto is resolved against power state). */
export type GlassQualityChoice = "auto" | "high" | "battery-saver";
export interface GlassQualityStatus {
  power: { onCharger: boolean; batterySaver: boolean; batteryPercent: number | null };
  choice: GlassQualityChoice;
  /** The engine tier in use. */
  applied: GlassQuality;
}
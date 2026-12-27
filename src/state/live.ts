// Live data pushed by the backend. One store, filled by useBackendSync().

import { create } from "zustand";
import type {
  AudioOutput,
  BrightnessState,
  ClipItem,
  FocusState,
  ObsStatus,
  PowerModeState,
  FeatureInfo,
  NowPlaying,
  Reminder,
  Settings,
  ShelfItem,
  Stats,
  VolumeState,
} from "@/lib/types";
import type { Canvas } from "@/island/geometry";

/** A short-lived message the island "peeks" open to show. */
export type Alert =
  | { kind: "volume"; level: number; muted: boolean }
  | { kind: "brightness"; level: number }
  | { kind: "focus-done" }
  | { kind: "mic"; muted: boolean }
  | { kind: "reminder"; reminder: Reminder }
  | { kind: "shelf"; count: number };

interface LiveState {
  settings: Settings | null;
  features: FeatureInfo[];
  glass: boolean;
  media: NowPlaying | null;
  volume: VolumeState | null;
  micMuted: boolean;
  outputs: AudioOutput[];
  brightness: BrightnessState | null;
  power: PowerModeState | null;
  focus: FocusState | null;
  obs: ObsStatus | null;
  /** Apps holding a microphone right now (drives the call timer). */
  micUsers: string[];
  callStartedAt: number | null;
  stats: Stats | null;
  fullscreen: boolean;
  /** The desktop is in front (no app window): full island, else the line. */
  desktop: boolean;
  /** Start, search or another shell flyout is in front. */
  shellOverlay: boolean;
  /** Driplet's glass context menu is open. */
  menuOpen: boolean;
  clipboard: ClipItem[];
  shelf: ShelfItem[];
  reminders: Reminder[];
  alert: Alert | null;
  /** A tab the tray asked the island to open on ("island://open"). */
  openTab: string | null;
  /** The island canvas and the monitor scale (island_info). */
  canvas: Canvas;
  /** The expanded island's current tab (its height depends on it). */
  activeTab: string | null;
  set: (patch: Partial<LiveState>) => void;
  showAlert: (alert: Alert) => void;
  clearAlert: () => void;
}

export const useLive = create<LiveState>((set) => ({
  settings: null,
  features: [],
  glass: false,
  media: null,
  volume: null,
  micMuted: false,
  outputs: [],
  brightness: null,
  power: null,
  focus: null,
  obs: null,
  micUsers: [],
  callStartedAt: null,
  stats: null,
  fullscreen: false,
  desktop: true,
  shellOverlay: false,
  menuOpen: false,
  clipboard: [],
  shelf: [],
  reminders: [],
  alert: null,
  openTab: null,
  // Until island_info answers: the 125 % canvas the backend starts with.
  canvas: { width: 720, height: 480, scale: 1.25 },
  activeTab: null,
  set: (patch) => set(patch),
  showAlert: (alert) => set({ alert }),
  clearAlert: () => set({ alert: null }),
}));

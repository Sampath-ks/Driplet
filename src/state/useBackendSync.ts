// Loads initial state and subscribes to every backend event, once.

import { useEffect } from "react";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { ipc } from "@/lib/ipc";
import type {
  AudioOutput,
  IslandInfo,
  BrightnessState,
  ClipItem,
  FocusState,
  ObsStatus,
  PowerModeState,
  NowPlaying,
  Reminder,
  Settings,
  ShelfItem,
  Stats,
  VolumeState,
} from "@/lib/types";
import { useLive } from "./live";

export function useBackendSync() {
  useEffect(() => {
    const { set, showAlert } = useLive.getState();
    const subscriptions: Promise<UnlistenFn>[] = [];
    const on = <T,>(event: string, handler: (payload: T) => void) =>
      subscriptions.push(listen<T>(event, (e) => handler(e.payload)));

    // Initial snapshot. Failures leave defaults in place; the island still runs.
    ipc.settings.get().then((settings) => set({ settings })).catch(console.error);
    ipc.features().then((features) => set({ features })).catch(console.error);
    const applyInfo = (info: IslandInfo) =>
      set({ glass: info.glass, canvas: { width: info.canvasWidth, height: info.canvasHeight, scale: info.scale } });
    ipc.island.info().then(applyInfo).catch(console.error);
    on<IslandInfo>("island://info", applyInfo);
    ipc.island.desktop().then((desktop) => set({ desktop })).catch(console.error);
    ipc.audio.getVolume().then((volume) => set({ volume })).catch(console.error);
    ipc.audio.getMicMuted().then((micMuted) => set({ micMuted })).catch(console.error);
    ipc.clipboard.list().then((clipboard) => set({ clipboard })).catch(console.error);
    ipc.shelf.list().then((shelf) => set({ shelf })).catch(console.error);
    ipc.reminders.list().then((reminders) => set({ reminders })).catch(console.error);
    ipc.audio.outputs().then((outputs) => set({ outputs })).catch(console.error);
    ipc.brightness.get().then((brightness) => set({ brightness })).catch(console.error);
    ipc.power.get().then((power) => set({ power })).catch(console.error);
    ipc.focus.get().then((focus) => set({ focus })).catch(console.error);
    ipc.obs.status().then((obs) => set({ obs })).catch(console.error);

    on<Settings>("settings://changed", (settings) => set({ settings }));
    ipc.shell.overlay().then((shellOverlay) => set({ shellOverlay })).catch(console.error);
    on<NowPlaying | null>("media://update", (media) => {
      // Artwork is only sent when the track changes; keep the last one.
      const prev = useLive.getState().media;
      if (media && !media.artwork && prev?.title === media.title) {
        media = { ...media, artwork: prev.artwork };
      }
      set({ media });
    });
    // A real change (keys, mixer, Driplet): peek if the user wants that.
    on<VolumeState>("audio://volume", (volume) => {
      const prev = useLive.getState().volume;
      set({ volume });
      const changed = !prev || Math.abs(prev.level - volume.level) > 0.004 || prev.muted !== volume.muted;
      if (changed && (useLive.getState().settings?.islandVolumePopup ?? true)) {
        showAlert({ kind: "volume", level: volume.level, muted: volume.muted });
      }
    });
    // The default output switched: new numbers, nothing the user did here.
    on<VolumeState>("audio://volume-sync", (volume) => set({ volume }));
    on<AudioOutput[]>("audio://outputs", (outputs) => set({ outputs }));
    on<BrightnessState>("display://brightness", (brightness) => {
      const prev = useLive.getState().brightness;
      set({ brightness });
      const changed = !prev || Math.abs(prev.level - brightness.level) > 0.004;
      if (changed && brightness.supported && (useLive.getState().settings?.islandBrightnessPopup ?? true)) {
        showAlert({ kind: "brightness", level: brightness.level });
      }
    });
    on<PowerModeState>("power://mode", (power) => set({ power }));
    on<FocusState>("focus://state", (focus) => set({ focus }));
    on<FocusState>("focus://done", (focus) => {
      set({ focus });
      showAlert({ kind: "focus-done" });
    });
    on<ObsStatus>("obs://status", (obs) => set({ obs }));
    on<boolean>("mic://muted", (micMuted) => {
      set({ micMuted });
      showAlert({ kind: "mic", muted: micMuted });
    });
    on<string[]>("mic://in-use", (micUsers) => {
      const { callStartedAt } = useLive.getState();
      set({
        micUsers,
        callStartedAt: micUsers.length === 0 ? null : (callStartedAt ?? Date.now()),
      });
    });
    on<Stats>("stats://update", (stats) => set({ stats }));
    on<string>("island://open", (openTab) => set({ openTab }));
    on<boolean>("game://fullscreen", (fullscreen) => set({ fullscreen }));
    on<boolean>("island://desktop", (desktop) => set({ desktop }));
    on<boolean>("shell://overlay", (shellOverlay) => set({ shellOverlay }));
    on<boolean>("menu://open", () => set({ menuOpen: true }));
    on<boolean>("menu://closed", () => set({ menuOpen: false }));
    on<ClipItem[]>("clipboard://update", (clipboard) => set({ clipboard }));
    on<ShelfItem[]>("shelf://update", (shelf) => {
      set({ shelf });
      showAlert({ kind: "shelf", count: shelf.length });
    });
    on<Reminder>("reminders://due", (reminder) => {
      showAlert({ kind: "reminder", reminder });
      ipc.reminders.list().then((reminders) => set({ reminders }));
    });

    return () => {
      subscriptions.forEach((p) => p.then((unlisten) => unlisten()));
    };
  }, []);
}

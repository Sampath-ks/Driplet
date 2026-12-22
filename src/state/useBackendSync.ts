// Loads initial state and subscribes to every backend event, once.

import { useEffect } from "react";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { ipc } from "@/lib/ipc";
import type {
  ClipItem,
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
    ipc.island.info().then((info) => set({ glass: info.glass })).catch(console.error);
    ipc.island.desktop().then((desktop) => set({ desktop })).catch(console.error);
    ipc.audio.getVolume().then((volume) => set({ volume })).catch(console.error);
    ipc.audio.getMicMuted().then((micMuted) => set({ micMuted })).catch(console.error);
    ipc.clipboard.list().then((clipboard) => set({ clipboard })).catch(console.error);
    ipc.shelf.list().then((shelf) => set({ shelf })).catch(console.error);
    ipc.reminders.list().then((reminders) => set({ reminders })).catch(console.error);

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
    on<VolumeState>("audio://volume", (volume) => {
      set({ volume });
      showAlert({ kind: "volume", level: volume.level, muted: volume.muted });
    });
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

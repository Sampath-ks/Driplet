// The island's mode machine:
//   hover (after the open delay)  -> expanded
//   alert while not expanded      -> peek for a few seconds
//   pointer leaves (after grace)  -> compact on the desktop,
//                                    line while an app is in front

import { useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { useLive } from "@/state/live";
import type { IslandMode } from "./geometry";

const LEAVE_GRACE_MS = 280;
const PEEK_MS = 2600;
/** An island opened from the tray closes on its own if never hovered. */
const TRAY_OPEN_MS = 8000;

export function useIslandMode(): IslandMode {
  const [hovering, setHovering] = useState(false);
  const [open, setOpen] = useState(false);
  const alert = useLive((s) => s.alert);
  const clearAlert = useLive((s) => s.clearAlert);
  const desktop = useLive((s) => s.desktop);
  const appAware = useLive((s) => s.settings?.islandAppAware ?? true);
  // While Driplet's context menu is open the island holds its shape.
  const menuOpen = useLive((s) => s.menuOpen);
  const delay = useLive((s) => s.settings?.hoverOpenDelayMs ?? 120);
  const timer = useRef<number | undefined>(undefined);
  const openTab = useLive((s) => s.openTab);
  const set = useLive((s) => s.set);
  const visited = useRef(false);

  // Opened from the tray: stay open until the pointer has been in and left,
  // or for a few seconds if it never comes.
  useEffect(() => {
    if (!openTab) return;
    visited.current = false;
    const t = window.setTimeout(() => {
      if (!visited.current) set({ openTab: null });
    }, TRAY_OPEN_MS);
    return () => window.clearTimeout(t);
  }, [openTab, set]);
  useEffect(() => {
    if (!openTab) return;
    if (hovering) visited.current = true;
    else if (visited.current) set({ openTab: null });
  }, [hovering, openTab, set]);

  useEffect(() => {
    const unlisten = listen<boolean>("island://hover", (e) => setHovering(e.payload));
    return () => {
      unlisten.then((f) => f());
    };
  }, []);

  useEffect(() => {
    window.clearTimeout(timer.current);
    if (menuOpen && !hovering) return;
    timer.current = window.setTimeout(
      () => setOpen(hovering),
      hovering ? delay : LEAVE_GRACE_MS,
    );
    return () => window.clearTimeout(timer.current);
  }, [hovering, delay, menuOpen]);

  // Alerts auto-dismiss. A due reminder stays until answered.
  useEffect(() => {
    if (!alert || alert.kind === "reminder") return;
    const t = window.setTimeout(clearAlert, PEEK_MS);
    return () => window.clearTimeout(t);
  }, [alert, clearAlert]);

  if (open || openTab) return "expanded";
  if (alert) return "peek";
  // With an app in front the idle island shrinks to a thin line; hovering
  // it still opens the full island above.
  return desktop || !appAware ? "compact" : "line";
}

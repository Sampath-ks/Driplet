// Smart auto-hide: decides whether the bar should be on screen.
//
// States (reported to Settings → Performance → Diagnostics):
//   DESKTOP_VISIBLE     the desktop is in front (Smart mode): bar shown
//   APPLICATION_HIDDEN  an app is in front: bar fully below the edge
//   REVEALING           pointer hit the bottom strip: sliding up
//   APPLICATION_VISIBLE revealed over an app, pointer on the bar
//   HIDING              pointer left (after the hide delay): sliding down
//   INTERACTION_LOCKED  a menu, Start or a shell flyout is open: held shown
//
// Showing is immediate; hiding waits for the configured delay, so brief
// focus flickers (alt-tab, a closing dialog) never make the bar bounce.
// A fullscreen app hides it at once and disables the reveal strip, as the
// Windows taskbar does over fullscreen video.

import { useEffect, useRef, useState } from "react";
import type { TaskbarVisibility } from "@/lib/types";

export type VisibilityState =
  | "DESKTOP_VISIBLE"
  | "APPLICATION_HIDDEN"
  | "REVEALING"
  | "APPLICATION_VISIBLE"
  | "HIDING"
  | "INTERACTION_LOCKED";

export interface VisibilityInputs {
  mode: TaskbarVisibility;
  desktop: boolean;
  fullscreen: boolean;
  /** Driplet menu, Start, search or a shell flyout is open. */
  locked: boolean;
  /** Pointer on the strip (hidden) or on the bar region (shown). */
  pointerInside: boolean;
  hideDelayMs: number;
}

/** Whether the bar wants to be shown right now, before the hide delay. */
function wanted(i: VisibilityInputs): boolean {
  if (i.locked) return true;
  if (i.fullscreen) return false;
  if (i.pointerInside) return true;
  switch (i.mode) {
    case "always":
      return true;
    case "smart":
      return i.desktop;
    case "auto-hide":
      return false;
  }
}

/** Returns `hidden`: the target the slide spring should go to. */
export function useTaskbarVisibility(inputs: VisibilityInputs): boolean {
  const want = wanted(inputs);
  const [hidden, setHidden] = useState(!want);
  const timer = useRef(0);

  useEffect(() => {
    window.clearTimeout(timer.current);
    if (want) {
      setHidden(false);
      return;
    }
    const delay = inputs.fullscreen ? 0 : Math.max(0, inputs.hideDelayMs);
    timer.current = window.setTimeout(() => setHidden(true), delay);
    return () => window.clearTimeout(timer.current);
  }, [want, inputs.fullscreen, inputs.hideDelayMs]);

  return hidden;
}

/** The state-machine label for diagnostics. */
export function visibilityState(
  inputs: VisibilityInputs,
  hidden: boolean,
  settled: boolean,
): VisibilityState {
  if (!hidden && inputs.locked) return "INTERACTION_LOCKED";
  if (!hidden) {
    if (inputs.mode === "smart" && inputs.desktop && !inputs.fullscreen) return "DESKTOP_VISIBLE";
    return settled ? "APPLICATION_VISIBLE" : "REVEALING";
  }
  return settled ? "APPLICATION_HIDDEN" : "HIDING";
}

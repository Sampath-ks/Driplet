// Springs behind the taskbar's motion, in one animation loop:
//   entrance  the bar rises from below the screen edge with a small overshoot
//   slide     smart auto-hide: the bar slides fully below the edge and back
//             (near-critical, reversible mid-flight, no overshoot)
//   magnify   how strongly icons swell around the pointer (0 … 1)
//   bump      the water swell on the top edge: a few px at most, follows the
//             pointer along the bar and melts away after it leaves
// The loop sleeps when every spring is at rest.
//
// Deformation lifecycle (hover state is kept apart from animation activity):
//   IDLE      pointer off the glass, every spring at rest on the capsule
//   HOVERING  pointer on the visible glass: swell and magnification follow it
//   SETTLING  pointer gone: all pointer forces drop to zero AT ONCE, the
//             loop keeps running until displacement and velocity are both
//             below threshold, then snaps exactly onto the capsule → IDLE
// Re-entering while SETTLING resumes from the springs' current state (no
// reset, no jump). The loop is independent of the backdrop capture: frames
// come from rAF with a timer fallback, never from capture callbacks.

import { useCallback, useEffect, useRef, useState } from "react";
import { atRest, period, settle, spring, step, type Spring } from "@/lib/spring";
import { SPRINGS } from "@/lib/motion";
import {
  BAR_HEIGHT,
  BOTTOM_GAP,
  ICON,
  SLOT,
  barWidthFor,
  cornerAttenuation,
  magnification,
  restSlotCenters,
  type BarFrame,
} from "./geometry";

const ENTRANCE_FROM = 90;
/** Far enough below the canvas that no glass (nor swell) is left showing. */
export const HIDDEN_OFFSET = BAR_HEIGHT + BOTTOM_GAP + 12;

const ENTRANCE = SPRINGS.entrance; // ~90 ms rise, slight overshoot
const MAGNIFY = SPRINGS.magnify;

export interface WaterOptions {
  enabled: boolean;
  /** Full-hover swell, px (2–4 px recommended). */
  maxDisplacement: number;
  /** Spring period of the swell, seconds. */
  period: number;
  /** Damping ratio (≈1: no wobble). */
  damping: number;
  /** Half-width of the swell, px. */
  radius: number;
  /** 0 … 1: how still the rounded ends stay. */
  cornerSensitivity: number;
}

export interface DockOptions {
  water: WaterOptions;
  /** Off: every spring jumps to its target. */
  animations: boolean;
  /** Slide duration of hide/reveal, ms (≈ one spring period). */
  slideMs: number;
}

interface Pointer {
  x: number;
  inApps: boolean;
}

export type DockPhase = "idle" | "hovering" | "settling";

export function useDockPhysics(
  appCount: number,
  canvasWidth: number,
  options: DockOptions,
  onFrame?: (f: BarFrame) => void,
) {
  const springs = useRef({
    entrance: spring(ENTRANCE_FROM),
    slide: spring(0),
    magnify: spring(0),
    bumpX: spring(canvasWidth / 2),
    bumpH: spring(0),
  });
  const pointer = useRef<Pointer>({ x: canvasWidth / 2, inApps: false });
  const phase = useRef<DockPhase>("idle");
  const raf = useRef(0);
  const last = useRef(0);
  const onFrameRef = useRef(onFrame);
  const optionsRef = useRef(options);
  const wakeRef = useRef<() => void>(() => {});
  onFrameRef.current = onFrame;
  optionsRef.current = options;

  const compute = useCallback((): BarFrame => {
    const s = springs.current;
    const water = optionsRef.current.water;
    const centers = restSlotCenters(appCount, canvasWidth);
    const scales = centers.map((c) => magnification(Math.abs(pointer.current.x - c), s.magnify.value));
    // Only the glyph grows; the slot widens by the glyph's growth.
    const slots = scales.map((k) => SLOT + ICON * (k - 1));
    const width = barWidthFor(slots.reduce((a, b) => a + b, 0));
    const frame: BarFrame = {
      x: (canvasWidth - width) / 2,
      width,
      offsetY: s.entrance.value + s.slide.value,
      slots,
      scales,
      bumpX: s.bumpX.value,
      bumpHeight: 0,
      bumpMax: Math.max(0, water.maxDisplacement),
      bumpRadius: Math.max(40, water.radius),
    };
    const swell = Math.max(0, Math.min(s.bumpH.value, frame.bumpMax));
    frame.bumpHeight = swell * cornerAttenuation(frame, frame.bumpX, water.cornerSensitivity);
    return frame;
  }, [appCount, canvasWidth]);

  const [frame, setFrame] = useState<BarFrame>(compute);

  const tick = useCallback(
    (now: number) => {
      const dt = Math.min(0.05, (now - (last.current || now)) / 1000);
      last.current = now;
      const s = springs.current;
      const { water, animations, slideMs } = optionsRef.current;
      const swellOmega = period(Math.max(0.12, water.period));
      const swellZeta = Math.min(1.2, Math.max(0.6, water.damping));

      step(s.entrance, dt, ENTRANCE.omega, ENTRANCE.zeta);
      // Near-critical: a ~slideMs glide with no bounce, reversible anywhere.
      step(s.slide, dt, period(Math.max(0.08, slideMs / 1000)), 0.96);
      step(s.magnify, dt, MAGNIFY.omega, MAGNIFY.zeta);
      step(s.bumpX, dt, swellOmega, swellZeta);
      const rising = s.bumpH.target > s.bumpH.value;
      // Melting is slower than rising and always critically damped, so the
      // swell sinks smoothly back into the capsule instead of wobbling.
      step(s.bumpH, dt, rising ? swellOmega : swellOmega / 2.2, rising ? swellZeta : 1);

      if (!animations) Object.values(s).forEach(settle);

      const resting = Object.values(s).every((sp: Spring) => atRest(sp, 0.02));
      // Off the glass and settled: land exactly on the capsule so no
      // sub-pixel residue of the wave can linger.
      if (resting && phase.current !== "hovering") {
        Object.values(s).forEach(settle);
        phase.current = "idle";
      }

      const f = compute();
      setFrame(f);
      onFrameRef.current?.(f);

      if (resting) {
        raf.current = 0;
        last.current = 0;
      } else {
        raf.current = 0;
        wakeRef.current();
      }
    },
    [compute],
  );

  // requestAnimationFrame can be paused for a transparent overlay that
  // Chromium believes is occluded. A timer fallback keeps the springs
  // moving; whichever fires first runs the frame.
  const wake = useCallback(() => {
    if (raf.current) return;
    let fired = false;
    const run = (now: number) => {
      if (fired) return;
      fired = true;
      clearTimeout(timer);
      tick(now);
    };
    raf.current = requestAnimationFrame(run);
    const timer = window.setTimeout(() => {
      cancelAnimationFrame(raf.current);
      run(performance.now());
    }, 34);
  }, [tick]);
  wakeRef.current = wake;

  // Entrance on mount.
  useEffect(() => {
    springs.current.entrance.target = 0;
    wake();
    return () => cancelAnimationFrame(raf.current);
  }, [wake]);

  // Layout changes (app count, monitor width) re-run one frame.
  useEffect(() => {
    wake();
  }, [appCount, canvasWidth, wake]);

  /**
   * `x === null`: the pointer left (HOVERING → SETTLING).
   * `onGlass`: the pointer is on the capsule actually drawn. Only then does
   * the water react: the reveal strip, the gap under the bar and a bar that
   * is still sliding in never start a swell.
   */
  const setPointer = useCallback((x: number | null, inApps: boolean, onGlass = true) => {
    const s = springs.current;
    const water = optionsRef.current.water;
    if (x === null || !onGlass) {
      // Every pointer-driven force goes to zero now; bumpX keeps its
      // target so the melting swell does not slide while it sinks.
      if (phase.current === "hovering") phase.current = "settling";
      pointer.current.inApps = false;
      s.magnify.target = 0;
      s.bumpH.target = 0;
    } else {
      phase.current = "hovering";
      pointer.current.x = x;
      pointer.current.inApps = inApps;
      s.magnify.target = inApps ? 1 : 0;
      s.bumpX.target = x;
      s.bumpH.target = water.enabled ? Math.max(0, water.maxDisplacement) : 0;
    }
    // Through the ref: setPointer keeps one identity for the hook's life,
    // so its event subscription never has to be torn down and redone.
    wakeRef.current();
  }, []);

  /** Smart auto-hide: slide below the edge (`true`) or back up. */
  const setHidden = useCallback((hidden: boolean) => {
    springs.current.slide.target = hidden ? HIDDEN_OFFSET : 0;
    wakeRef.current();
  }, []);

  /** Drops the bar below the edge and rises it again (on enable). */
  const replayEntrance = useCallback(() => {
    const e = springs.current.entrance;
    e.value = ENTRANCE_FROM;
    e.velocity = 0;
    e.target = 0;
    wake();
  }, [wake]);

  /** True once the slide spring has come to rest at its target. */
  const slideSettled = useCallback(() => atRest(springs.current.slide, 0.5), []);

  return { frame, setPointer, setHidden, replayEntrance, slideSettled };
}

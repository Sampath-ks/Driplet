// Springs behind the taskbar's motion, in one animation loop:
//   entrance  the bar rises from below the screen edge with a small overshoot
//   magnify   how strongly icons swell around the pointer (0 … 1)
//   bump      the liquid hill on the top edge: follows the pointer anywhere
//             along the bar with a lag, and melts away slowly after it leaves
// The loop sleeps when every spring is at rest.
//
// Deformation lifecycle (hover state is kept apart from animation activity):
//   IDLE      pointer off the glass, every spring at rest on the capsule
//   HOVERING  pointer on the glass: wave and magnification follow it
//   SETTLING  pointer gone: all pointer forces drop to zero AT ONCE, the
//             loop keeps running until displacement and velocity are both
//             below threshold, then snaps exactly onto the capsule → IDLE
// Re-entering while SETTLING resumes from the springs' current state (no
// reset, no jump). The loop is independent of the backdrop capture: frames
// come from rAF with a timer fallback, never from capture callbacks.

import { useCallback, useEffect, useRef, useState } from "react";
import { atRest, period, settle, spring, step, type Spring } from "@/lib/spring";
import {
  BUMP_HEIGHT,
  ICON,
  SLOT,
  barWidthFor,
  magnification,
  restSlotCenters,
  type BarFrame,
} from "./geometry";

const ENTRANCE_FROM = 90;

// Tuned against the reference recording (60 fps frame stepping).
const ENTRANCE = { omega: period(0.24), zeta: 0.72 }; // ~90 ms rise, slight overshoot
const MAGNIFY = { omega: period(0.28), zeta: 0.9 };
const BUMP_X = { omega: period(0.32), zeta: 0.8 };
const BUMP_RISE = { omega: period(0.3), zeta: 0.85 };
const BUMP_MELT = { omega: period(0.9), zeta: 1.0 }; // the slow fade after leaving

interface Pointer {
  x: number;
  inApps: boolean;
}

export type DockPhase = "idle" | "hovering" | "settling";

export function useDockPhysics(appCount: number, canvasWidth: number, onFrame?: (f: BarFrame) => void) {
  const springs = useRef({
    entrance: spring(ENTRANCE_FROM),
    magnify: spring(0),
    bumpX: spring(canvasWidth / 2),
    bumpH: spring(0),
  });
  const pointer = useRef<Pointer>({ x: canvasWidth / 2, inApps: false });
  const phase = useRef<DockPhase>("idle");
  const raf = useRef(0);
  const last = useRef(0);
  const onFrameRef = useRef(onFrame);
  const wakeRef = useRef<() => void>(() => {});
  onFrameRef.current = onFrame;

  const compute = useCallback((): BarFrame => {
    const s = springs.current;
    const centers = restSlotCenters(appCount, canvasWidth);
    const scales = centers.map((c) => magnification(Math.abs(pointer.current.x - c), s.magnify.value));
    // Only the glyph grows; the slot widens by the glyph's growth.
    const slots = scales.map((k) => SLOT + ICON * (k - 1));
    const width = barWidthFor(slots.reduce((a, b) => a + b, 0));
    return {
      x: (canvasWidth - width) / 2,
      width,
      offsetY: s.entrance.value,
      slots,
      scales,
      bumpX: s.bumpX.value,
      bumpHeight: Math.max(0, s.bumpH.value),
    };
  }, [appCount, canvasWidth]);

  const [frame, setFrame] = useState<BarFrame>(compute);

  const tick = useCallback(
    (now: number) => {
      const dt = Math.min(0.05, (now - (last.current || now)) / 1000);
      last.current = now;
      const s = springs.current;
      step(s.entrance, dt, ENTRANCE.omega, ENTRANCE.zeta);
      step(s.magnify, dt, MAGNIFY.omega, MAGNIFY.zeta);
      step(s.bumpX, dt, BUMP_X.omega, BUMP_X.zeta);
      const rising = s.bumpH.target > s.bumpH.value;
      const bumpSpring = rising ? BUMP_RISE : BUMP_MELT;
      step(s.bumpH, dt, bumpSpring.omega, bumpSpring.zeta);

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

  /** `x === null`: the pointer left the glass (HOVERING → SETTLING). */
  const setPointer = useCallback(
    (x: number | null, inApps: boolean) => {
      const s = springs.current;
      if (x === null) {
        // Every pointer-driven force goes to zero now; bumpX keeps its
        // target so the melting wave does not slide while it sinks.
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
        // The wave follows the pointer along the whole bar (tray and clock
        // included, like the reference); only the app icons magnify.
        s.bumpH.target = BUMP_HEIGHT;
      }
      // Through the ref: setPointer keeps one identity for the hook's life,
      // so its event subscription never has to be torn down and redone.
      wakeRef.current();
    },
    [],
  );

  /** Drops the bar below the edge and rises it again (on enable). */
  const replayEntrance = useCallback(() => {
    const e = springs.current.entrance;
    e.value = ENTRANCE_FROM;
    e.velocity = 0;
    e.target = 0;
    wake();
  }, [wake]);

  return { frame, setPointer, replayEntrance };
}

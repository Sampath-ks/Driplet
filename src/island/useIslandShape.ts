// Springs the island's rect toward its target and pushes every frame to the
// native glass, so line ↔ pill ↔ expanded is one continuous morph of one
// surface: width, height and corner radius interpolate together, and the
// glass recomputes refraction and rim light for each intermediate shape.

import { useCallback, useEffect, useRef, useState } from "react";
import { ipc } from "@/lib/ipc";
import { atRest, period, settle, spring, step, type Spring } from "@/lib/spring";
import type { IslandRect, RectTransition } from "@/lib/types";

// A touch of overshoot (~2%) reads as liquid; damping keeps it from bouncing.
const SHAPE = { omega: period(0.44), zeta: 0.86 };
/** The springs already animate; the glass takes each frame as-is. */
const INSTANT: RectTransition = { durationMs: 0, easing: [0, 0, 1, 1] };

const reducedMotion = () => window.matchMedia("(prefers-reduced-motion: reduce)").matches;

type Keys = "x" | "width" | "height" | "radius";
const KEYS: Keys[] = ["x", "width", "height", "radius"];

export function useIslandShape(target: IslandRect): IslandRect {
  const springs = useRef<Record<Keys, Spring> | null>(null);
  if (!springs.current) {
    springs.current = {
      x: spring(target.x),
      width: spring(target.width),
      height: spring(target.height),
      radius: spring(target.radius),
    };
  }
  const [rect, setRect] = useState<IslandRect>(target);
  const handle = useRef(0);
  const last = useRef(0);

  const current = (): IslandRect => {
    const s = springs.current!;
    const height = Math.max(1, s.height.value);
    return {
      x: s.x.value,
      y: target.y,
      width: Math.max(1, s.width.value),
      height,
      // Never rounder than the current height allows.
      radius: Math.max(0, Math.min(s.radius.value, height / 2)),
    };
  };

  const publish = useCallback((r: IslandRect) => {
    setRect(r);
    ipc.island.setRect(r, INSTANT).catch(console.error);
  }, []);

  const tick = useCallback(
    (now: number) => {
      handle.current = 0;
      const dt = Math.min(0.05, (now - (last.current || now)) / 1000);
      last.current = now;
      const s = springs.current!;
      KEYS.forEach((k) => step(s[k], dt, SHAPE.omega, SHAPE.zeta));
      const resting = KEYS.every((k) => atRest(s[k], 0.05));
      if (resting) KEYS.forEach((k) => settle(s[k]));
      publish(current());
      if (resting) {
        last.current = 0;
      } else {
        wake();
      }
    },
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [publish],
  );

  // rAF can stall for a transparent overlay Chromium thinks is occluded;
  // a timer fallback keeps the morph moving (whichever fires first runs).
  const wake = useCallback(() => {
    if (handle.current) return;
    let fired = false;
    const run = (now: number) => {
      if (fired) return;
      fired = true;
      window.clearTimeout(timer);
      tick(now);
    };
    handle.current = requestAnimationFrame(run);
    const timer = window.setTimeout(() => {
      cancelAnimationFrame(handle.current);
      run(performance.now());
    }, 20);
  }, [tick]);

  useEffect(() => {
    const s = springs.current!;
    KEYS.forEach((k) => (s[k].target = target[k]));
    if (reducedMotion()) {
      KEYS.forEach((k) => settle(s[k]));
      publish(current());
      return;
    }
    wake();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [target.x, target.width, target.height, target.radius, wake, publish]);

  useEffect(() => () => cancelAnimationFrame(handle.current), []);

  return rect;
}

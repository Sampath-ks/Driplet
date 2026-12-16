import { useEffect, useRef } from "react";

/** Calls `onFrame(dtSeconds, nowMs)` every animation frame while mounted. */
export function useFrame(onFrame: (dt: number, now: number) => void) {
  const callback = useRef(onFrame);
  callback.current = onFrame;
  useEffect(() => {
    let id = 0;
    let last = performance.now();
    const loop = (now: number) => {
      const dt = Math.min(0.1, (now - last) / 1000);
      last = now;
      callback.current(dt, now);
      id = requestAnimationFrame(loop);
    };
    id = requestAnimationFrame(loop);
    return () => cancelAnimationFrame(id);
  }, []);
}

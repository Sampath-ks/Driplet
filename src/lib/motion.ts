// Driplet's motion system. JS-driven motion (the island morph, the dock)
// uses these spring presets; CSS uses the matching tokens in tokens.css
// (--ease-*, --dur-*). Both stop when motion is off.

import { period } from "./spring";

/** Named springs: omega from a period in seconds, zeta the damping ratio. */
export const SPRINGS = {
  /** The island's one surface morphing between line, pill and expanded (~2% overshoot). */
  shape: { omega: period(0.44), zeta: 0.86 },
  /** Things arriving: the dock rising, icons popping in. */
  entrance: { omega: period(0.24), zeta: 0.72 },
  /** Hover magnification: quick, no visible bounce. */
  magnify: { omega: period(0.28), zeta: 0.9 },
} as const;

/** True when the user turned Animations off in Settings or asks Windows for reduced motion. */
export function motionOff(): boolean {
  return (
    document.documentElement.dataset.motion === "off" ||
    window.matchMedia("(prefers-reduced-motion: reduce)").matches
  );
}

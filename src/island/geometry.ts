// Island sizes per mode, and the one transition both the DOM and the
// native glass use so they move together.

import type { IslandRect, RectTransition, Settings } from "@/lib/types";

export type IslandMode = "compact" | "peek" | "expanded";

export const TRANSITION: RectTransition = {
  durationMs: 320,
  easing: [0.32, 0.72, 0, 1],
};

export const CSS_EASING = `cubic-bezier(${TRANSITION.easing.join(",")})`;

const PEEK = { width: 360, height: 56, radius: 28 };
const EXPANDED = { width: 640, height: 300, radius: 32 };

export function rectFor(
  mode: IslandMode,
  settings: Settings | null,
  canvasWidth: number,
): IslandRect {
  const size =
    mode === "expanded"
      ? EXPANDED
      : mode === "peek"
        ? PEEK
        : {
            width: settings?.compactWidth ?? 200,
            height: settings?.compactHeight ?? 34,
            radius: settings?.cornerRadius ?? 17,
          };
  // Hover-only: a 6px sliver at the edge keeps a target for the pointer.
  const hidden = mode === "compact" && settings?.hoverOnly;
  const height = hidden ? 6 : size.height;
  return {
    x: Math.round((canvasWidth - size.width) / 2),
    y: 0,
    width: size.width,
    height,
    radius: Math.min(size.radius, height / 2),
  };
}

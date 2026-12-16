// Island sizes per mode. One shape morphs between all of them: the rect is
// driven by springs (useIslandShape) and pushed to the native glass every
// frame, so the DOM and the glass move as one surface.

import type { IslandRect, Settings } from "@/lib/types";

/** `line`: the thin bar shown while an app window is in front. */
export type IslandMode = "line" | "compact" | "peek" | "expanded";

const PEEK = { width: 360, height: 56, radius: 28 };

/**
 * The hover card: a large, round capsule (Apple-style expanded island), not
 * a slab. The radius scales with the height (≈0.26·h) so a resized card
 * keeps the same proportions; the setting caps it.
 */
function expandedSize(settings: Settings | null) {
  const width = settings?.expandedWidth ?? 400;
  const height = settings?.expandedHeight ?? 168;
  const radius = settings?.expandedRadius ?? Math.round(height * 0.26);
  return { width, height, radius };
}

export function rectFor(
  mode: IslandMode,
  settings: Settings | null,
  canvasWidth: number,
): IslandRect {
  const size =
    mode === "expanded"
      ? expandedSize(settings)
      : mode === "peek"
        ? PEEK
        : mode === "line"
          ? {
              width: settings?.lineWidth ?? 160,
              height: settings?.lineThickness ?? 4,
              radius: (settings?.lineThickness ?? 4) / 2,
            }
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

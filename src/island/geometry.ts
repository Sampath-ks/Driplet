// Island sizes per mode. One shape morphs between all of them: the rect is
// driven by springs (useIslandShape) and pushed to the native glass every
// frame, so the DOM and the glass move as one surface.
//
// Sizes in the settings are logical pixels (as Windows lays out at 100 %).
// The island webview draws in physical pixels, so every size is multiplied
// by the monitor's scale factor here, and the content is zoomed to match
// (Island.tsx): the island looks the same size at 100 %, 125 % or 200 %.

import type { IslandRect, Settings } from "@/lib/types";

/** `line`: the thin bar shown while an app window is in front. */
export type IslandMode = "line" | "compact" | "peek" | "expanded";

/** How tall a tab's content wants the expanded island to be. */
export type TabSize = "compact" | "regular" | "tall";

export interface Canvas {
  width: number;
  height: number;
  /** Monitor scale factor (1.25 at 125 %). */
  scale: number;
}

/** The brief's ranges (logical px); settings outside them are clamped. */
export const LIMITS = {
  line: { width: [120, 150], height: [3, 5] },
  compact: { width: [220, 280], height: [36, 44] },
  expanded: { width: [440, 500], height: [200, 260], radius: [45, 60] },
} as const;

const PEEK = { width: 380, height: 56, radius: 28 };
/** Per-tab height offsets from the expanded height setting. */
const TAB_HEIGHT_OFFSET: Record<TabSize, number> = { compact: -20, regular: 0, tall: 30 };

const clamp = (v: number, [lo, hi]: readonly [number, number]) => Math.min(hi, Math.max(lo, v));

function logicalSize(mode: IslandMode, settings: Settings | null, tab: TabSize) {
  switch (mode) {
    case "expanded": {
      const l = LIMITS.expanded;
      const width = clamp(settings?.expandedWidth ?? 470, l.width);
      const height = clamp((settings?.expandedHeight ?? 224) + TAB_HEIGHT_OFFSET[tab], l.height);
      const radius = clamp(settings?.expandedRadius ?? 52, l.radius);
      return { width, height, radius };
    }
    case "peek":
      return PEEK;
    case "line": {
      const height = clamp(settings?.lineThickness ?? 4, LIMITS.line.height);
      return { width: clamp(settings?.lineWidth ?? 136, LIMITS.line.width), height, radius: height / 2 };
    }
    default: {
      const height = clamp(settings?.compactHeight ?? 38, LIMITS.compact.height);
      return {
        width: clamp(settings?.compactWidth ?? 240, LIMITS.compact.width),
        height,
        radius: settings?.cornerRadius ?? height / 2,
      };
    }
  }
}

/** The island's rect in canvas (physical) pixels. */
export function rectFor(mode: IslandMode, settings: Settings | null, canvas: Canvas, tab: TabSize = "regular"): IslandRect {
  const size = logicalSize(mode, settings, tab);
  const s = canvas.scale;
  // Hover-only: a 6px sliver at the edge keeps a target for the pointer.
  const hidden = mode === "compact" && settings?.hoverOnly;
  // Never larger than the canvas (a very high scale on a small canvas).
  const width = Math.min(Math.round(size.width * s), canvas.width);
  const height = hidden ? Math.round(6 * s) : Math.min(Math.round(size.height * s), canvas.height);
  return {
    x: Math.round((canvas.width - width) / 2),
    y: 0,
    width,
    height,
    radius: Math.min(size.radius * s, height / 2),
  };
}

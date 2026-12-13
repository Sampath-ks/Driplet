import { useEffect, useRef } from "react";
import { ipc } from "@/lib/ipc";
import { useLive } from "@/state/live";
import { CSS_EASING, TRANSITION, rectFor } from "./geometry";
import { useIslandMode } from "./useIslandMode";
import { CompactView } from "./CompactView";
import { PeekView } from "./PeekView";
import { ExpandedView } from "./ExpandedView";

// Must match CANVAS_WIDTH in src-tauri/src/island/geometry.rs.
const CANVAS_WIDTH = 720;

const reducedMotion = () => window.matchMedia("(prefers-reduced-motion: reduce)").matches;

export function Island() {
  const mode = useIslandMode();
  const settings = useLive((s) => s.settings);
  const glass = useLive((s) => s.glass);
  const fullscreen = useLive((s) => s.fullscreen);
  const rect = rectFor(mode, settings, CANVAS_WIDTH);
  const firstFrame = useRef(true);

  // Tell the backend where the island is going: the hover hit-area moves
  // now and the glass glides there on the same curve as this element.
  useEffect(() => {
    ipc.island
      .setRect(rect, firstFrame.current || reducedMotion() ? { ...TRANSITION, durationMs: 0 } : TRANSITION)
      .catch(console.error);
    firstFrame.current = false;
  }, [rect.x, rect.y, rect.width, rect.height, rect.radius]);

  const theme = glass && settings?.theme === "liquid-glass" ? "liquid-glass" : (settings?.theme ?? "black");
  // Over a fullscreen game the idle island steps aside entirely.
  const hidden = fullscreen && mode === "compact";

  return (
    <div
      className={`island theme-${theme} mode-${mode}`}
      data-hidden={hidden}
      style={{
        left: rect.x,
        top: rect.y,
        width: rect.width,
        height: rect.height,
        borderRadius: rect.radius,
        transitionTimingFunction: CSS_EASING,
        transitionDuration: `${TRANSITION.durationMs}ms`,
      }}
    >
      {mode === "compact" && <CompactView />}
      {mode === "peek" && <PeekView />}
      {mode === "expanded" && <ExpandedView />}
    </div>
  );
}

import { useLive } from "@/state/live";
import { openMenu } from "@/menu/spec";
import { rectFor } from "./geometry";
import { useIslandMode } from "./useIslandMode";
import { useIslandShape } from "./useIslandShape";
import { CompactView } from "./CompactView";
import { PeekView } from "./PeekView";
import { ExpandedView } from "./ExpandedView";

// Must match CANVAS_WIDTH in src-tauri/src/island/geometry.rs.
const CANVAS_WIDTH = 720;

export function Island() {
  const mode = useIslandMode();
  const settings = useLive((s) => s.settings);
  const glass = useLive((s) => s.glass);
  const fullscreen = useLive((s) => s.fullscreen);
  // One surface, one spring-driven rect: every mode change is a morph.
  const rect = useIslandShape(rectFor(mode, settings, CANVAS_WIDTH));

  const theme = glass && settings?.theme === "liquid-glass" ? "liquid-glass" : (settings?.theme ?? "black");
  // Over a fullscreen game the idle island steps aside entirely.
  const hidden =
    (settings?.hideInFullscreen ?? true) && fullscreen && (mode === "compact" || mode === "line");

  return (
    <div
      className={`island theme-${theme} mode-${mode}`}
      data-hidden={hidden}
      onContextMenu={(e) => {
        e.preventDefault();
        openMenu(e.screenX, e.screenY + 8, "island");
      }}
      style={{
        left: rect.x,
        top: rect.y,
        width: rect.width,
        height: rect.height,
        borderRadius: rect.radius,
      }}
    >
      {mode === "compact" && <CompactView />}
      {mode === "peek" && <PeekView />}
      {mode === "expanded" && <ExpandedView />}
    </div>
  );
}

import { useLive } from "@/state/live";
import { openMenu } from "@/menu/spec";
import { rectFor } from "./geometry";
import { useIslandMode } from "./useIslandMode";
import { useIslandShape } from "./useIslandShape";
import { CompactView } from "./CompactView";
import { PeekView } from "./PeekView";
import { ExpandedView } from "./ExpandedView";
import { FEATURE_TABS } from "@/features/registry";

export function Island() {
  const mode = useIslandMode();
  const settings = useLive((s) => s.settings);
  const glass = useLive((s) => s.glass);
  const fullscreen = useLive((s) => s.fullscreen);
  const canvas = useLive((s) => s.canvas);
  const activeTab = useLive((s) => s.activeTab);
  const tabSize = FEATURE_TABS.find((t) => t.id === activeTab)?.size ?? "regular";
  // One surface, one spring-driven rect: every mode change is a morph.
  const rect = useIslandShape(rectFor(mode, settings, canvas, tabSize));
  const zoom = canvas.scale;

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
      {/* Laid out in logical pixels, zoomed to the monitor's scale: the
          content keeps Windows' text size at any DPI. */}
      <div className="island-content" style={{ zoom, width: rect.width / zoom, height: rect.height / zoom }}>
        {mode === "compact" && <CompactView />}
        {mode === "peek" && <PeekView />}
        {mode === "expanded" && <ExpandedView />}
      </div>
    </div>
  );
}

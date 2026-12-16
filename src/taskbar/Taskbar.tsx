import { useCallback, useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { ipc } from "@/lib/ipc";
import { useLive } from "@/state/live";
import type { AppGroup } from "@/lib/types";
import {
  BAR_HEIGHT,
  BAR_RADIUS,
  BAR_TOP,
  CANVAS_HEIGHT,
  ICON,
  PAD_X,
  SECTION_GAP,
  SLOT,
  barWidthFor,
  metaballs,
  svgPath,
  type BarFrame,
} from "./geometry";
import { useDockPhysics } from "./useDockPhysics";
import { AppIcon, StartGlyph } from "./AppIcon";
import { TrayArea } from "./TrayArea";

const APPS_POLL_MS = 2000;

/** Canvas-relative pointer from the Rust hover thread. */
interface PointerEvent {
  inside: boolean;
  x: number;
  y: number;
}

/** The capsule actually on screen this frame: the hover hit shape. */
function hitShape(f: BarFrame) {
  return { x: f.x, y: BAR_TOP + f.offsetY, width: f.width, height: BAR_HEIGHT, radius: BAR_RADIUS };
}

interface DockItem {
  key: string;
  label: string;
  kind: "start" | "app";
  app?: AppGroup;
}

export function Taskbar() {
  const [canvasWidth, setCanvasWidth] = useState(window.innerWidth);
  const [glass, setGlass] = useState(false);
  const [apps, setApps] = useState<AppGroup[]>([]);
  const [hovering, setHovering] = useState(false);
  const taskbarMode = useLive((s) => s.settings?.taskbarMode ?? false);

  const items: DockItem[] = [
    { key: "start", label: "Start", kind: "start" },
    ...apps.map((app) => ({ key: app.id, label: app.name, kind: "app" as const, app })),
  ];

  const pushShape = useCallback((f: BarFrame) => {
    const { balls, tension } = metaballs(f);
    ipc.taskbar.setShape(balls, tension, hitShape(f)).catch((e) => console.warn("taskbar shape rejected", e));
  }, []);

  const { frame, setPointer, replayEntrance } = useDockPhysics(items.length, canvasWidth, pushShape);

  // Canvas size and glass availability.
  useEffect(() => {
    ipc.taskbar
      .info()
      .then((info) => {
        setCanvasWidth(info.canvasWidth);
        setGlass(info.glass);
      })
      .catch(console.error);
  }, [taskbarMode]);

  // The glass surface is created asynchronously after enabling; take its
  // state from the event rather than the info call that may have raced it.
  useEffect(() => {
    const unlisten = listen<boolean>("taskbar://glass", (e) => setGlass(e.payload));
    return () => {
      unlisten.then((f) => f());
    };
  }, []);

  // A glass surface that appears after the springs came to rest would never
  // get a silhouette from the animation loop: send the current one now.
  useEffect(() => {
    if (glass) pushShape(frame);
    // Only on the glass turning on; the loop sends every later frame.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [glass, pushShape]);

  // Rise again every time taskbar mode is switched on.
  useEffect(() => {
    if (taskbarMode) replayEntrance();
  }, [taskbarMode, replayEntrance]);

  // Open apps.
  useEffect(() => {
    if (!taskbarMode) return;
    const load = () => ipc.taskbar.apps().then(setApps).catch(console.error);
    load();
    const id = window.setInterval(load, APPS_POLL_MS);
    return () => window.clearInterval(id);
  }, [taskbarMode]);

  // The ONLY input to the liquid deformation: Rust's hover thread tests the
  // cursor against the exact capsule on screen and sends enter, every move
  // and leave on one ordered channel. Webview mouse events are not used:
  // one queued behind the leave event used to re-arm the wave and freeze it.
  //
  // Subscribed ONCE: re-subscribing on layout changes (the app list
  // reorders on every activation) opened an async gap in which a leave
  // event could be dropped. The layout is read through a ref instead.
  const restWidth = barWidthFor(items.length * SLOT);
  const restAppsStart = (canvasWidth - restWidth) / 2 + PAD_X;
  const restAppsEnd = restAppsStart + items.length * SLOT;
  const appsZone = useRef({ start: restAppsStart, end: restAppsEnd });
  appsZone.current = { start: restAppsStart, end: restAppsEnd };
  useEffect(() => {
    const unlisten = listen<PointerEvent>("taskbar://hover", ({ payload: p }) => {
      setHovering(p.inside);
      if (!p.inside) {
        setPointer(null, false);
        return;
      }
      const { start, end } = appsZone.current;
      setPointer(p.x, p.x >= start - SLOT / 2 && p.x <= end + SLOT / 2);
    });
    return () => {
      unlisten.then((f) => f());
    };
  }, [setPointer]);

  // A layout change while resting sends no animation frame: keep the hit
  // shape in step with the bar anyway.
  useEffect(() => {
    if (taskbarMode) ipc.taskbar.setHitRect(hitShape(frame)).catch(console.error);
    // Only on layout changes; animation frames carry it with the shape.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [taskbarMode, canvasWidth, restWidth]);

  // Tooltip on the most magnified icon.
  const hovered = frame.scales.reduce((best, k, i) => (k > frame.scales[best] ? i : best), 0);
  const showTooltip = hovering && frame.scales[hovered] > 1.4;

  let cursor = frame.x + PAD_X;
  const slotLefts = frame.slots.map((w) => {
    const left = cursor;
    cursor += w;
    return left;
  });

  return (
    <div className="taskbar-canvas" data-glass={glass}>
      <svg className="taskbar-shape" width={canvasWidth} height={CANVAS_HEIGHT} aria-hidden>
        <path d={svgPath(frame)} />
      </svg>

      <div
        className="taskbar-content"
        style={{
          left: frame.x,
          width: frame.width,
          top: BAR_TOP + frame.offsetY,
          height: BAR_HEIGHT,
        }}
      >
        {items.map((item, i) => (
          <button
            key={item.key}
            className="dock-slot"
            style={{ left: slotLefts[i] - frame.x, width: frame.slots[i] }}
            aria-label={item.label}
            onClick={() => {
              if (item.app?.windows[0] !== undefined) {
                ipc.taskbar.activate(item.app.windows[0]).catch(console.error);
              }
              // TODO(taskbar): Start opens the Start menu (send the Win key).
            }}
          >
            <span
              className="dock-icon"
              style={{ width: ICON, height: ICON, transform: `scale(${frame.scales[i]})` }}
            >
              {item.kind === "start" ? <StartGlyph /> : <AppIcon name={item.label} icon={item.app?.icon ?? null} />}
            </span>
            {item.kind === "app" && <span className="run-dot" />}
          </button>
        ))}

        <div
          className="taskbar-right"
          style={{ left: cursor - frame.x + SECTION_GAP }}
        >
          <TrayArea />
        </div>

        {showTooltip && (
          <div
            className="dock-tooltip"
            style={{ left: slotLefts[hovered] - frame.x + frame.slots[hovered] / 2 }}
          >
            {items[hovered].label}
          </div>
        )}
      </div>
    </div>
  );
}

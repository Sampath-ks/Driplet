import { useCallback, useEffect, useState, type MouseEvent } from "react";
import { listen } from "@tauri-apps/api/event";
import { ipc } from "@/lib/ipc";
import { useLive } from "@/state/live";
import type { AppGroup } from "@/lib/types";
import {
  BAR_HEIGHT,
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
/** Extra hit area above the bar while hovered: magnified icons + tooltip. */
const HOVER_HEADROOM = 64;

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
    ipc.taskbar.setShape(balls, tension).catch((e) => console.warn("taskbar shape rejected", e));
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

  // Rust tells us when the pointer leaves the hit area (the webview stops
  // getting mouse events once the canvas goes click-through again).
  useEffect(() => {
    const unlisten = listen<boolean>("taskbar://hover", (e) => {
      setHovering(e.payload);
      if (!e.payload) setPointer(null, false);
    });
    return () => {
      unlisten.then((f) => f());
    };
  }, [setPointer]);

  // Hit area: the resting bar plus room for magnification; taller while hovered.
  const restWidth = barWidthFor(items.length * SLOT);
  useEffect(() => {
    if (!taskbarMode) return;
    const x = (canvasWidth - restWidth) / 2 - 40;
    const top = BAR_TOP - (hovering ? HOVER_HEADROOM : 0);
    ipc.taskbar
      .setHitRect({ x, y: top, width: restWidth + 80, height: CANVAS_HEIGHT - top, radius: 0 })
      .catch(console.error);
  }, [canvasWidth, restWidth, hovering, taskbarMode]);

  const restAppsStart = (canvasWidth - restWidth) / 2 + PAD_X;
  const restAppsEnd = restAppsStart + items.length * SLOT;
  const onMouseMove = (e: MouseEvent) => {
    const inApps = e.clientX >= restAppsStart - SLOT / 2 && e.clientX <= restAppsEnd + SLOT / 2;
    setPointer(e.clientX, inApps);
  };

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
    <div className="taskbar-canvas" onMouseMove={onMouseMove} data-glass={glass}>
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

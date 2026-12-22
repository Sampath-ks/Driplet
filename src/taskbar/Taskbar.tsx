import { useCallback, useEffect, useRef, useState } from "react";
import { emit, listen } from "@tauri-apps/api/event";
import { ipc } from "@/lib/ipc";
import { useLive } from "@/state/live";
import type { AppGroup, IslandRect } from "@/lib/types";
import { openMenu } from "@/menu/spec";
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
import { useDockPhysics, type DockOptions } from "./useDockPhysics";
import { useTaskbarVisibility, visibilityState, type VisibilityInputs } from "./useTaskbarVisibility";
import { AppIcon, StartGlyph } from "./AppIcon";
import { TrayArea } from "./TrayArea";

const APPS_POLL_MS = 2000;
/** Pointer travel (px) before a press on a pinned icon becomes a drag. */
const DRAG_THRESHOLD = 6;
/** How long a launching pin shows its launch feedback at most, ms. */
const LAUNCH_FEEDBACK_MS = 6000;

interface Drag {
  key: string;
  pointerId: number;
  startX: number;
  x: number;
  active: boolean;
  /** Pinned app ids in their previewed order. */
  order: string[];
}
/** Height of the reveal strip at the screen's bottom edge, px. */
const REVEAL_STRIP = 2;

/** Canvas-relative pointer from the Rust hover thread. */
interface PointerEvent {
  inside: boolean;
  x: number;
  y: number;
}

/**
 * The hover region Rust tests the cursor against:
 * - shown: the capsule on screen plus the gap below it down to the screen
 *   edge, so moving from the bar to the edge never counts as leaving;
 * - hidden: a thin strip on the bottom edge within the bar's span.
 * The water reacts only to the bar itself, never the strip or the gap.
 */
function hitRegion(f: BarFrame, hidden: boolean): IslandRect {
  if (hidden) {
    return { x: f.x, y: CANVAS_HEIGHT - REVEAL_STRIP, width: f.width, height: REVEAL_STRIP, radius: 0 };
  }
  const top = Math.min(BAR_TOP + f.offsetY, CANVAS_HEIGHT - REVEAL_STRIP);
  return { x: f.x, y: top, width: f.width, height: CANVAS_HEIGHT - top, radius: BAR_RADIUS };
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
  const [drag, setDrag] = useState<Drag | null>(null);
  const [launching, setLaunching] = useState<Record<string, number>>({});
  const suppressClick = useRef(false);
  const [pointerInside, setPointerInside] = useState(false);
  const settings = useLive((s) => s.settings);
  const taskbarMode = settings?.taskbarMode ?? false;
  const desktop = useLive((s) => s.desktop);
  const fullscreen = useLive((s) => s.fullscreen && (s.settings?.hideInFullscreen ?? true));
  const locked = useLive((s) => s.menuOpen || s.shellOverlay);

  const options: DockOptions = {
    water: {
      enabled: settings?.waterEnabled ?? true,
      maxDisplacement: settings?.waterMaxDisplacement ?? 18,
      period: settings?.waterPeriod ?? 0.34,
      radius: settings?.waterRadius ?? 110,
      damping: settings?.waterDamping ?? 0.95,
      cornerSensitivity: settings?.waterCornerSensitivity ?? 0.3,
    },
    animations: settings?.animationsEnabled ?? true,
    slideMs: settings?.taskbarRevealMs ?? 220,
  };

  // While a pin is dragged, the pins take the previewed order.
  const shown = drag?.active
    ? [
        ...drag.order.map((id) => apps.find((a) => a.id === id)).filter((a): a is AppGroup => !!a),
        ...apps.filter((a) => !a.pinId),
      ]
    : apps;
  const items: DockItem[] = [
    { key: "start", label: "Start", kind: "start" },
    ...shown.map((app) => ({ key: app.id, label: app.name, kind: "app" as const, app })),
  ];

  // ---- visibility state machine
  const inputs: VisibilityInputs = {
    mode: settings?.taskbarVisibility ?? "smart",
    desktop,
    fullscreen,
    locked,
    pointerInside,
    hideDelayMs: settings?.taskbarHideDelayMs ?? 450,
  };
  const hidden = useTaskbarVisibility(inputs);
  const hiddenRef = useRef(hidden);
  hiddenRef.current = hidden;

  const pushShape = useCallback((f: BarFrame) => {
    frameRef.current = f;
    const { balls, tension } = metaballs(f);
    ipc.taskbar
      .setShape(balls, tension, hitRegion(f, hiddenRef.current))
      .catch((e) => console.warn("taskbar shape rejected", e));
  }, []);

  const { frame, setPointer, setHidden, replayEntrance, slideSettled } = useDockPhysics(
    items.length,
    canvasWidth,
    options,
    pushShape,
  );
  const frameRef = useRef(frame);

  useEffect(() => {
    setHidden(hidden);
    // The strip/region swap must reach Rust even if no frame follows.
    ipc.taskbar.setHitRect(hitRegion(frameRef.current, hidden)).catch(console.error);
  }, [hidden, setHidden]);

  // Report the state for Settings → Diagnostics.
  const label = visibilityState(inputs, hidden, slideSettled());
  useEffect(() => {
    emit("taskbar://visibility", label).catch(() => {});
  }, [label]);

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

  // Pinned and open apps.
  useEffect(() => {
    if (!taskbarMode) return;
    const load = () => ipc.taskbar.items().then(setApps).catch(console.error);
    load();
    const id = window.setInterval(load, APPS_POLL_MS);
    const unlisten = listen("pins://changed", load);
    return () => {
      window.clearInterval(id);
      unlisten.then((f) => f());
    };
  }, [taskbarMode]);

  // Launch feedback ends when the app's first window shows up.
  useEffect(() => {
    const done = Object.keys(launching).filter((id) => apps.find((a) => a.id === id)?.windows.length);
    if (done.length === 0) return;
    setLaunching((l) => {
      const next = { ...l };
      done.forEach((id) => delete next[id]);
      return next;
    });
  }, [apps, launching]);
  useEffect(() => {
    const ids = Object.keys(launching);
    if (ids.length === 0) return;
    const t = window.setTimeout(() => {
      const now = Date.now();
      setLaunching((l) => Object.fromEntries(Object.entries(l).filter(([, at]) => now - at < LAUNCH_FEEDBACK_MS)));
    }, LAUNCH_FEEDBACK_MS);
    return () => window.clearTimeout(t);
  }, [launching]);

  // The ONLY input to the liquid deformation: Rust's hover thread tests the
  // cursor against the hover region and sends enter, every move and leave
  // on one ordered channel. Webview mouse events are not used: one queued
  // behind the leave event used to re-arm the wave and freeze it.
  //
  // Subscribed ONCE: re-subscribing on layout changes (the app list
  // reorders on every activation) opened an async gap in which a leave
  // event could be dropped. The layout is read through refs instead.
  const restWidth = barWidthFor(items.length * SLOT);
  const restAppsStart = (canvasWidth - restWidth) / 2 + PAD_X;
  const restAppsEnd = restAppsStart + items.length * SLOT;
  const appsZone = useRef({ start: restAppsStart, end: restAppsEnd });
  appsZone.current = { start: restAppsStart, end: restAppsEnd };
  useEffect(() => {
    const unlisten = listen<PointerEvent>("taskbar://hover", ({ payload: p }) => {
      setPointerInside(p.inside);
      // Water only on the glass actually drawn: never from the reveal
      // strip, the gap below the bar, or a bar still hidden.
      // On the bar's band (its full width, top edge to bottom edge): the
      // reveal strip and the gap below the bar never start the wave.
      const f = frameRef.current;
      const top = BAR_TOP + f.offsetY;
      const glassHit =
        p.inside && !hiddenRef.current && p.x >= f.x && p.x <= f.x + f.width && p.y >= top - 2 && p.y <= top + BAR_HEIGHT;
      setHovering(glassHit);
      if (!glassHit) {
        setPointer(null, false);
        return;
      }
      const { start, end } = appsZone.current;
      setPointer(p.x, p.x >= start - SLOT / 2 && p.x <= end + SLOT / 2, true);
    });
    return () => {
      unlisten.then((f) => f());
    };
  }, [setPointer]);

  // A layout change while resting sends no animation frame: keep the hit
  // region in step with the bar anyway.
  useEffect(() => {
    if (taskbarMode) ipc.taskbar.setHitRect(hitRegion(frame, hiddenRef.current)).catch(console.error);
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

  const activate = (item: DockItem) => {
    if (item.kind === "start") {
      ipc.shell.action("start").catch(console.error);
      return;
    }
    const app = item.app;
    if (!app) return;
    if (app.windows.length === 0) {
      if (!app.pinId || !app.available) return;
      setLaunching((l) => ({ ...l, [app.id]: Date.now() }));
      ipc.pins.launch(app.pinId).catch((e) => {
        console.error(e);
        setLaunching((l) => {
          const next = { ...l };
          delete next[app.id];
          return next;
        });
      });
      return;
    }
    // Toggles the app's most recent window: activate it, or minimize it if
    // it is already in front (see taskbar_activate). Other windows of the
    // app are reachable from its right-click menu.
    ipc.taskbar.activate(app.windows[0]).catch(console.error);
  };

  const contextMenu = (e: React.MouseEvent, item?: DockItem) => {
    e.preventDefault();
    e.stopPropagation();
    if (item?.kind === "start") {
      ipc.shell.action("power-menu").catch(console.error);
    } else if (item?.app) {
      const { id, exe, name, windows, aumid, pinId } = item.app;
      openMenu(e.screenX, e.screenY, "app", { id, exe, name, windows, aumid, pinId });
    } else {
      openMenu(e.screenX, e.screenY, "shell");
    }
  };

  // ---- drag to reorder pins
  const pinnedIds = apps.filter((a) => a.pinId).map((a) => a.id);
  const onPointerDown = (e: React.PointerEvent, item: DockItem) => {
    if (e.button !== 0 || !item.app?.pinId) return;
    setDrag({ key: item.key, pointerId: e.pointerId, startX: e.clientX, x: e.clientX, active: false, order: pinnedIds });
  };
  const onPointerMove = (e: React.PointerEvent) => {
    if (!drag || e.pointerId !== drag.pointerId) return;
    if (!drag.active && Math.abs(e.clientX - drag.startX) < DRAG_THRESHOLD) return;
    if (!drag.active) (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    // The dragged pin goes before the first other pin whose centre is to
    // the right of the pointer.
    const others = drag.order.filter((id) => id !== drag.key);
    let at = others.length;
    for (let k = 0; k < others.length; k++) {
      const i = items.findIndex((it) => it.key === others[k]);
      if (i >= 0 && e.clientX < slotLefts[i] + frame.slots[i] / 2) {
        at = k;
        break;
      }
    }
    const order = [...others.slice(0, at), drag.key, ...others.slice(at)];
    setDrag({ ...drag, x: e.clientX, active: true, order });
  };
  const onPointerUp = (e: React.PointerEvent) => {
    if (!drag || e.pointerId !== drag.pointerId) return;
    if (drag.active) {
      suppressClick.current = true;
      const order = drag.order;
      // Keep the new order on screen until the backend confirms it.
      setApps((list) => [
        ...order.map((id) => list.find((a) => a.id === id)).filter((a): a is AppGroup => !!a),
        ...list.filter((a) => !a.pinId),
      ]);
      ipc.pins.reorder(order).catch(console.error);
    }
    setDrag(null);
  };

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
        onContextMenu={(e) => contextMenu(e)}
        data-reordering={drag?.active ?? false}
        onPointerMove={onPointerMove}
        onPointerUp={onPointerUp}
        onPointerCancel={() => setDrag(null)}
      >
        {items.map((item, i) => (
          <button
            key={item.key}
            className="dock-slot"
            style={{
              left: slotLefts[i] - frame.x,
              width: frame.slots[i],
              // The dragged pin rides under the pointer.
              transform:
                drag?.active && drag.key === item.key
                  ? `translateX(${drag.x - (slotLefts[i] + frame.slots[i] / 2)}px)`
                  : undefined,
            }}
            aria-label={item.label}
            data-dragging={drag?.active && drag.key === item.key}
            data-unavailable={item.app ? !item.app.available : false}
            data-launching={item.app ? item.app.id in launching : false}
            title={item.app && !item.app.available ? `${item.label} is not installed any more` : undefined}
            onPointerDown={(e) => onPointerDown(e, item)}
            onClick={() => {
              if (suppressClick.current) {
                suppressClick.current = false;
                return;
              }
              activate(item);
            }}
            onContextMenu={(e) => contextMenu(e, item)}
          >
            <span
              className="dock-icon"
              style={{ width: ICON, height: ICON, transform: `scale(${frame.scales[i]})` }}
            >
              {item.kind === "start" ? <StartGlyph /> : <AppIcon name={item.label} icon={item.app?.icon ?? null} />}
            </span>
            {item.kind === "app" &&
              (settings?.taskbarShowIndicators ?? true) &&
              ((item.app?.windows.length ?? 0) > 0 || (item.app && item.app.id in launching)) && (
                <span className="run-dot" data-many={(item.app?.windows.length ?? 0) > 1} />
              )}
          </button>
        ))}

        <div className="taskbar-right" style={{ left: cursor - frame.x + SECTION_GAP }}>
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

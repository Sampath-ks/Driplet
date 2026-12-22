// Driplet's glass context menus: what each one lists, and its size (the
// opener needs it to size the native window before the page loads).

import { ipc, type MenuKind } from "@/lib/ipc";

export const MENU_WIDTH = 248;
export const ITEM_HEIGHT = 32;
export const SEPARATOR_HEIGHT = 9;
export const HEADER_HEIGHT = 34;
export const MENU_PADDING = 6;

export type MenuEntry =
  | { kind: "item"; id: string; label: string; hint?: string; danger?: boolean }
  | { kind: "separator" }
  | { kind: "header"; label: string };

/** The app a right-clicked dock icon stands for. */
export interface AppTarget {
  id: string;
  exe: string;
  name: string;
  windows: number[];
  aumid: string | null;
  /** Set when the app is pinned. */
  pinId: string | null;
}

const sep = { kind: "separator" } as const;
const item = (id: string, label: string, extra: Partial<MenuEntry> = {}): MenuEntry =>
  ({ kind: "item", id, label, ...extra }) as MenuEntry;

export function menuEntries(kind: MenuKind, app?: AppTarget): MenuEntry[] {
  if (kind === "app" && app) {
    const running = app.windows.length > 0;
    const many = app.windows.length > 1;
    const entries: MenuEntry[] = [
      { kind: "header", label: app.name },
      running ? item("app-new", "New window") : item("app-open", "Open"),
      app.pinId ? item("app-unpin", "Unpin from taskbar") : item("app-pin", "Pin to taskbar"),
    ];
    if (running) {
      entries.push(
        sep,
        item("app-restore", many ? "Restore all windows" : "Restore"),
        item("app-minimize", many ? "Minimize all windows" : "Minimize"),
        item("app-maximize", "Maximize"),
        sep,
        item("app-close", many ? "Close all windows" : "Close window", { danger: true }),
      );
    }
    return entries;
  }
  return [
    item("open-settings", "Open Settings"),
    item("glass", "Customize Liquid Glass"),
    item("taskbar", "Taskbar Settings"),
    item("island", "Dynamic Island Settings"),
    item("performance", "Performance Settings"),
    sep,
    item("pin-file", "Pin an App…"),
    item("pin-import", "Import Windows Taskbar Pins"),
    sep,
    item("theme", "Change Theme"),
    item("reset-appearance", "Reset Appearance"),
    sep,
    item("restart", "Restart Interface"),
    item("exit", "Exit Application", { danger: true }),
  ];
}

export function menuHeight(entries: MenuEntry[]): number {
  return (
    MENU_PADDING * 2 +
    entries.reduce(
      (h, e) => h + (e.kind === "item" ? ITEM_HEIGHT : e.kind === "header" ? HEADER_HEIGHT : SEPARATOR_HEIGHT),
      0,
    )
  );
}

/** Opens a menu at a screen point (CSS px = physical px in these webviews). */
export function openMenu(screenX: number, screenY: number, kind: MenuKind, app?: AppTarget) {
  const entries = menuEntries(kind, app);
  const target = app ? JSON.stringify(app) : undefined;
  ipc.menu
    .open(Math.round(screenX), Math.round(screenY), MENU_WIDTH, menuHeight(entries), kind, target)
    .catch(console.error);
}

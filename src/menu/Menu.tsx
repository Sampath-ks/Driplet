// The glass context menu window (`?view=menu&kind=…&target=…`). The native
// window behind it carries the liquid glass (src-tauri/src/menu.rs); this
// page only draws the items. It closes on Esc, on a click outside and when
// it loses focus.

import { useEffect, useMemo, useState } from "react";
import { ipc, type MenuKind, type SettingsSection } from "@/lib/ipc";
import { useLive } from "@/state/live";
import { menuEntries, type AppTarget, type MenuEntry } from "./spec";

const params = new URLSearchParams(window.location.search);
const kind = (params.get("kind") ?? "shell") as MenuKind;
const app: AppTarget | undefined = (() => {
  try {
    const raw = params.get("target");
    return raw ? (JSON.parse(raw) as AppTarget) : undefined;
  } catch {
    return undefined;
  }
})();

const SECTIONS: Record<string, SettingsSection> = {
  "open-settings": "general",
  glass: "glass",
  taskbar: "taskbar",
  island: "island",
  performance: "performance",
  theme: "appearance",
};

async function run(id: string) {
  if (id in SECTIONS) return ipc.app.openSettings(SECTIONS[id]);
  switch (id) {
    case "reset-appearance": {
      await ipc.glassLab.dripletMaterial();
      const settings = useLive.getState().settings ?? (await ipc.settings.get());
      return ipc.settings.set({ ...settings, theme: "liquid-glass", appearance: "system" });
    }
    case "pin-file":
      return ipc.pins.addFile();
    case "pin-import":
      return ipc.pins.importWindows();
    case "restart":
      return ipc.app.restart();
    case "exit":
      return ipc.app.exit();
  }
  if (!app) return;
  switch (id) {
    case "app-open":
    case "app-new":
      // A pin starts through its own shortcut (arguments, profile, icon).
      return app.pinId ? ipc.pins.launch(app.pinId) : ipc.taskbar.launch(app.id, app.exe);
    case "app-pin":
      return ipc.pins.pin({ name: app.name, aumid: app.aumid, exe: app.exe || null });
    case "app-unpin":
      return app.pinId ? ipc.pins.unpin(app.pinId) : undefined;
    case "app-restore":
    case "app-minimize":
    case "app-maximize":
    case "app-close": {
      const command = id.slice(4) as "restore" | "minimize" | "maximize" | "close";
      await Promise.all(app.windows.map((hwnd) => ipc.taskbar.windowCommand(hwnd, command)));
    }
  }
}

export function Menu() {
  const entries = useMemo(() => menuEntries(kind, app), []);
  const items = entries.filter((e): e is Extract<MenuEntry, { kind: "item" }> => e.kind === "item");
  const [focus, setFocus] = useState(-1);

  const choose = (id: string) => {
    // Close first: the action may open a window that should get the focus.
    ipc.menu.close().catch(() => {});
    run(id).catch((e) => console.error(`menu action ${id}`, e));
  };

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") ipc.menu.close().catch(() => {});
      else if (e.key === "ArrowDown") setFocus((f) => (f + 1) % items.length);
      else if (e.key === "ArrowUp") setFocus((f) => (f <= 0 ? items.length - 1 : f - 1));
      else if (e.key === "Enter" && focus >= 0) choose(items[focus].id);
      else return;
      e.preventDefault();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [focus, items.length]);

  return (
    <div className="glass-menu" role="menu" onMouseLeave={() => setFocus(-1)}>
      {entries.map((entry, i) => {
        if (entry.kind === "separator") return <div key={i} className="glass-menu-sep" role="separator" />;
        if (entry.kind === "header") {
          return (
            <div key={i} className="glass-menu-header">
              {entry.label}
            </div>
          );
        }
        const index = items.indexOf(entry);
        return (
          <button
            key={entry.id}
            role="menuitem"
            className="glass-menu-item"
            data-focus={index === focus}
            data-danger={entry.danger ?? false}
            onMouseEnter={() => setFocus(index)}
            onClick={() => choose(entry.id)}
          >
            {entry.label}
          </button>
        );
      })}
    </div>
  );
}

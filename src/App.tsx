import { Island } from "./island/Island";
import { Taskbar } from "./taskbar/Taskbar";
import { GlassLab } from "./glasslab/GlassLab";
import { GlassLens } from "./glasslab/GlassLens";
import { useEffect } from "react";
import { Menu } from "./menu/Menu";
import { SettingsView } from "./settings/Settings";
import { useBackendSync } from "./state/useBackendSync";
import { useLive } from "./state/live";

// One bundle, several windows, picked by `?view=`: tauri.conf.json opens
// the taskbar with `?view=taskbar`; the Glass Lab opens `glasslab` and
// `glasslens` (see src-tauri/src/glasslab.rs).
const view = new URLSearchParams(window.location.search).get("view");
document.documentElement.dataset.view = view ?? "island";

/** Light / dark from Settings › General (System follows Windows). */
function useAppearance() {
  const appearance = useLive((s) => s.settings?.appearance ?? "system");
  useEffect(() => {
    const media = window.matchMedia("(prefers-color-scheme: light)");
    const apply = () => {
      const resolved = appearance === "system" ? (media.matches ? "light" : "dark") : appearance;
      document.documentElement.dataset.appearance = resolved;
    };
    apply();
    media.addEventListener("change", apply);
    return () => media.removeEventListener("change", apply);
  }, [appearance]);
}

/** Settings > General > Animations: off stops CSS motion and the island morph. */
function useMotionSetting() {
  const enabled = useLive((s) => s.settings?.animationsEnabled ?? true);
  useEffect(() => {
    document.documentElement.dataset.motion = enabled ? "on" : "off";
  }, [enabled]);
}

export function App() {
  useBackendSync();
  useAppearance();
  useMotionSetting();
  switch (view) {
    case "taskbar":
      return <Taskbar />;
    case "glasslab":
      return <GlassLab />;
    case "glasslens":
      return <GlassLens />;
    case "menu":
      return <Menu />;
    case "settings":
      return <SettingsView />;
    default:
      return <Island />;
  }
}

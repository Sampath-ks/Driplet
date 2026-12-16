import { Island } from "./island/Island";
import { Taskbar } from "./taskbar/Taskbar";
import { GlassLab } from "./glasslab/GlassLab";
import { GlassLens } from "./glasslab/GlassLens";
import { useBackendSync } from "./state/useBackendSync";

// One bundle, several windows, picked by `?view=`: tauri.conf.json opens
// the taskbar with `?view=taskbar`; the Glass Lab opens `glasslab` and
// `glasslens` (see src-tauri/src/glasslab.rs).
const view = new URLSearchParams(window.location.search).get("view");

export function App() {
  useBackendSync();
  switch (view) {
    case "taskbar":
      return <Taskbar />;
    case "glasslab":
      return <GlassLab />;
    case "glasslens":
      return <GlassLens />;
    default:
      return <Island />;
  }
}

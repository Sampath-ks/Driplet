import { Island } from "./island/Island";
import { Taskbar } from "./taskbar/Taskbar";
import { useBackendSync } from "./state/useBackendSync";

// One bundle, two windows: tauri.conf.json opens the taskbar window with
// `?view=taskbar`.
const view = new URLSearchParams(window.location.search).get("view");

export function App() {
  useBackendSync();
  return view === "taskbar" ? <Taskbar /> : <Island />;
}

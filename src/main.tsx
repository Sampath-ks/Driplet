import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { invoke } from "@tauri-apps/api/core";
import { App } from "./App";
import "./styles/tokens.css";
import "./styles/global.css";
import "./styles/island.css";
import "./styles/icons.css";
import "./styles/taskbar.css";
import "./styles/glasslab.css";
import "./styles/menu.css";
import "./styles/settings.css";

// Surface frontend errors in the `tauri dev` console.
const report = (message: string) => invoke("debug_log", { message }).catch(() => {});
window.addEventListener("error", (e) => report(`error: ${e.message} @ ${e.filename}:${e.lineno}`));
window.addEventListener("unhandledrejection", (e) => report(`unhandled: ${String(e.reason)}`));

// The overlays are not web pages: no browser context menu.
window.addEventListener("contextmenu", (e) => e.preventDefault());

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <App />
  </StrictMode>,
);

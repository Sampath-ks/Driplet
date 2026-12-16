// The lens window's page: fully transparent (the native glass underneath
// is the whole look); pressing anywhere drags the window.

import { getCurrentWindow } from "@tauri-apps/api/window";

export function GlassLens() {
  return (
    <div
      className="lens"
      onMouseDown={(e) => {
        if (e.button === 0) getCurrentWindow().startDragging().catch(console.error);
      }}
    >
      <span className="lens-label">drag me</span>
    </div>
  );
}

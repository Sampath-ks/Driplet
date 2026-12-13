// Placeholder for tabs whose backend is not built yet. It reads the
// backend catalog, so the note updates as soon as a feature lands.

import type { ComponentType } from "react";
import { useLive } from "@/state/live";

export function plannedPanel(title: string, ids: string[]): ComponentType {
  function PlannedPanel() {
    const catalog = useLive((s) => s.features);
    return (
      <div className="list-panel">
        <p className="empty">{title} is on the way.</p>
        <ul className="rows">
          {ids.map((id) => {
            const info = catalog.find((f) => f.id === id);
            return (
              <li key={id} className="row">
                <span className="row-main">{id}</span>
                <span className="muted">{info?.status ?? "planned"}</span>
              </li>
            );
          })}
        </ul>
      </div>
    );
  }
  return PlannedPanel;
}

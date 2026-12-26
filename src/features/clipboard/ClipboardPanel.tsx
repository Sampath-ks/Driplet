import { useState } from "react";
import { ipc } from "@/lib/ipc";
import { CloseIcon, PinIcon } from "@/lib/icons";
import { useLive } from "@/state/live";
import type { ClipKind } from "@/lib/types";

type Filter = "all" | "pinned" | ClipKind;
const FILTERS: Filter[] = ["all", "pinned", "text", "link"];

export function ClipboardPanel() {
  const items = useLive((s) => s.clipboard);
  const set = useLive((s) => s.set);
  const [filter, setFilter] = useState<Filter>("all");

  const shown = items.filter((i) =>
    filter === "all" ? true : filter === "pinned" ? i.pinned : i.kind === filter,
  );
  const update = (p: Promise<typeof items>) => p.then((clipboard) => set({ clipboard })).catch(console.error);

  return (
    <div className="list-panel">
      <div className="chips">
        {FILTERS.map((f) => (
          <button key={f} className="chip" aria-pressed={filter === f} onClick={() => setFilter(f)}>
            {f}
          </button>
        ))}
      </div>
      {shown.length === 0 ? (
        <p className="empty">Copy something and it lands here. History stays on this PC.</p>
      ) : (
        <ul className="rows">
          {shown.map((item) => (
            <li key={item.id} className="row">
              <button className="row-main" title="Copy again" onClick={() => ipc.clipboard.copy(item.id)}>
                {item.text}
              </button>
              <button
                className="icon-btn"
                aria-label={item.pinned ? "Unpin" : "Pin"}
                aria-pressed={item.pinned}
                onClick={() => update(ipc.clipboard.pin(item.id, !item.pinned))}
              >
                <PinIcon pinned={item.pinned} />
              </button>
              <button className="icon-btn" aria-label="Delete" onClick={() => update(ipc.clipboard.remove(item.id))}>
                <CloseIcon />
              </button>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}

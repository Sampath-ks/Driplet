// Short alerts: volume, mic, shelf and due reminders.

import { ipc } from "@/lib/ipc";
import { useLive } from "@/state/live";

export function PeekView() {
  const alert = useLive((s) => s.alert);
  const set = useLive((s) => s.set);
  const clearAlert = useLive((s) => s.clearAlert);
  if (!alert) return null;

  switch (alert.kind) {
    case "volume":
      return (
        <div className="peek">
          <span className="peek-icon">{alert.muted ? "🔇" : "🔊"}</span>
          <div className="meter">
            <div className="meter-fill" style={{ width: `${Math.round(alert.level * 100)}%` }} />
          </div>
          <span className="peek-meta tabular">{Math.round(alert.level * 100)}</span>
        </div>
      );
    case "mic":
      return (
        <div className="peek">
          <span className={`dot ${alert.muted ? "dot-muted" : "dot-live"}`} />
          <span className="peek-text">{alert.muted ? "Microphone muted everywhere" : "Microphone on"}</span>
        </div>
      );
    case "shelf":
      return (
        <div className="peek">
          <span className="peek-icon">📥</span>
          <span className="peek-text">
            {alert.count} {alert.count === 1 ? "item" : "items"} on the shelf
          </span>
        </div>
      );
    case "reminder": {
      const answer = (op: Promise<unknown>) =>
        op
          .then(() => ipc.reminders.list())
          .then((reminders) => set({ reminders }))
          .finally(clearAlert);
      return (
        <div className="peek">
          <span className="peek-icon">⏰</span>
          <span className="peek-text">{alert.reminder.text}</span>
          <button className="chip" onClick={() => answer(ipc.reminders.snooze(alert.reminder.id, 10))}>
            10 min
          </button>
          <button className="chip chip-primary" onClick={() => answer(ipc.reminders.done(alert.reminder.id))}>
            Done
          </button>
        </div>
      );
    }
  }
}

import { useState, type FormEvent } from "react";
import { ipc } from "@/lib/ipc";
import { formatRelative } from "@/lib/format";
import { CloseIcon } from "@/lib/icons";
import { useLive } from "@/state/live";
import type { Repeat } from "@/lib/types";

const QUICK_MINUTES = [5, 15, 30, 60];

export function RemindersPanel() {
  const reminders = useLive((s) => s.reminders);
  const set = useLive((s) => s.set);
  const [text, setText] = useState("");
  const [minutes, setMinutes] = useState(15);
  const [repeat, setRepeat] = useState<Repeat>("never");

  const add = (e: FormEvent) => {
    e.preventDefault();
    if (!text.trim()) return;
    ipc.reminders
      .add(text.trim(), Date.now() + minutes * 60_000, repeat)
      .then((list) => {
        set({ reminders: list });
        setText("");
      })
      .catch(console.error);
  };

  return (
    <div className="list-panel">
      <form className="reminder-form" onSubmit={add}>
        <input value={text} onChange={(e) => setText(e.target.value)} placeholder="Remind me to…" aria-label="Reminder" />
        <select value={minutes} onChange={(e) => setMinutes(Number(e.target.value))} aria-label="When">
          {QUICK_MINUTES.map((m) => (
            <option key={m} value={m}>
              in {m < 60 ? `${m} min` : `${m / 60} h`}
            </option>
          ))}
        </select>
        <select value={repeat} onChange={(e) => setRepeat(e.target.value as Repeat)} aria-label="Repeat">
          <option value="never">once</option>
          <option value="daily">daily</option>
          <option value="weekdays">weekdays</option>
          <option value="weekly">weekly</option>
        </select>
        <button className="chip chip-primary" type="submit">
          Add
        </button>
      </form>
      {reminders.length === 0 ? (
        <p className="empty">No reminders yet.</p>
      ) : (
        <ul className="rows">
          {reminders.map((r) => (
            <li key={r.id} className="row">
              <span className="row-main">{r.text}</span>
              <span className="muted">
                {formatRelative(r.dueAt)}
                {r.repeat !== "never" && ` · ${r.repeat}`}
              </span>
              <button className="icon-btn" aria-label="Delete" onClick={() => ipc.reminders.remove(r.id).then((l) => set({ reminders: l }))}>
                <CloseIcon />
              </button>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}

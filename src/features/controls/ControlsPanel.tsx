import { ipc } from "@/lib/ipc";
import { useLive } from "@/state/live";

// TODO(quick-settings): Wi-Fi, Bluetooth, brightness, night light, focus,
// power mode and capture tools; their backends are still planned.
const PLANNED_TOGGLES = ["Wi-Fi", "Bluetooth", "Night light", "Focus", "Power mode", "Screenshot"];

export function ControlsPanel() {
  const volume = useLive((s) => s.volume);
  const micMuted = useLive((s) => s.micMuted);
  const set = useLive((s) => s.set);

  const setLevel = (level: number) => {
    set({ volume: { level, muted: volume?.muted ?? false } });
    ipc.audio.setVolume(level).catch(console.error);
  };

  return (
    <div className="controls">
      <label className="slider-row">
        <span>{volume?.muted ? "🔇" : "🔊"}</span>
        <input
          type="range"
          min={0}
          max={100}
          value={Math.round((volume?.level ?? 0) * 100)}
          onChange={(e) => setLevel(Number(e.target.value) / 100)}
          aria-label="Volume"
        />
        <span className="tabular">{Math.round((volume?.level ?? 0) * 100)}</span>
      </label>

      <div className="toggle-grid">
        <button
          className="toggle"
          aria-pressed={micMuted}
          onClick={() => ipc.audio.setMicMuted(!micMuted).catch(console.error)}
        >
          <span>{micMuted ? "🎙️✕" : "🎙️"}</span>
          <span>{micMuted ? "Mic muted" : "Mic on"}</span>
          <small>Ctrl+Alt+M</small>
        </button>
        {PLANNED_TOGGLES.map((name) => (
          <button key={name} className="toggle" disabled title="Coming soon">
            <span>{name}</span>
            <small>soon</small>
          </button>
        ))}
      </div>
    </div>
  );
}

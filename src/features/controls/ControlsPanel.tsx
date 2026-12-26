// Quick controls: volume, brightness, output device, mic, focus timer,
// power mode and OBS. Every control drives the real Windows setting and
// follows changes made elsewhere through the live store.

import { useRef, type ReactNode, type WheelEvent } from "react";
import { ipc } from "@/lib/ipc";
import { useNow } from "@/lib/useNow";
import { CloseIcon, FocusIcon, MicIcon, OutputIcon, PowerIcon, RecordIcon, SpeakerIcon, SunIcon } from "@/lib/icons";
import type { PowerModeId } from "@/lib/types";
import { useLive } from "@/state/live";

const POWER_ORDER: PowerModeId[] = ["efficiency", "balanced", "performance"];
const POWER_LABEL: Record<string, string> = {
  efficiency: "Efficiency",
  balanced: "Balanced",
  performance: "Performance",
  custom: "Custom plan",
};
const FOCUS_DEFAULT_MIN = 25;
const WHEEL_STEP = 0.02;

const clamp01 = (v: number) => Math.min(1, Math.max(0, v));

/** Calls `fn` at most every `ms`, always delivering the last value. */
function useThrottled(fn: (v: number) => void, ms: number) {
  const last = useRef(0);
  const pending = useRef<number | null>(null);
  const timer = useRef<number | null>(null);
  return (v: number) => {
    const wait = last.current + ms - Date.now();
    if (wait <= 0) {
      last.current = Date.now();
      fn(v);
      return;
    }
    pending.current = v;
    if (timer.current === null) {
      timer.current = window.setTimeout(() => {
        timer.current = null;
        last.current = Date.now();
        if (pending.current !== null) fn(pending.current);
        pending.current = null;
      }, wait);
    }
  };
}

function LevelSlider(props: {
  label: string;
  icon: ReactNode;
  value: number;
  onChange: (v: number) => void;
  onIcon?: () => void;
  iconLabel?: string;
  dimmed?: boolean;
}) {
  const pct = Math.round(props.value * 100);
  const wheel = (e: WheelEvent) => props.onChange(clamp01(props.value + (e.deltaY < 0 ? WHEEL_STEP : -WHEEL_STEP)));
  return (
    <div className="level-row" onWheel={wheel} data-dimmed={props.dimmed ?? false}>
      {props.onIcon ? (
        <button className="level-icon" onClick={props.onIcon} aria-label={props.iconLabel}>
          {props.icon}
        </button>
      ) : (
        <span className="level-icon">{props.icon}</span>
      )}
      <div className="level-track">
        <div className="level-fill" style={{ transform: `scaleX(${props.value})` }} />
        <input
          type="range"
          min={0}
          max={100}
          value={pct}
          onChange={(e) => props.onChange(Number(e.target.value) / 100)}
          aria-label={props.label}
        />
      </div>
      <span className="level-value tabular">{pct}</span>
    </div>
  );
}

function Tile(props: { label: string; sub: string; icon: ReactNode; active?: boolean; disabled?: boolean; title?: string; onClick?: () => void; extra?: ReactNode }) {
  return (
    <div className="tile" data-active={props.active ?? false}>
      <button className="tile-main" disabled={props.disabled} title={props.title} onClick={props.onClick}>
        <span className="tile-icon">{props.icon}</span>
        <span className="tile-text">
          <span>{props.label}</span>
          <small>{props.sub}</small>
        </span>
      </button>
      {props.extra}
    </div>
  );
}

function clock(ms: number) {
  const total = Math.max(0, Math.round(ms / 1000));
  return `${Math.floor(total / 60)}:${String(total % 60).padStart(2, "0")}`;
}

export function ControlsPanel() {
  const volume = useLive((s) => s.volume);
  const micMuted = useLive((s) => s.micMuted);
  const brightness = useLive((s) => s.brightness);
  const outputs = useLive((s) => s.outputs);
  const power = useLive((s) => s.power);
  const focus = useLive((s) => s.focus);
  const obs = useLive((s) => s.obs);
  const set = useLive((s) => s.set);
  const now = useNow(focus?.phase === "running" ? 500 : 60_000);

  const sendVolume = useThrottled((level) => ipc.audio.setVolume(level).catch(console.error), 30);
  const setVolume = (level: number) => {
    set({ volume: { level, muted: volume?.muted ?? false } });
    sendVolume(level);
  };

  // WMI and DDC/CI are slow: send fewer, keep the last.
  const sendBrightness = useThrottled(
    (level) => ipc.brightness.set(level).then((b) => set({ brightness: b })).catch(console.error),
    90,
  );
  const setBrightness = (level: number) => {
    if (!brightness?.supported) return;
    set({ brightness: { ...brightness, level } });
    sendBrightness(level);
  };

  const remaining =
    focus?.phase === "running" && focus.endsAt ? Math.max(0, focus.endsAt - now) : (focus?.remainingMs ?? 0);
  const focusActive = focus?.phase === "running" || focus?.phase === "paused";
  const focusProgress = focusActive && focus!.durationMs > 0 ? 1 - remaining / focus!.durationMs : 0;
  const focusClick = () =>
    (focusActive ? ipc.focus.toggle() : ipc.focus.start(FOCUS_DEFAULT_MIN)).then((f) => set({ focus: f })).catch(console.error);

  const powerMode = power?.mode ?? "balanced";
  const nextPower = () => {
    const at = POWER_ORDER.indexOf(powerMode as PowerModeId);
    const next = POWER_ORDER[(at + 1) % POWER_ORDER.length];
    ipc.power.set(next).then((p) => set({ power: p })).catch(console.error);
  };

  const obsSub = !obs
    ? "Checking…"
    : obs.state === "connected"
      ? obs.recording
        ? obs.recordingPaused
          ? "Paused"
          : obs.recordingSince
            ? clock(now - obs.recordingSince)
            : "Recording"
        : obs.streaming
          ? "Streaming"
          : "Ready"
      : obs.state === "not-running"
        ? "Not running"
        : obs.state === "server-off"
          ? "WebSocket off"
          : obs.state === "needs-password"
            ? "Needs password"
            : "Wrong password";
  const obsConnected = obs?.state === "connected";

  return (
    <div className="controls">
      <LevelSlider
        label="Volume"
        icon={<SpeakerIcon level={volume?.level ?? 0} muted={volume?.muted ?? false} />}
        iconLabel={volume?.muted ? "Unmute" : "Mute"}
        onIcon={() => ipc.audio.setMuted(!(volume?.muted ?? false)).catch(console.error)}
        value={volume?.level ?? 0}
        dimmed={volume?.muted}
        onChange={setVolume}
      />
      {brightness?.supported ? (
        <LevelSlider label="Brightness" icon={<SunIcon level={brightness.level} />} value={brightness.level} onChange={setBrightness} />
      ) : (
        <div className="level-row level-unsupported">
          <span className="level-icon">
            <SunIcon level={0} />
          </span>
          <span className="tile-text">
            <small>{brightness ? "This display's brightness can't be set from Windows" : "Reading brightness…"}</small>
          </span>
        </div>
      )}

      {outputs.length > 1 && (
        <div className="output-list" role="radiogroup" aria-label="Audio output">
          {outputs.map((o) => (
            <button
              key={o.id}
              role="radio"
              aria-checked={o.isDefault}
              className="output"
              title={o.name}
              onClick={() => !o.isDefault && ipc.audio.setOutput(o.id).catch(console.error)}
            >
              <OutputIcon kind={o.kind} size={16} />
              <span>{o.name}</span>
            </button>
          ))}
        </div>
      )}

      <div className="tile-grid">
        <Tile
          label={micMuted ? "Mic muted" : "Mic on"}
          sub="Ctrl+Alt+M"
          icon={<MicIcon muted={micMuted} />}
          active={micMuted}
          onClick={() => ipc.audio.setMicMuted(!micMuted).catch(console.error)}
        />
        <Tile
          label="Focus"
          sub={focusActive ? `${clock(remaining)}${focus?.phase === "paused" ? " paused" : ""}` : focus?.phase === "done" ? "Done" : `${FOCUS_DEFAULT_MIN} min`}
          icon={<FocusIcon progress={focusProgress} />}
          active={focus?.phase === "running"}
          title={focusActive ? (focus?.phase === "paused" ? "Resume" : "Pause") : `Start ${FOCUS_DEFAULT_MIN} minutes`}
          onClick={focusClick}
          extra={
            (focusActive || focus?.phase === "done") && (
              <button className="tile-x" aria-label="Stop focus timer" onClick={() => ipc.focus.stop().then((f) => set({ focus: f }))}>
                <CloseIcon size={12} />
              </button>
            )
          }
        />
        <Tile
          label="Power"
          sub={power?.supported === false ? "Not available" : POWER_LABEL[powerMode] ?? powerMode}
          icon={<PowerIcon mode={powerMode} />}
          disabled={power?.supported === false}
          title="Switch power mode"
          onClick={nextPower}
        />
        <Tile
          label={obsConnected && obs?.recording ? "Stop" : "Record"}
          sub={obsSub}
          icon={<RecordIcon recording={obs?.recording ?? false} />}
          active={obs?.recording}
          disabled={!obsConnected}
          title={obsConnected ? "OBS recording" : "Start OBS and turn on its WebSocket server (Tools > WebSocket Server Settings)"}
          onClick={() => ipc.obs.toggleRecord().catch(console.error)}
        />
      </div>
    </div>
  );
}

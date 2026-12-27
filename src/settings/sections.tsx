// Settings sections added for the brief's §11 layout: Appearance, Widgets,
// Motion, Notifications, Audio and Display, Advanced and About. Every
// control writes a real setting or drives the real Windows feature.

import { useEffect, useRef, useState } from "react";
import { ipc } from "@/lib/ipc";
import { OutputIcon } from "@/lib/icons";
import { SPRINGS, motionOff } from "@/lib/motion";
import { settle, spring, step } from "@/lib/spring";
import type { ObsStatus, PowerModeId, Settings } from "@/lib/types";
import { useLive } from "@/state/live";
import { Card, Range, Row, Segmented, Stat, Toggle } from "./controls";

export type SectionProps = { s: Settings; write: (patch: Partial<Settings>) => void };

// --------------------------------------------------------------- Appearance

const THEMES: { value: Settings["theme"]; label: string }[] = [
  { value: "liquid-glass", label: "Liquid Glass" },
  { value: "black", label: "Black" },
  { value: "graphite", label: "Graphite" },
  { value: "acrylic", label: "Acrylic" },
  { value: "soft", label: "Soft" },
];

export function Appearance({ s, write }: SectionProps) {
  return (
    <>
      <Card title="Island theme" footer="Liquid Glass refracts what is behind the island; the others are solid surfaces.">
        <div className="theme-picker" role="radiogroup" aria-label="Island theme">
          {THEMES.map((t) => (
            <button
              key={t.value}
              role="radio"
              aria-checked={s.theme === t.value}
              className={`theme-swatch theme-${t.value}`}
              onClick={() => write({ theme: t.value })}
            >
              <span className="theme-capsule" />
              <span>{t.label}</span>
            </button>
          ))}
        </div>
      </Card>
      <Card title="Colours">
        <Segmented
          label="Light or dark"
          value={s.appearance}
          options={[
            { value: "system", label: "System" },
            { value: "light", label: "Light" },
            { value: "dark", label: "Dark" },
          ]}
          onChange={(v) => write({ appearance: v })}
        />
      </Card>
      <Card title="Placement">
        <Segmented
          label="Island position"
          value={s.placement === "island" ? "island" : "notch"}
          options={[
            { value: "notch", label: "Notch (touches the top)" },
            { value: "island", label: "Floating" },
          ]}
          onChange={(v) => write({ placement: v })}
        />
      </Card>
    </>
  );
}

// ------------------------------------------------------------------ Widgets

const OBS_STATE_TEXT: Record<ObsStatus["state"], string> = {
  "not-running": "OBS Studio is not running",
  "server-off": "OBS is running; turn on Tools > WebSocket Server Settings > Enable",
  "needs-password": "OBS asks for its WebSocket password",
  "auth-failed": "OBS rejected the saved password",
  connected: "Connected",
};

/** OBS WebSocket password (kept encrypted for this Windows user) and live status. */
function ObsConnection() {
  const status = useLive((st) => st.obs);
  const [saved, setSaved] = useState(false);
  const [password, setPassword] = useState("");

  useEffect(() => {
    ipc.obs.hasPassword().then(setSaved).catch(console.error);
  }, []);

  const save = (value: string) =>
    ipc.obs
      .setPassword(value)
      .then(() => {
        setSaved(value.length > 0);
        setPassword("");
      })
      .catch(console.error);

  return (
    <Card title="OBS Studio" footer="The password stays on this PC, encrypted for your Windows account. Find it in OBS under Tools > WebSocket Server Settings > Show Connect Info.">
      <Row label="Status" hint={status ? OBS_STATE_TEXT[status.state] : "Checking…"}>
        <span className={`obs-dot obs-${status?.state ?? "not-running"}`} aria-hidden />
      </Row>
      <Row label="WebSocket password" hint={saved ? "A password is saved" : "Leave empty if authentication is off in OBS"}>
        <input
          className="settings-input"
          type="password"
          value={password}
          placeholder={saved ? "••••••••" : ""}
          autoComplete="off"
          aria-label="OBS WebSocket password"
          onChange={(e) => setPassword(e.target.value)}
          onKeyDown={(e) => e.key === "Enter" && password && save(password)}
        />
        <button className="settings-btn" disabled={!password} onClick={() => save(password)}>
          Save
        </button>
        {saved && (
          <button className="settings-btn" onClick={() => save("")}>
            Forget
          </button>
        )}
      </Row>
    </Card>
  );
}

export function Widgets({ s, write }: SectionProps) {
  return (
    <>
      <Card title="Clipboard">
        <Range
          label="History length"
          hint="Older items drop off; pinned items always stay"
          min={20}
          max={500}
          step={10}
          value={s.clipboardHistoryLimit}
          onChange={(v) => write({ clipboardHistoryLimit: v })}
        />
      </Card>
      <ObsConnection />
    </>
  );
}

// ------------------------------------------------------------------- Motion

/** A small island that morphs between pill and card with the real springs. */
function MotionPreview({ enabled }: { enabled: boolean }) {
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const w = spring(120);
    const h = spring(24);
    let open = false;
    let raf = 0;
    let last = performance.now();
    const flip = window.setInterval(() => {
      open = !open;
      w.target = open ? 220 : 120;
      h.target = open ? 96 : 24;
    }, 1600);
    const frame = (now: number) => {
      const dt = Math.min(0.05, (now - last) / 1000);
      last = now;
      if (!enabled || motionOff()) {
        settle(w);
        settle(h);
      } else {
        step(w, dt, SPRINGS.shape.omega, SPRINGS.shape.zeta);
        step(h, dt, SPRINGS.shape.omega, SPRINGS.shape.zeta);
      }
      const el = ref.current;
      if (el) {
        el.style.width = `${w.value}px`;
        el.style.height = `${h.value}px`;
        el.style.borderRadius = `${Math.min(h.value / 2, 30)}px`;
      }
      raf = requestAnimationFrame(frame);
    };
    raf = requestAnimationFrame(frame);
    return () => {
      window.clearInterval(flip);
      cancelAnimationFrame(raf);
    };
  }, [enabled]);
  return (
    <div className="motion-stage" aria-hidden>
      <div ref={ref} className="motion-island" />
    </div>
  );
}

export function Motion({ s, write }: SectionProps) {
  const reduced = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  return (
    <>
      <Card title="Preview" footer="The island morphs with these springs: one surface, a touch of overshoot, no bounce.">
        <MotionPreview enabled={s.animationsEnabled} />
      </Card>
      <Card title="Animations">
        <Toggle
          label="Animations"
          hint="Off: the island, taskbar and every control jump straight to their new state"
          value={s.animationsEnabled}
          onChange={(v) => write({ animationsEnabled: v })}
        />
        <Stat label="Windows animation effects" value={reduced ? "Off (Driplet follows it)" : "On"} />
      </Card>
    </>
  );
}

// ------------------------------------------------------------ Notifications

export function Notifications({ s, write }: SectionProps) {
  return (
    <>
      <Card title="Island alerts" footer="The island peeks open for a moment, then returns to its idle shape.">
        <Toggle label="Volume changes" hint="Volume keys, the mixer and Driplet all count" value={s.islandVolumePopup} onChange={(v) => write({ islandVolumePopup: v })} />
        <Toggle label="Brightness changes" value={s.islandBrightnessPopup} onChange={(v) => write({ islandBrightnessPopup: v })} />
        <Stat label="Due reminders" value="Always shown until answered" />
        <Stat label="Focus timer finished" value="Always shown" />
      </Card>
      <Card
        title="Windows notifications"
        footer="Mirroring app notifications into the island needs Windows' notification listener, which only packaged apps may use. It arrives with Driplet's packaged build."
      >
        <Stat label="App notifications in the island" value="Not available yet" />
      </Card>
    </>
  );
}

// -------------------------------------------------------- Audio and Display

const POWER_OPTIONS: { value: PowerModeId; label: string }[] = [
  { value: "efficiency", label: "Efficiency" },
  { value: "balanced", label: "Balanced" },
  { value: "performance", label: "Performance" },
];

export function AudioDisplay({ s }: SectionProps) {
  const outputs = useLive((st) => st.outputs);
  const volume = useLive((st) => st.volume);
  const brightness = useLive((st) => st.brightness);
  const power = useLive((st) => st.power);
  const micMuted = useLive((st) => st.micMuted);
  const set = useLive((st) => st.set);

  return (
    <>
      <Card title="Sound">
        <Range
          label="Volume"
          unit="%"
          min={0}
          max={100}
          step={1}
          value={Math.round((volume?.level ?? 0) * 100)}
          onChange={(v) => {
            set({ volume: { level: v / 100, muted: volume?.muted ?? false } });
            ipc.audio.setVolume(v / 100).catch(console.error);
          }}
        />
        <Toggle label="Mute" value={volume?.muted ?? false} onChange={(v) => ipc.audio.setMuted(v).catch(console.error)} />
        <Toggle
          label="Mute every microphone"
          hint={`Shortcut: ${s.micMuteHotkey}`}
          value={micMuted}
          onChange={(v) => ipc.audio.setMicMuted(v).catch(console.error)}
        />
      </Card>
      <Card title="Output device" footer="Switching sets the Windows default for media, system sounds and calls.">
        {outputs.length === 0 && <p className="settings-muted">No audio outputs found.</p>}
        <div className="output-rows" role="radiogroup" aria-label="Output device">
          {outputs.map((o) => (
            <button
              key={o.id}
              role="radio"
              aria-checked={o.isDefault}
              className="output-row"
              onClick={() => !o.isDefault && ipc.audio.setOutput(o.id).catch(console.error)}
            >
              <OutputIcon kind={o.kind} size={16} />
              <span>{o.name}</span>
            </button>
          ))}
        </div>
      </Card>
      <Card title="Display">
        {brightness?.supported ? (
          <Range
            label="Brightness"
            hint={brightness.source === "external" ? "External monitor (DDC/CI)" : "Built-in display"}
            unit="%"
            min={0}
            max={100}
            step={1}
            value={Math.round(brightness.level * 100)}
            onChange={(v) => {
              set({ brightness: { ...brightness, level: v / 100 } });
              ipc.brightness.set(v / 100).catch(console.error);
            }}
          />
        ) : (
          <Stat label="Brightness" value={brightness ? "This display can't be dimmed from Windows" : "Reading…"} />
        )}
      </Card>
      <Card title="Power">
        {power?.supported === false ? (
          <Stat label="Power mode" value="Not available on this PC" />
        ) : (
          <Segmented
            label="Power mode"
            value={(power?.mode ?? "balanced") as PowerModeId}
            options={POWER_OPTIONS}
            onChange={(v) => ipc.power.set(v).then((p) => set({ power: p })).catch(console.error)}
          />
        )}
      </Card>
    </>
  );
}

// ----------------------------------------------------------------- Advanced

export function Advanced({ onFactoryReset }: { onFactoryReset: () => void }) {
  const [note, setNote] = useState<string | null>(null);
  return (
    <>
      <Card title="Troubleshooting" footer={note ?? "The report stays on this PC; you decide whether to share it."}>
        <Row label="Diagnostic report" hint="Versions, Windows build, settings, glass state and pins in a text file">
          <button
            className="settings-btn"
            onClick={() => ipc.app.saveDiagnostics().then((path) => setNote(`Saved ${path}`), (e) => setNote(`Could not save: ${e}`))}
          >
            Save…
          </button>
        </Row>
        <Row label="Data folder" hint="Settings, pins, reminders and reports">
          <button className="settings-btn" onClick={() => ipc.app.openDataFolder().catch(console.error)}>
            Open
          </button>
        </Row>
        <Row label="Restart interface" hint="Relaunches Driplet; the Windows taskbar returns meanwhile">
          <button className="settings-btn" onClick={() => ipc.app.restart().catch(console.error)}>
            Restart
          </button>
        </Row>
      </Card>
      <Card title="Reset">
        <Row label="Factory reset" hint="Every setting and the glass material back to Driplet's defaults">
          <button className="settings-btn danger" onClick={onFactoryReset}>
            Reset all…
          </button>
        </Row>
      </Card>
    </>
  );
}

// -------------------------------------------------------------------- About

export function About() {
  const [info, setInfo] = useState<Awaited<ReturnType<typeof ipc.app.about>> | null>(null);
  useEffect(() => {
    ipc.app.about().then(setInfo).catch(console.error);
  }, []);
  return (
    <>
      <Card title="Driplet">
        <Stat label="Version" value={info?.version ?? "…"} />
        <Stat label="Windows" value={info?.windows ?? "…"} />
        <Stat label="WebView2" value={info?.webview ?? "…"} />
        <Stat label="Data folder" value={info?.dataDir ?? "…"} />
      </Card>
      <Card title="Open-source components">
        <Stat label="liquid-glass" value="MIT License" />
        <Stat label="Tauri" value="MIT / Apache-2.0" />
        <Stat label="React" value="MIT License" />
      </Card>
    </>
  );
}

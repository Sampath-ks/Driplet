// The Settings window (`?view=settings&section=…`): one place for every
// option. Every control writes straight to the backend (settings.json or
// the shared glass material), so the island, the taskbar and this page all
// update live, with no restart.

import { useCallback, useEffect, useRef, useState, type ReactNode } from "react";
import { listen } from "@tauri-apps/api/event";
import { ipc, type SettingsSection } from "@/lib/ipc";
import type { AppGroup, GlassMaterial, GlassQualityStatus, ObsStatus, Settings } from "@/lib/types";
import { useLive } from "@/state/live";
import { GROUPS, NAMED_PRESETS, fromHex, matchesPreset, toHex } from "@/glasslab/material";
import { Gradient, MediaTile, MovingShapes, ScrollingText } from "@/glasslab/TestStage";
import { FpsMeter } from "@/glasslab/FpsMeter";

const SECTIONS: { id: SettingsSection; label: string; icon: ReactNode; tint: string }[] = [
  { id: "general", label: "General", tint: "#8e8e93", icon: <path d="M12 15a3 3 0 1 0 0-6 3 3 0 0 0 0 6zM19 12l2-1-1-3-2 .3-1.3-1.3L17 5l-3-1-1 2h-2L10 4 7 5l.3 2L6 8.3 4 8l-1 3 2 1v0l-2 1 1 3 2-.3L7.3 17 7 19l3 1 1-2h2l1 2 3-1-.3-2 1.3-1.3 2 .3 1-3z" /> },
  { id: "glass", label: "Liquid Glass", tint: "#0a84ff", icon: <path d="M12 3c3.5 4.2 6 7.6 6 10.6a6 6 0 0 1-12 0C6 10.6 8.5 7.2 12 3z" /> },
  { id: "water", label: "Water", tint: "#30b0c7", icon: <path d="M2 14c2.5 0 2.5-2 5-2s2.5 2 5 2 2.5-2 5-2 2.5 2 5 2M2 19c2.5 0 2.5-2 5-2s2.5 2 5 2 2.5-2 5-2 2.5 2 5 2" /> },
  { id: "taskbar", label: "Taskbar", tint: "#5e5ce6", icon: <path d="M3 17h18v3H3zM6 17V9M10 17V6M14 17v-5M18 17V8" /> },
  { id: "island", label: "Dynamic Island", tint: "#636366", icon: <rect x="4" y="8" width="16" height="8" rx="4" /> },
  { id: "performance", label: "Performance", tint: "#ff9f0a", icon: <path d="M13 2 4 14h7l-1 8 9-12h-7z" /> },
];

/** Settings keys each section owns, for its "Reset section" button. */
const SECTION_KEYS: Partial<Record<SettingsSection, (keyof Settings)[]>> = {
  general: ["launchAtLogin", "taskbarMode", "islandEnabled", "animationsEnabled", "appearance", "screenshotVisible"],
  water: ["waterEnabled", "waterMaxDisplacement", "waterRadius", "waterPeriod", "waterDamping", "waterCornerSensitivity"],
  taskbar: [
    "taskbarVisibility", "taskbarHideDelayMs", "taskbarRevealMs", "taskbarShowTray", "taskbarShowMedia",
    "taskbarShowClock", "taskbarShowIndicators",
  ],
  island: [
    "compactWidth", "compactHeight", "cornerRadius", "lineWidth", "lineThickness", "expandedWidth",
    "expandedHeight", "expandedRadius", "hoverOpenDelayMs", "hoverOnly", "islandAppAware", "hideInFullscreen", "islandVolumePopup", "islandBrightnessPopup", "lyricsEnabled",
    "gameStripEnabled",
  ],
  performance: ["glassQuality", "showDiagnostics"],
};

const WRITE_INTERVAL_MS = 60;

/** Live, throttled writes: the newest value reaches the backend ≤ 60 ms later. */
function useSettingsWriter() {
  const pending = useRef<Settings | null>(null);
  const timer = useRef(0);
  return useCallback((patch: Partial<Settings>) => {
    const base = pending.current ?? useLive.getState().settings;
    if (!base) return;
    const next = { ...base, ...patch };
    pending.current = next;
    useLive.getState().set({ settings: next });
    if (timer.current) return;
    timer.current = window.setTimeout(() => {
      timer.current = 0;
      const value = pending.current;
      pending.current = null;
      if (value) ipc.settings.set(value).catch(console.error);
    }, WRITE_INTERVAL_MS);
  }, []);
}

const initialSection = (new URLSearchParams(window.location.search).get("section") ?? "general") as SettingsSection;

export function SettingsView() {
  const [section, setSection] = useState<SettingsSection>(initialSection);
  const settings = useLive((s) => s.settings);
  const write = useSettingsWriter();
  const [defaults, setDefaults] = useState<Settings | null>(null);

  useEffect(() => {
    ipc.settings.defaults().then(setDefaults).catch(console.error);
    const unlisten = listen<SettingsSection>("settings://section", (e) => setSection(e.payload));
    return () => {
      unlisten.then((f) => f());
    };
  }, []);

  const resetSection = () => {
    const keys = SECTION_KEYS[section];
    if (!defaults || !keys) return;
    write(Object.fromEntries(keys.map((k) => [k, defaults[k]])) as Partial<Settings>);
  };

  const factoryReset = async () => {
    if (!defaults) return;
    if (!window.confirm("Reset every Driplet setting and the glass material to factory values?")) return;
    write(defaults);
    await ipc.glassLab.dripletMaterial().catch(console.error);
  };

  const current = SECTIONS.find((s) => s.id === section)!;

  return (
    <div className="settings">
      <nav className="settings-sidebar">
        <div className="settings-brand">Driplet</div>
        {SECTIONS.map((s) => (
          <button key={s.id} className="settings-nav" aria-current={s.id === section} onClick={() => setSection(s.id)}>
            <span className="settings-nav-icon" style={{ background: s.tint }}>
              <svg viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="#fff" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
                {s.icon}
              </svg>
            </span>
            {s.label}
          </button>
        ))}
      </nav>

      <main className="settings-main">
        <header className="settings-head">
          <h1>{current.label}</h1>
          {SECTION_KEYS[section] && (
            <button className="settings-link" onClick={resetSection} disabled={!defaults}>
              Reset section
            </button>
          )}
        </header>

        {!settings ? (
          <p className="settings-muted">Loading…</p>
        ) : (
          <>
            {section === "general" && <General s={settings} write={write} onFactoryReset={factoryReset} />}
            {section === "glass" && <Glass />}
            {section === "water" && <Water s={settings} write={write} />}
            {section === "taskbar" && <TaskbarSection s={settings} write={write} />}
            {section === "island" && <IslandSection s={settings} write={write} />}
            {section === "performance" && <Performance s={settings} write={write} />}
          </>
        )}
      </main>
    </div>
  );
}

type SectionProps = { s: Settings; write: (patch: Partial<Settings>) => void };

// ------------------------------------------------------------------ General

function General({ s, write, onFactoryReset }: SectionProps & { onFactoryReset: () => void }) {
  return (
    <>
      <Card title="Startup">
        <Toggle label="Launch at login" hint="Start Driplet when you sign in to Windows" value={s.launchAtLogin} onChange={(v) => write({ launchAtLogin: v })} />
      </Card>
      <Card title="Components">
        <Toggle label="Liquid Glass taskbar" hint="Replaces the Windows taskbar while on" value={s.taskbarMode} onChange={(v) => write({ taskbarMode: v })} />
        <Toggle label="Dynamic Island" value={s.islandEnabled} onChange={(v) => write({ islandEnabled: v })} />
      </Card>
      <Card title="Appearance">
        <Segmented
          label="Theme"
          value={s.appearance}
          options={[
            { value: "system", label: "System" },
            { value: "light", label: "Light" },
            { value: "dark", label: "Dark" },
          ]}
          onChange={(v) => write({ appearance: v })}
        />
        <Toggle label="Animations" hint="Off: the island and taskbar jump straight to each state" value={s.animationsEnabled} onChange={(v) => write({ animationsEnabled: v })} />
      </Card>
      <Card title="Capture">
        <Toggle
          label="Show in screenshots"
          hint="PrtSc and Win+Shift+S include the island and taskbar. Off: they are left out of every capture."
          value={s.screenshotVisible}
          onChange={(v) => write({ screenshotVisible: v })}
        />
      </Card>
      <ObsConnection />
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

// ------------------------------------------------------------- Liquid Glass

function Glass() {
  const [material, setMaterial] = useState<GlassMaterial | null>(null);
  const [apple, setApple] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const settings = useLive((s) => s.settings);
  const write = useSettingsWriter();
  const pending = useRef<GlassMaterial | null>(null);
  const timer = useRef(0);

  // The floating lens (real native glass) sits over this page's stage.
  // Opened after a short delay and cancelled on cleanup: an open → close →
  // open burst (React StrictMode, fast section switching) raced the native
  // window's creation against its destruction and hung the page's IPC.
  useEffect(() => {
    ipc.glassLab.getMaterial().then(setMaterial).catch((e) => setError(`Glass material unavailable: ${e}`));
    const timer = window.setTimeout(() => {
      ipc.glassLab.resetLens().catch((e) => setError(`Lens: ${e}`));
    }, 250);
    return () => {
      window.clearTimeout(timer);
      ipc.app.closeSettingsLens().catch(() => {});
    };
  }, []);

  const push = (next: GlassMaterial) => {
    setMaterial(next);
    setApple(false);
    pending.current = next;
    if (timer.current) return;
    timer.current = window.setTimeout(() => {
      timer.current = 0;
      if (pending.current) ipc.glassLab.setMaterial(pending.current).catch(console.error);
    }, WRITE_INTERVAL_MS);
  };
  const update = (patch: Partial<GlassMaterial>) => material && push({ ...material, ...patch });

  const appleGlass = () =>
    ipc.glassLab.dripletMaterial().then((m) => {
      setMaterial(m);
      setApple(true);
    }, console.error);

  if (!material) return <p className="settings-muted">{error ?? "Loading material…"}</p>;
  const active = apple ? "Apple Liquid Glass" : (NAMED_PRESETS.find((p) => matchesPreset(material, p))?.name ?? "Custom");

  return (
    <div className="settings-glass">
      <div className="settings-stage">
        <ScrollingText dark={false} speed={15} />
        <Gradient speed={15} />
        <MovingShapes speed={15} />
        <MediaTile />
        <button className="settings-btn stage-lens" onClick={() => ipc.glassLab.resetLens().catch(console.error)}>
          Bring lens here
        </button>
      </div>

      <div className="settings-glass-controls">
        <Card title="Preset">
          <div className="settings-chips">
            <button className="settings-chip" aria-pressed={active === "Apple Liquid Glass"} onClick={appleGlass}>
              Apple Liquid Glass
            </button>
            {NAMED_PRESETS.map((p) => (
              <button key={p.name} className="settings-chip" title={p.hint} aria-pressed={active === p.name} onClick={() => update(p.values)}>
                {p.name}
              </button>
            ))}
            <span className="settings-chip" aria-pressed={active === "Custom"} aria-disabled>
              Custom
            </span>
          </div>
          <Row label="Tint colour">
            <input type="color" value={toHex(material.tintColor)} onChange={(e) => update({ tintColor: fromHex(e.target.value) })} />
          </Row>
          {settings && (
            <Segmented
              label="Rendering quality"
              value={settings.glassQuality}
              options={[
                { value: "auto", label: "Auto" },
                { value: "high", label: "High" },
                { value: "battery-saver", label: "Battery Saver" },
              ]}
              onChange={(v) => write({ glassQuality: v })}
            />
          )}
        </Card>
        {GROUPS.map((group) => (
          <Card key={group.title} title={group.title}>
            {group.sliders.map((spec) => (
              <Range
                key={spec.key}
                label={spec.label}
                hint={spec.hint}
                min={spec.min}
                max={spec.max}
                step={spec.step}
                value={material[spec.key]}
                onChange={(v) => update({ [spec.key]: v })}
              />
            ))}
          </Card>
        ))}
      </div>
    </div>
  );
}

// -------------------------------------------------------------------- Water

function Water({ s, write }: SectionProps) {
  return (
    <>
      <Card title="Water deformation" footer="The taskbar's top edge swells gently under the pointer, only while the pointer is on the visible glass.">
        <Toggle label="Enable water" value={s.waterEnabled} onChange={(v) => write({ waterEnabled: v })} />
        <Range label="Wave height" unit="px" hint="How far the glass swells above the bar" min={0} max={24} step={0.5} value={s.waterMaxDisplacement} onChange={(v) => write({ waterMaxDisplacement: v })} />
        <Range label="Radius" unit="px" hint="How wide the swell spreads around the pointer" min={50} max={220} step={1} value={s.waterRadius} onChange={(v) => write({ waterRadius: v })} />
        <Range label="Speed" unit="s" hint="Spring period: lower follows the pointer faster" min={0.15} max={0.8} step={0.01} value={s.waterPeriod} onChange={(v) => write({ waterPeriod: v })} />
        <Range label="Damping" hint="1 = settles with no wobble; lower ripples a little" min={0.6} max={1.2} step={0.01} value={s.waterDamping} onChange={(v) => write({ waterDamping: v })} />
        <Range label="Corner sensitivity" hint="How still the rounded ends stay: 1 = they never move" min={0} max={1} step={0.01} value={s.waterCornerSensitivity} onChange={(v) => write({ waterCornerSensitivity: v })} />
      </Card>
    </>
  );
}

// ------------------------------------------------------------------ Taskbar

function TaskbarSection({ s, write }: SectionProps) {
  return (
    <>
      <Card title="Visibility" footer="Smart: shown on the desktop, hidden while an app is in front. Touch the bottom edge of the screen to reveal it.">
        <Segmented
          label="Mode"
          value={s.taskbarVisibility}
          options={[
            { value: "smart", label: "Smart" },
            { value: "always", label: "Always visible" },
            { value: "auto-hide", label: "Always auto-hide" },
          ]}
          onChange={(v) => write({ taskbarVisibility: v })}
        />
        <Range label="Hide delay" unit="ms" min={0} max={2000} step={10} value={s.taskbarHideDelayMs} onChange={(v) => write({ taskbarHideDelayMs: v })} />
        <Range label="Slide duration" unit="ms" hint="Reveal and hide animation" min={120} max={500} step={5} value={s.taskbarRevealMs} onChange={(v) => write({ taskbarRevealMs: v })} />
      </Card>
      <PinnedApps />
      <Card title="Show">
        <Toggle label="System tray" hint="Hidden icons, language, Wi-Fi, volume and battery" value={s.taskbarShowTray} onChange={(v) => write({ taskbarShowTray: v })} />
        <Toggle label="Media controls" value={s.taskbarShowMedia} onChange={(v) => write({ taskbarShowMedia: v })} />
        <Toggle label="Clock and date" value={s.taskbarShowClock} onChange={(v) => write({ taskbarShowClock: v })} />
        <Toggle label="Running indicators" value={s.taskbarShowIndicators} onChange={(v) => write({ taskbarShowIndicators: v })} />
      </Card>
      <Card title="Windows">
        <Row label="Windows taskbar settings" hint="Tray icon visibility and other native options">
          <button className="settings-btn" onClick={() => ipc.shell.action("tray-settings").catch(console.error)}>
            Open
          </button>
        </Row>
      </Card>
    </>
  );
}

const OBS_STATE_TEXT: Record<ObsStatus["state"], string> = {
  "not-running": "OBS Studio is not running",
  "server-off": "OBS is running; turn on Tools > WebSocket Server Settings > Enable",
  "needs-password": "OBS asks for its WebSocket password",
  "auth-failed": "OBS rejected the saved password",
  connected: "Connected",
};

/** OBS WebSocket password (kept encrypted for this Windows user) and live status. */
function ObsConnection() {
  const [status, setStatus] = useState<ObsStatus | null>(null);
  const [saved, setSaved] = useState(false);
  const [password, setPassword] = useState("");

  useEffect(() => {
    ipc.obs.status().then(setStatus).catch(console.error);
    ipc.obs.hasPassword().then(setSaved).catch(console.error);
    const unlisten = listen<ObsStatus>("obs://status", (e) => setStatus(e.payload));
    return () => {
      unlisten.then((f) => f());
    };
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
      <Row label="Status" hint={status ? OBS_STATE_TEXT[status.state] : "Checking…"}>
        <span className={`obs-dot obs-${status?.state ?? "not-running"}`} aria-hidden />
      </Row>
      <Row label="WebSocket password" hint={saved ? "A password is saved" : "Leave empty if authentication is off in OBS"}>
        <input
          className="settings-input"
          type="password"
          value={password}
          placeholder={saved ? "••••••••" : ""}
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

/** The taskbar's pins: order, unpin, add, import from Windows. Pins also
 *  change from the taskbar itself (drag, right-click), so the list follows
 *  `pins://changed`. */
function PinnedApps() {
  const [pins, setPins] = useState<AppGroup[]>([]);
  const [note, setNote] = useState<string | null>(null);

  useEffect(() => {
    const load = () =>
      ipc.taskbar
        .items()
        .then((items) => setPins(items.filter((i) => i.pinId)))
        .catch(console.error);
    load();
    const unlisten = listen("pins://changed", load);
    return () => {
      unlisten.then((f) => f());
    };
  }, []);

  const move = (index: number, by: number) => {
    const ids = pins.map((p) => p.id);
    const [id] = ids.splice(index, 1);
    ids.splice(index + by, 0, id);
    ipc.pins.reorder(ids).catch(console.error);
  };
  const report = <T,>(p: Promise<T>, done: (v: T) => string) =>
    p.then((v) => setNote(done(v))).catch((e) => setNote(String(e)));

  return (
    <Card
      title="Pinned apps"
      footer="Pins stay on the bar while the app is closed. Drag icons on the taskbar to reorder, or right-click an app to pin or unpin it. Driplet reads your Windows taskbar pins but never changes them."
    >
      {pins.length === 0 && (
        <Row label="No pinned apps" hint="Pin a running app from its right-click menu, or add one below.">
          <span />
        </Row>
      )}
      {pins.map((pin, i) => (
        <div key={pin.id} className="pin-row" data-unavailable={!pin.available}>
          {pin.icon ? <img src={pin.icon} alt="" className="pin-row-icon" /> : <span className="pin-row-icon" />}
          <span className="pin-row-name">
            {pin.name}
            {!pin.available && <em> (not installed)</em>}
          </span>
          <button className="settings-btn" aria-label={`Move ${pin.name} left`} disabled={i === 0} onClick={() => move(i, -1)}>
            Earlier
          </button>
          <button
            className="settings-btn"
            aria-label={`Move ${pin.name} right`}
            disabled={i === pins.length - 1}
            onClick={() => move(i, 1)}
          >
            Later
          </button>
          <button className="settings-btn" onClick={() => pin.pinId && ipc.pins.unpin(pin.pinId).catch(console.error)}>
            Unpin
          </button>
        </div>
      ))}
      <div className="pin-actions">
        <button className="settings-btn" onClick={() => report(ipc.pins.addFile(), (name) => (name ? `Pinned ${name}` : ""))}>
          Pin an app…
        </button>
        <button
          className="settings-btn"
          onClick={() =>
            report(ipc.pins.importWindows(), (n) => (n ? `Imported ${n} pins from Windows` : "Every Windows pin is already here"))
          }
        >
          Import Windows pins
        </button>
        <button
          className="settings-btn"
          onClick={() => report(ipc.pins.restoreWindows(), (n) => `Reset to your ${n} Windows taskbar pins`)}
        >
          Reset to Windows pins
        </button>
      </div>
      {note && <p className="pin-note">{note}</p>}
    </Card>
  );
}

// ----------------------------------------------------------- Dynamic Island

function IslandSection({ s, write }: SectionProps) {
  return (
    <>
      <Card title="Behaviour">
        <Toggle label="App-aware collapse" hint="Shrink to a thin line while an app is in front" value={s.islandAppAware} onChange={(v) => write({ islandAppAware: v })} />
        <Toggle label="Hide in fullscreen apps and games" hint="The island and the taskbar step aside over fullscreen video and games" value={s.hideInFullscreen} onChange={(v) => write({ hideInFullscreen: v })} />
        <Toggle label="Show volume changes in the island" hint="Volume keys, the mixer and Driplet all count" value={s.islandVolumePopup} onChange={(v) => write({ islandVolumePopup: v })} />
        <Toggle label="Show brightness changes in the island" value={s.islandBrightnessPopup} onChange={(v) => write({ islandBrightnessPopup: v })} />
        <Toggle label="Open on hover only" value={s.hoverOnly} onChange={(v) => write({ hoverOnly: v })} />
        <Range label="Hover delay" unit="ms" min={0} max={800} step={10} value={s.hoverOpenDelayMs} onChange={(v) => write({ hoverOpenDelayMs: v })} />
      </Card>
      <Card title="Pill (desktop)">
        <Range label="Width" unit="px" min={120} max={360} step={1} value={s.compactWidth} onChange={(v) => write({ compactWidth: v })} />
        <Range label="Height" unit="px" min={24} max={48} step={1} value={s.compactHeight} onChange={(v) => write({ compactHeight: v })} />
        <Range label="Corner radius" unit="px" min={4} max={24} step={0.5} value={s.cornerRadius} onChange={(v) => write({ cornerRadius: v })} />
      </Card>
      <Card title="Line (app in front)">
        <Range label="Width" unit="px" min={60} max={320} step={1} value={s.lineWidth} onChange={(v) => write({ lineWidth: v })} />
        <Range label="Thickness" unit="px" min={2} max={10} step={0.5} value={s.lineThickness} onChange={(v) => write({ lineThickness: v })} />
      </Card>
      <Card title="Expanded">
        <Range label="Width" unit="px" min={300} max={680} step={1} value={s.expandedWidth} onChange={(v) => write({ expandedWidth: v })} />
        <Range label="Height" unit="px" min={120} max={420} step={1} value={s.expandedHeight} onChange={(v) => write({ expandedHeight: v })} />
        <Range label="Corner radius" unit="px" min={16} max={60} step={0.5} value={s.expandedRadius} onChange={(v) => write({ expandedRadius: v })} />
      </Card>
      <Card title="Widgets">
        <Toggle label="Lyrics" hint="Synced lyrics for the playing track, when available" value={s.lyricsEnabled} onChange={(v) => write({ lyricsEnabled: v })} />
        <Toggle label="Game strip" hint="FPS and temperatures over fullscreen games" value={s.gameStripEnabled} onChange={(v) => write({ gameStripEnabled: v })} />
      </Card>
    </>
  );
}

// -------------------------------------------------------------- Performance

function Performance({ s, write }: SectionProps) {
  const [status, setStatus] = useState<GlassQualityStatus | null>(null);
  const [visibility, setVisibility] = useState<string>("—");
  const stats = useLive((st) => st.stats);

  useEffect(() => {
    const load = () => ipc.glassLab.qualityStatus().then(setStatus).catch(console.error);
    load();
    const id = window.setInterval(load, 2000);
    const unlisten = listen<string>("taskbar://visibility", (e) => setVisibility(e.payload));
    return () => {
      window.clearInterval(id);
      unlisten.then((f) => f());
    };
  }, [s.glassQuality]);

  return (
    <>
      <Card title="Rendering quality" footer="Auto uses High on the charger and a lighter tier on battery or with Battery Saver on.">
        <Segmented
          label="Quality"
          value={s.glassQuality}
          options={[
            { value: "auto", label: "Auto" },
            { value: "high", label: "High" },
            { value: "battery-saver", label: "Battery Saver" },
          ]}
          onChange={(v) => write({ glassQuality: v })}
        />
      </Card>
      <Card title="Diagnostics">
        <Toggle label="Show diagnostics" value={s.showDiagnostics} onChange={(v) => write({ showDiagnostics: v })} />
        {s.showDiagnostics && (
          <>
            <Stat label="Quality tier in use" value={status?.applied ?? "—"} />
            <Stat
              label="Power"
              value={
                status
                  ? `${status.power.onCharger ? "Charger" : "Battery"}${status.power.batteryPercent != null ? ` · ${status.power.batteryPercent}%` : ""}${status.power.batterySaver ? " · saver on" : ""}`
                  : "—"
              }
            />
            <Stat label="GPU utilization" value={stats?.gpuPercent != null ? `${stats.gpuPercent.toFixed(0)}%` : "not reported"} />
            <Stat label="Taskbar visibility state" value={visibility} />
            <Row label="Frame rate" hint="This window's own render loop (the glass composites in its own process)">
              <FpsMeter />
            </Row>
          </>
        )}
      </Card>
    </>
  );
}

// --------------------------------------------------------------- primitives

function Card({ title, footer, children }: { title: string; footer?: string; children: ReactNode }) {
  return (
    <section className="settings-card">
      <h2>{title}</h2>
      <div className="settings-card-body">{children}</div>
      {footer && <p className="settings-card-foot">{footer}</p>}
    </section>
  );
}

function Row({ label, hint, children }: { label: string; hint?: string; children: ReactNode }) {
  return (
    <div className="settings-row">
      <div className="settings-row-text">
        <span>{label}</span>
        {hint && <small>{hint}</small>}
      </div>
      <div className="settings-row-control">{children}</div>
    </div>
  );
}

function Toggle({ label, hint, value, onChange }: { label: string; hint?: string; value: boolean; onChange: (v: boolean) => void }) {
  return (
    <Row label={label} hint={hint}>
      <button className="settings-switch" role="switch" aria-checked={value} aria-label={label} onClick={() => onChange(!value)}>
        <span />
      </button>
    </Row>
  );
}

function Segmented<T extends string>({
  label,
  value,
  options,
  onChange,
}: {
  label: string;
  value: T;
  options: { value: T; label: string }[];
  onChange: (v: T) => void;
}) {
  return (
    <Row label={label}>
      <div className="settings-segment" role="radiogroup" aria-label={label}>
        {options.map((o) => (
          <button key={o.value} role="radio" aria-checked={o.value === value} onClick={() => onChange(o.value)}>
            {o.label}
          </button>
        ))}
      </div>
    </Row>
  );
}

function Range({
  label,
  hint,
  unit,
  min,
  max,
  step,
  value,
  onChange,
}: {
  label: string;
  hint?: string;
  unit?: string;
  min: number;
  max: number;
  step: number;
  value: number;
  onChange: (v: number) => void;
}) {
  const decimals = step >= 1 ? 0 : step >= 0.1 ? 1 : 2;
  return (
    <Row label={label} hint={hint}>
      <input
        className="settings-range"
        type="range"
        min={min}
        max={max}
        step={step}
        value={value}
        aria-label={label}
        style={{ ["--fill" as string]: `${((value - min) / (max - min)) * 100}%` }}
        onChange={(e) => onChange(Number(e.target.value))}
      />
      <output className="settings-value tabular">
        {value.toFixed(decimals)}
        {unit ? ` ${unit}` : ""}
      </output>
    </Row>
  );
}

function Stat({ label, value }: { label: string; value: string }) {
  return (
    <Row label={label}>
      <span className="settings-stat tabular">{value}</span>
    </Row>
  );
}

// The Glass Lab window: moving test content on the left, live material
// controls on the right. Drag the floating lens (its own window, with the
// real native glass beneath it) over the tiles to judge the material.

import { useCallback, useEffect, useRef, useState } from "react";
import { ipc } from "@/lib/ipc";
import type { GlassMaterial, GlassQualityChoice, GlassQualityStatus } from "@/lib/types";
import { useLive } from "@/state/live";
import { GROUPS, PRESETS, fromHex, toHex, type SliderSpec } from "./material";
import { Checkerboard, Gradient, MediaTile, MovingShapes, ScrollingText } from "./TestStage";
import { FpsMeter } from "./FpsMeter";

const WRITE_INTERVAL_MS = 50;
const SPEEDS = [
  { label: "Pause", value: 0 },
  { label: "Crawl", value: 3 },
  { label: "Slow", value: 15 },
  { label: "Normal", value: 60 },
  { label: "Fast", value: 240 },
];

export function GlassLab() {
  const [material, setMaterial] = useState<GlassMaterial | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [speed, setSpeed] = useState(15);
  const settings = useLive((s) => s.settings);
  const [quality, setQuality] = useState<GlassQualityStatus | null>(null);

  // Power state and the tier in use, refreshed while the lab is open.
  useEffect(() => {
    const load = () => ipc.glassLab.qualityStatus().then(setQuality).catch(console.error);
    load();
    const id = window.setInterval(load, 3000);
    return () => window.clearInterval(id);
  }, [settings?.glassQuality]);

  const chooseQuality = (glassQuality: GlassQualityChoice) => {
    if (settings) ipc.settings.set({ ...settings, glassQuality }).catch((e) => setError(String(e)));
  };

  useEffect(() => {
    ipc.glassLab.getMaterial().then(setMaterial).catch((e) => setError(String(e)));
  }, []);

  // Slider drags fire far more often than the glass can use: write the
  // newest value at most every WRITE_INTERVAL_MS.
  const pending = useRef<GlassMaterial | null>(null);
  const timer = useRef(0);
  const write = useCallback((next: GlassMaterial) => {
    pending.current = next;
    if (timer.current) return;
    timer.current = window.setTimeout(() => {
      timer.current = 0;
      const value = pending.current;
      if (value) ipc.glassLab.setMaterial(value).then(() => setError(null), (e) => setError(String(e)));
    }, WRITE_INTERVAL_MS);
  }, []);

  const update = (patch: Partial<GlassMaterial>) => {
    if (!material) return;
    const next = { ...material, ...patch };
    setMaterial(next);
    write(next);
  };

  const restoreDriplet = () =>
    ipc.glassLab.dripletMaterial().then(setMaterial, (e) => setError(String(e)));

  const resetDefaults = () =>
    ipc.glassLab.resetMaterial().then(setMaterial, (e) => setError(String(e)));

  return (
    <div className="lab">
      <main className="lab-stage">
        <ScrollingText dark={false} speed={speed} />
        <ScrollingText dark speed={speed} />
        <Gradient speed={speed} />
        <Checkerboard speed={speed} />
        <MovingShapes speed={speed} />
        <MediaTile />
      </main>

      <aside className="lab-panel">
        <header className="lab-panel-head">
          <h1>Glass Lab</h1>
          <p>
            Drag the floating lens over the tiles. Changes go to the shared material, so the island and the
            taskbar update live too.
          </p>
          <button className="lab-btn" onClick={() => ipc.glassLab.resetLens().catch(console.error)}>
            Bring lens here
          </button>
        </header>

        <section className="lab-section">
          <h2>Content motion</h2>
          <div className="lab-segment">
            {SPEEDS.map((s) => (
              <button key={s.label} aria-pressed={speed === s.value} onClick={() => setSpeed(s.value)}>
                {s.label}
              </button>
            ))}
          </div>
          <Slider
            spec={{ label: "Speed", hint: "px per second", min: 0, max: 400, step: 0.5 }}
            value={speed}
            onChange={setSpeed}
          />
          <FpsMeter />
        </section>

        {error && <p className="lab-error">{error}</p>}

        {material && (
          <>
            <section className="lab-section">
              <h2>Presets</h2>
              <div className="lab-presets">
                <button className="lab-btn" title="Driplet's own tuned material" onClick={restoreDriplet}>
                  Driplet
                </button>
                {PRESETS.map((p) => (
                  <button key={p.name} className="lab-btn" title={p.hint} onClick={() => update(p.values)}>
                    {p.name}
                  </button>
                ))}
                <button className="lab-btn" title="The glass engine's own defaults" onClick={resetDefaults}>
                  Library default
                </button>
              </div>
              <label className="lab-row">
                <span>Rendering quality</span>
                <select
                  value={settings?.glassQuality ?? "auto"}
                  onChange={(e) => chooseQuality(e.target.value as GlassQualityChoice)}
                >
                  <option value="auto">Auto</option>
                  <option value="high">High</option>
                  <option value="battery-saver">Battery Saver</option>
                </select>
              </label>
              {quality && (
                <p className="lab-note">
                  {quality.power.onCharger ? "On charger" : `On battery${quality.power.batteryPercent != null ? ` (${quality.power.batteryPercent}%)` : ""}`}
                  {quality.power.batterySaver ? " · battery saver on" : ""} · using <strong>{quality.applied}</strong> tier
                </p>
              )}
              <label className="lab-row">
                <span>Tint colour</span>
                <input
                  type="color"
                  value={toHex(material.tintColor)}
                  onChange={(e) => update({ tintColor: fromHex(e.target.value) })}
                />
              </label>
            </section>

            {GROUPS.map((group) => (
              <section key={group.title} className="lab-section">
                <h2>{group.title}</h2>
                {group.sliders.map((spec) => (
                  <Slider
                    key={spec.key}
                    spec={spec}
                    value={material[spec.key]}
                    onChange={(v) => update({ [spec.key]: v })}
                  />
                ))}
              </section>
            ))}
          </>
        )}
      </aside>
    </div>
  );
}

export function Slider({ spec, value, onChange }: { spec: Omit<SliderSpec, "key">; value: number; onChange: (v: number) => void }) {
  const decimals = spec.step >= 1 ? 0 : spec.step >= 0.1 ? 1 : 2;
  return (
    <label className="lab-slider" title={spec.hint}>
      <span className="lab-slider-head">
        <span>{spec.label}</span>
        <output>{value.toFixed(decimals)}</output>
      </span>
      <input
        type="range"
        min={spec.min}
        max={spec.max}
        step={spec.step}
        value={value}
        onChange={(e) => onChange(Number(e.target.value))}
      />
    </label>
  );
}

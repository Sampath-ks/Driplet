// Building blocks shared by every Settings section.

import type { ReactNode } from "react";

export function Card({ title, footer, children }: { title: string; footer?: string; children: ReactNode }) {
  return (
    <section className="settings-card">
      <h2>{title}</h2>
      <div className="settings-card-body">{children}</div>
      {footer && <p className="settings-card-foot">{footer}</p>}
    </section>
  );
}

export function Row({ label, hint, children }: { label: string; hint?: string; children: ReactNode }) {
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

export function Toggle({ label, hint, value, onChange }: { label: string; hint?: string; value: boolean; onChange: (v: boolean) => void }) {
  return (
    <Row label={label} hint={hint}>
      <button className="settings-switch" role="switch" aria-checked={value} aria-label={label} onClick={() => onChange(!value)}>
        <span />
      </button>
    </Row>
  );
}

export function Segmented<T extends string>({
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

export function Range({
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

export function Stat({ label, value }: { label: string; value: string }) {
  return (
    <Row label={label}>
      <span className="settings-stat tabular">{value}</span>
    </Row>
  );
}

// Driplet's own SVG icons. Their geometry follows state (CSS transitions in
// styles/icons.css animate the change), so one icon covers every level.

import type { SVGProps } from "react";

type IconProps = SVGProps<SVGSVGElement> & { size?: number };

function Svg({ size = 18, children, ...rest }: IconProps) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth={1.8}
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden
      {...rest}
    >
      {children}
    </svg>
  );
}

/** Speaker with 0–3 waves by level; a slash replaces them when muted. */
export function SpeakerIcon({ level, muted, ...rest }: IconProps & { level: number; muted: boolean }) {
  const waves = muted || level <= 0 ? 0 : level < 0.34 ? 1 : level < 0.67 ? 2 : 3;
  return (
    <Svg {...rest} className="icon-speaker">
      <path d="M4 9.5h3l4.5-4v13L7 14.5H4z" fill="currentColor" stroke="none" />
      {[1, 2, 3].map((n) => (
        <path
          key={n}
          className="wave"
          data-on={n <= waves}
          d={`M${12.5 + n * 2.3} ${12 - n * 2.4} q${1.9} ${n * 2.4} 0 ${n * 4.8}`}
        />
      ))}
      <g className="mute-slash" data-on={muted}>
        <path d="M15.5 9.5l5 5M20.5 9.5l-5 5" />
      </g>
    </Svg>
  );
}

/** Sun: the disc turns and its rays grow with the level. */
export function SunIcon({ level, ...rest }: IconProps & { level: number }) {
  const ray = 1.2 + level * 2.6;
  return (
    <Svg {...rest} className="icon-sun">
      <g className="sun-body" style={{ transform: `rotate(${level * 90}deg)` }}>
        <circle cx="12" cy="12" r={3.4 + level * 0.8} />
        {Array.from({ length: 8 }, (_, i) => (
          <line key={i} x1="12" y1={12 - 6} x2="12" y2={12 - 6 - ray} transform={`rotate(${i * 45} 12 12)`} />
        ))}
      </g>
    </Svg>
  );
}

export function MicIcon({ muted, ...rest }: IconProps & { muted: boolean }) {
  return (
    <Svg {...rest}>
      <rect x="9" y="3" width="6" height="11" rx="3" />
      <path d="M6 11a6 6 0 0 0 12 0M12 17v4" />
      <path className="mute-slash" data-on={muted} d="M4 4l16 16" />
    </Svg>
  );
}

/** A ring that drains as the session runs (progress 0..1 = time used). */
export function FocusIcon({ progress, ...rest }: IconProps & { progress: number }) {
  const r = 8;
  const c = 2 * Math.PI * r;
  return (
    <Svg {...rest} className="icon-focus">
      <circle cx="12" cy="12" r={r} opacity={0.3} />
      <circle
        className="focus-arc"
        cx="12"
        cy="12"
        r={r}
        strokeDasharray={c}
        strokeDashoffset={c * progress}
        transform="rotate(-90 12 12)"
      />
      <circle cx="12" cy="12" r="1.6" fill="currentColor" stroke="none" />
    </Svg>
  );
}

/** Leaf for efficiency, scale for balanced, bolt for performance. */
export function PowerIcon({ mode, ...rest }: IconProps & { mode: string }) {
  return (
    <Svg {...rest}>
      {mode === "efficiency" && <path d="M5 19c0-8 5-13 14-14-1 9-6 14-14 14zM5 19l7-7" />}
      {mode === "performance" && <path d="M13 3L5 14h6l-1 7 8-11h-6z" />}
      {mode !== "efficiency" && mode !== "performance" && <path d="M12 4v16M5 8h14M5 8l-2.5 6h5zM19 8l-2.5 6h5z" />}
    </Svg>
  );
}

/** Record dot: solid while recording (it pulses in CSS), hollow otherwise. */
export function RecordIcon({ recording, ...rest }: IconProps & { recording: boolean }) {
  return (
    <Svg {...rest} className="icon-record" data-recording={recording}>
      <circle cx="12" cy="12" r="8" />
      <circle className="record-dot" cx="12" cy="12" r="4.5" fill="currentColor" stroke="none" />
    </Svg>
  );
}

export function OutputIcon({ kind, ...rest }: IconProps & { kind: string }) {
  switch (kind) {
    case "headphones":
    case "headset":
      return (
        <Svg {...rest}>
          <path d="M4 15v-3a8 8 0 0 1 16 0v3" />
          <rect x="3" y="14" width="4" height="6" rx="1.5" />
          <rect x="17" y="14" width="4" height="6" rx="1.5" />
        </Svg>
      );
    case "hdmi":
    case "digital":
      return (
        <Svg {...rest}>
          <rect x="3" y="4" width="18" height="12" rx="2" />
          <path d="M8 20h8M12 16v4" />
        </Svg>
      );
    default:
      return (
        <Svg {...rest}>
          <rect x="6" y="3" width="12" height="18" rx="2.5" />
          <circle cx="12" cy="14" r="3" />
          <circle cx="12" cy="7.5" r="1" fill="currentColor" stroke="none" />
        </Svg>
      );
  }
}

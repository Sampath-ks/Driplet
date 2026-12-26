// Driplet's own SVG icons. Their geometry follows state (CSS transitions in
// styles/icons.css animate the change), so one icon covers every level.

import type { CSSProperties, SVGProps } from "react";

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

// ------------------------------------------------------------- tab icons

export function MusicIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <path d="M9 18V6l10-2v12" />
      <circle cx="6.5" cy="18" r="2.5" />
      <circle cx="16.5" cy="16" r="2.5" />
    </Svg>
  );
}

export function SlidersIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <path d="M4 7h9M17 7h3M4 17h3M11 17h9" />
      <circle cx="15" cy="7" r="2" />
      <circle cx="9" cy="17" r="2" />
    </Svg>
  );
}

export function ClipboardIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <rect x="5" y="4" width="14" height="17" rx="2.5" />
      <path d="M9 4h6v3H9zM9 12h6M9 16h4" />
    </Svg>
  );
}

/** A tray with an arrow dropping in: the shelf (and files arriving on it). */
export function InboxIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <path d="M4 14l2-8h12l2 8v5H4z" />
      <path d="M4 14h4l1.5 2.5h5L16 14h4" />
      <path className="inbox-arrow" d="M12 3v7M9 7.5l3 3 3-3" />
    </Svg>
  );
}

export function AlarmIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <circle cx="12" cy="13" r="7" />
      <path d="M12 9.5V13l2.5 1.5M5 4L3 6M19 4l2 2" />
    </Svg>
  );
}

export function GridIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <rect x="4" y="4" width="7" height="7" rx="1.8" />
      <rect x="13" y="4" width="7" height="7" rx="1.8" />
      <rect x="4" y="13" width="7" height="7" rx="1.8" />
      <rect x="13" y="13" width="7" height="7" rx="1.8" />
    </Svg>
  );
}

export function PhoneIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <rect x="7" y="3" width="10" height="18" rx="2.5" />
      <path d="M11 18h2" />
    </Svg>
  );
}

export function SparkleIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <path d="M12 3l1.8 5.2L19 10l-5.2 1.8L12 17l-1.8-5.2L5 10l5.2-1.8z" />
      <path d="M19 16v4M17 18h4" />
    </Svg>
  );
}

export function BellIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <path d="M6 16V11a6 6 0 0 1 12 0v5l1.5 2h-15z" />
      <path d="M10 21h4" />
    </Svg>
  );
}

export function BroadcastIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <circle cx="12" cy="12" r="2" fill="currentColor" stroke="none" />
      <path d="M8.5 8.5a5 5 0 0 0 0 7M15.5 8.5a5 5 0 0 1 0 7M5.6 5.6a9 9 0 0 0 0 12.8M18.4 5.6a9 9 0 0 1 0 12.8" />
    </Svg>
  );
}

// ------------------------------------------------------------- actions

export function CloseIcon(props: IconProps) {
  return (
    <Svg size={14} {...props}>
      <path d="M6 6l12 12M18 6L6 18" />
    </Svg>
  );
}

/** Pin: filled when pinned. */
export function PinIcon({ pinned, ...rest }: IconProps & { pinned: boolean }) {
  return (
    <Svg size={14} {...rest}>
      <path d="M9 4h6l-1 6 3 3H7l3-3zM12 16v5" fill={pinned ? "currentColor" : "none"} />
    </Svg>
  );
}

export function FolderIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z" />
    </Svg>
  );
}

export function FileIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <path d="M6 3h8l4 4v14H6z" />
      <path d="M14 3v4h4" />
    </Svg>
  );
}

export function PrevIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <path d="M18 6v12l-8-6z" fill="currentColor" />
      <path d="M6 6v12" />
    </Svg>
  );
}

export function NextIcon(props: IconProps) {
  return (
    <Svg {...props}>
      <path d="M6 6v12l8-6z" fill="currentColor" />
      <path d="M18 6v12" />
    </Svg>
  );
}

// Play and pause share their point count, so CSS morphs one into the other
// (the `d` property transitions in Chromium/WebView2).
const PLAY = ["M7 4.5 L13 8.2 L13 15.8 L7 19.5 Z", "M13 8.2 L19 12 L19 12 L13 15.8 Z"];
const PAUSE = ["M6.5 5 L10 5 L10 19 L6.5 19 Z", "M14 5 L17.5 5 L17.5 19 L14 19 Z"];

/** Play when paused, pause while playing; the two shapes morph. */
export function PlayPauseIcon({ playing, ...rest }: IconProps & { playing: boolean }) {
  const shapes = playing ? PAUSE : PLAY;
  return (
    <Svg {...rest} className="icon-playpause">
      {shapes.map((d, i) => (
        <path key={i} fill="currentColor" stroke="none" style={{ d: `path("${d}")` } as CSSProperties} />
      ))}
    </Svg>
  );
}

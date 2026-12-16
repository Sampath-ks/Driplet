// Moving test content for judging the glass: every tile animates on the
// GPU-friendly transform/background path so motion stays sub-pixel smooth,
// including the very slow speeds where refraction artefacts show first.

import { useEffect, useRef, useState, type ChangeEvent } from "react";
import { useFrame } from "./useFrame";

const PARAGRAPHS = [
  "Light slows down as it enters glass and bends at the boundary. A curved surface bends each ray by a different amount, so straight lines behind it appear to curve.",
  "Near the rim the surface is steepest, so the bending is strongest there; toward the flat middle the view stays almost undistorted.",
  "Different wavelengths bend by slightly different amounts. Where contrast is high, that difference shows as thin coloured fringes along edges.",
  "The quick brown fox jumps over the lazy dog. 0123456789 — ABCDEFGHIJKLMNOPQRSTUVWXYZ abcdefghijklmnopqrstuvwxyz",
  "Scroll this text very slowly under the lens: every letter should bend as it approaches the edge, straighten in the middle and bend again as it leaves.",
  "Thin strokes, serifs and punctuation reveal sampling problems first: shimmering, stepping or ghosting mean the backdrop is not following the motion.",
];

/** Wraps an offset into [0, period) so loops stay seamless. */
const wrap = (value: number, period: number) => ((value % period) + period) % period;

export function ScrollingText({ dark, speed }: { dark: boolean; speed: number }) {
  const inner = useRef<HTMLDivElement>(null);
  const offset = useRef(0);
  useFrame((dt) => {
    const el = inner.current;
    if (!el) return;
    // The content is rendered twice; looping over half its height is seamless.
    const period = el.scrollHeight / 2 || 1;
    offset.current = wrap(offset.current + speed * dt, period);
    el.style.transform = `translate3d(0, ${-offset.current}px, 0)`;
  });
  return (
    <div className={`lab-tile lab-text ${dark ? "lab-text-dark" : "lab-text-light"}`}>
      <div ref={inner} className="lab-text-inner">
        {[...PARAGRAPHS, ...PARAGRAPHS].map((p, i) => (
          <p key={i}>{p}</p>
        ))}
      </div>
    </div>
  );
}

export function Gradient({ speed }: { speed: number }) {
  const el = useRef<HTMLDivElement>(null);
  const hue = useRef(0);
  useFrame((dt) => {
    hue.current = wrap(hue.current + speed * dt * 0.4, 360);
    if (el.current) el.current.style.setProperty("--hue", `${hue.current}deg`);
  });
  return <div ref={el} className="lab-tile lab-gradient" />;
}

export function Checkerboard({ speed }: { speed: number }) {
  const el = useRef<HTMLDivElement>(null);
  const offset = useRef(0);
  useFrame((dt) => {
    offset.current = wrap(offset.current + speed * dt, 64);
    if (el.current) el.current.style.backgroundPosition = `${offset.current}px ${offset.current * 0.5}px`;
  });
  return <div ref={el} className="lab-tile lab-checker" />;
}

const SHAPES = [
  { color: "#ff375f", size: 70, round: "50%", fx: 0.31, fy: 0.47, phase: 0 },
  { color: "#0a84ff", size: 90, round: "18px", fx: 0.23, fy: 0.37, phase: 1.7 },
  { color: "#30d158", size: 54, round: "50%", fx: 0.41, fy: 0.29, phase: 3.1 },
  { color: "#ffd60a", size: 64, round: "10px", fx: 0.19, fy: 0.53, phase: 4.4 },
];

export function MovingShapes({ speed }: { speed: number }) {
  const box = useRef<HTMLDivElement>(null);
  const items = useRef<(HTMLDivElement | null)[]>([]);
  const time = useRef(0);
  useFrame((dt) => {
    time.current += dt * (speed / 40);
    const w = box.current?.clientWidth ?? 0;
    const h = box.current?.clientHeight ?? 0;
    SHAPES.forEach((s, i) => {
      const el = items.current[i];
      if (!el) return;
      const x = (w - s.size) * (0.5 + 0.5 * Math.sin(time.current * s.fx * 2 + s.phase));
      const y = (h - s.size) * (0.5 + 0.5 * Math.sin(time.current * s.fy * 2 + s.phase * 1.3));
      el.style.transform = `translate3d(${x}px, ${y}px, 0) rotate(${time.current * 20 * s.fx}rad)`;
    });
  });
  return (
    <div ref={box} className="lab-tile lab-shapes">
      <span className="lab-shapes-word">LIQUID</span>
      {SHAPES.map((s, i) => (
        <div
          key={i}
          ref={(el) => {
            items.current[i] = el;
          }}
          className="lab-shape"
          style={{ width: s.size, height: s.size, background: s.color, borderRadius: s.round }}
        />
      ))}
    </div>
  );
}

/** A procedural animation by default; any local video or image can replace it. */
export function MediaTile() {
  const [media, setMedia] = useState<{ url: string; kind: "video" | "image" } | null>(null);
  const canvas = useRef<HTMLCanvasElement>(null);

  useEffect(() => () => {
    if (media) URL.revokeObjectURL(media.url);
  }, [media]);

  useFrame((_, now) => {
    const c = canvas.current;
    if (!c || media) return;
    const ctx = c.getContext("2d");
    if (!ctx) return;
    const { width: w, height: h } = c;
    const t = now / 1000;
    ctx.fillStyle = "#0b0b10";
    ctx.fillRect(0, 0, w, h);
    for (let i = 0; i < 14; i++) {
      ctx.fillStyle = `hsl(${(i * 26 + t * 40) % 360} 85% 55%)`;
      const x = ((i * 70 + t * 90) % (w + 140)) - 70;
      ctx.fillRect(x, 0, 34, h);
    }
    ctx.fillStyle = "#fff";
    ctx.font = "bold 44px 'Segoe UI', sans-serif";
    ctx.fillText("PLAYING", 24 + Math.sin(t * 1.3) * 40, h / 2 + 15);
    ctx.font = "16px Consolas, monospace";
    ctx.fillText(`t = ${t.toFixed(2)} s`, 24, h - 20);
  });

  const onPick = (e: ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    if (!file) return;
    setMedia({ url: URL.createObjectURL(file), kind: file.type.startsWith("video") ? "video" : "image" });
  };

  return (
    <div className="lab-tile lab-media">
      {media?.kind === "video" && <video src={media.url} autoPlay loop muted playsInline />}
      {media?.kind === "image" && <img src={media.url} alt="" className="lab-kenburns" />}
      {!media && <canvas ref={canvas} width={480} height={300} />}
      <label className="lab-media-pick">
        {media ? "Replace…" : "Load video or image…"}
        <input type="file" accept="video/*,image/*" onChange={onPick} hidden />
      </label>
    </div>
  );
}

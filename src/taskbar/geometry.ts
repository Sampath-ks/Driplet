// Taskbar layout and the bar's silhouette.
//
// All numbers are canvas pixels (the webview runs at device scale 1, so CSS
// px = physical px). Values were measured from the reference recording at
// 1920×1080.

export const CANVAS_HEIGHT = 170; // must match taskbar::CANVAS_HEIGHT in Rust
export const BAR_HEIGHT = 52;
export const BOTTOM_GAP = 6;
export const BAR_TOP = CANVAS_HEIGHT - BOTTOM_GAP - BAR_HEIGHT;
export const BAR_RADIUS = BAR_HEIGHT / 2;

export const PAD_X = 14; // inner padding at each end
export const SLOT = 46; // one app slot at rest
export const ICON = 30; // icon glyph size at rest
export const SECTION_GAP = 18; // gap between the app zone and the right side
export const RIGHT_WIDTH = 392; // media + tray + clock + bell, fixed

// Magnification: scale = 1 + MAG_AMOUNT · e^(−(d/MAG_SIGMA)²)
export const MAG_AMOUNT = 0.62;
export const MAG_SIGMA = 60;

// The liquid bump on the top edge: a subtle water swell. Its height is the
// user's "maximum displacement" (settings.waterMaxDisplacement, 2–4 px).
export const BUMP_HALF_WIDTH = 120; // ellipse x-extent
const BUMP_SINK = 15; // how deep it hides inside the bar when "off"
const BUMP_BOTTOM_INSET = 8; // keep the ellipse off the bar's bottom edge
const BUMP_END_MARGIN = 4; // keep the ellipse this far inside the bar's ends
const METABALL_TENSION = 10;

export interface BarFrame {
  /** Left edge and width of the (possibly magnified) bar. */
  x: number;
  width: number;
  /** Vertical offset of the whole bar (entrance animation), px down. */
  offsetY: number;
  /** Width of each app slot, in order. */
  slots: number[];
  scales: number[];
  bumpX: number;
  /** 0 to bumpMax, already attenuated near the rounded ends. */
  bumpHeight: number;
  /** The full-hover height (the sink easing is relative to it). */
  bumpMax: number;
  /** Half-width of the swell (settings.waterRadius), px. */
  bumpRadius: number;
}

/** Signed distance from (px, py) to a rounded rect: < 0 inside. */
export function roundedRectDistance(
  px: number, py: number, x: number, y: number, w: number, h: number, r: number,
): number {
  const cx = x + w / 2;
  const cy = y + h / 2;
  const qx = Math.abs(px - cx) - (w / 2 - r);
  const qy = Math.abs(py - cy) - (h / 2 - r);
  return Math.hypot(Math.max(qx, 0), Math.max(qy, 0)) + Math.min(Math.max(qx, qy), 0) - r;
}

/** True when the point is on the capsule actually drawn this frame. */
export function onCapsule(f: BarFrame, px: number, py: number): boolean {
  return roundedRectDistance(px, py, f.x, BAR_TOP + f.offsetY, f.width, BAR_HEIGHT, BAR_RADIUS) <= 0;
}

/**
 * Corner attenuation: 1 in the straight middle of the bar, falling towards
 * `1 - sensitivity` as the swell's centre reaches a rounded end, so the
 * curved caps barely move (water held by the corner, not bulging out).
 */
export function cornerAttenuation(f: BarFrame, x: number, sensitivity: number): number {
  const fromEnd = Math.min(x - f.x, f.x + f.width - x);
  const reach = BAR_RADIUS + f.bumpRadius * 0.6;
  const t = Math.min(1, Math.max(0, (fromEnd - BAR_RADIUS * 0.5) / reach));
  const eased = t * t * (3 - 2 * t);
  return 1 - Math.min(1, Math.max(0, sensitivity)) * (1 - eased);
}

export function barWidthFor(slotsTotal: number): number {
  return PAD_X * 2 + slotsTotal + SECTION_GAP + RIGHT_WIDTH;
}

/** Centre of each slot when nothing is magnified (drives the scale curve). */
export function restSlotCenters(count: number, canvasWidth: number): number[] {
  const x0 = (canvasWidth - barWidthFor(count * SLOT)) / 2 + PAD_X;
  return Array.from({ length: count }, (_, i) => x0 + SLOT * (i + 0.5));
}

export function magnification(distance: number, amount: number): number {
  return 1 + MAG_AMOUNT * amount * Math.exp(-((distance / MAG_SIGMA) ** 2));
}

type Ball = [number, number, number, number, number, number];

/**
 * The silhouette as a metaball field for the native glass: a capsule made
 * of two end circles and a near-rectangular body, plus an ellipse that
 * rises through the top edge as the bump. High tension keeps the capsule
 * joins tight (≈1.5 px swell) while the wide ellipse still meets the flat
 * top with a soft fillet.
 */
export function metaballs(f: BarFrame): { balls: Ball[]; tension: number } {
  const top = BAR_TOP + f.offsetY;
  const bottom = top + BAR_HEIGHT;
  const cy = top + BAR_RADIUS;
  const r = BAR_RADIUS;
  const x0 = f.x;
  const x1 = f.x + f.width;
  const balls: Ball[] = [
    [x0 + r, cy, r, r, 1, 2],
    [x1 - r, cy, r, r, 1, 2],
    [(x0 + x1) / 2, cy, f.width / 2 - r, r, 1, 40],
  ];
  if (f.bumpHeight > 0.05 && f.bumpMax > 0) {
    // Below a full hover the ellipse sinks into the bar instead of
    // shrinking in place, so it fades out with no visible pop. The eased
    // sink keeps the visible rise close to bumpHeight until the very end.
    const rise = f.bumpHeight - BUMP_SINK * (1 - Math.min(1, f.bumpHeight / f.bumpMax)) ** 2;
    const halfH = (BAR_HEIGHT - BUMP_BOTTOM_INSET + rise) / 2;
    // Near an end the ellipse narrows to fit inside the bar, so the end
    // itself lifts (like the reference) instead of the wave bulging out
    // sideways past the cap.
    const cx = Math.min(Math.max(f.bumpX, x0 + r), x1 - r);
    const halfW = Math.min(f.bumpRadius, cx - x0 - BUMP_END_MARGIN, x1 - BUMP_END_MARGIN - cx);
    balls.push([cx, bottom - BUMP_BOTTOM_INSET - halfH, halfW, halfH, 1, 2]);
  }
  return { balls, tension: METABALL_TENSION };
}

/** The same silhouette as an SVG path, for the solid (non-glass) themes. */
export function svgPath(f: BarFrame): string {
  const top = BAR_TOP + f.offsetY;
  const bottom = top + BAR_HEIGHT;
  const r = BAR_RADIUS;
  const x0 = f.x;
  const x1 = f.x + f.width;
  const sigma = f.bumpRadius * 0.55;
  const lift = (x: number) => f.bumpHeight * Math.exp(-(((x - f.bumpX) / sigma) ** 2));

  // When the wave reaches an end of the bar, that end grows taller with it:
  // its upper corner becomes a quarter ellipse r wide and r + lift tall, so
  // the end stays round instead of the wave meeting a vertical wall.
  const liftL = lift(x0 + r);
  const liftR = lift(x1 - r);
  const n = (v: number) => v.toFixed(2);

  let d = `M ${n(x0 + r)} ${n(bottom)}`;
  d += ` A ${r} ${r} 0 0 1 ${n(x0)} ${n(bottom - r)}`;
  d += ` A ${r} ${n(r + liftL)} 0 0 1 ${n(x0 + r)} ${n(top - liftL)}`;
  for (let x = x0 + r + 4; x < x1 - r; x += 4) d += ` L ${n(x)} ${n(top - lift(x))}`;
  d += ` L ${n(x1 - r)} ${n(top - liftR)}`;
  d += ` A ${r} ${n(r + liftR)} 0 0 1 ${n(x1)} ${n(bottom - r)}`;
  d += ` A ${r} ${r} 0 0 1 ${n(x1 - r)} ${n(bottom)} Z`;
  return d;
}

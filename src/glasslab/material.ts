// The material controls shown in the Glass Lab, grouped the way the
// material reads optically, plus a few starting presets.
//
// Every field here maps 1:1 onto the shared liquid-glass material file;
// nothing is simulated in the page.

import type { GlassMaterial } from "@/lib/types";

type NumericKey = {
  [K in keyof GlassMaterial]: GlassMaterial[K] extends number ? K : never;
}[keyof GlassMaterial];

export interface SliderSpec {
  key: NumericKey;
  label: string;
  hint: string;
  min: number;
  max: number;
  step: number;
}

export interface ControlGroup {
  title: string;
  sliders: SliderSpec[];
}

export const GROUPS: ControlGroup[] = [
  {
    title: "Refraction",
    sliders: [
      { key: "refractionStrength", label: "Refraction intensity", hint: "How far content bends at the rim (texels)", min: 0, max: 140, step: 0.5 },
      { key: "edgeBand", label: "Edge curvature", hint: "Width of the curved rim that bends light (share of the shape)", min: 0.03, max: 1, step: 0.01 },
    ],
  },
  {
    title: "Dispersion",
    sliders: [
      { key: "chromaticOffset", label: "Chromatic dispersion", hint: "RGB separation at the rim (texels)", min: 0, max: 10, step: 0.05 },
      { key: "chromaticBlend", label: "Dispersion reach", hint: "How much of the rim band shows the fringes", min: 0, max: 1, step: 0.01 },
    ],
  },
  {
    title: "Transparency",
    sliders: [
      { key: "blurRadius", label: "Background blur", hint: "Blur sigma of the backdrop (texels); 0 = crystal clear", min: 0, max: 30, step: 0.25 },
      { key: "blurSamples", label: "Blur quality", hint: "Blur taps", min: 1, max: 8, step: 1 },
      { key: "tintStrength", label: "Tint strength", hint: "How much the tint colour covers the backdrop", min: 0, max: 1, step: 0.01 },
      { key: "vibrancy", label: "Adaptive tint", hint: "Pull in more tint where the backdrop contrasts with it", min: 0, max: 2, step: 0.01 },
      { key: "vibrancySaturation", label: "Colour bleed", hint: "Re-saturate the backdrop seen through the glass", min: 0, max: 2, step: 0.01 },
    ],
  },
  {
    title: "Light",
    sliders: [
      { key: "outlineStrength", label: "Specular intensity", hint: "Brightness of the light catching the rim", min: 0, max: 4, step: 0.01 },
      { key: "outlineThickness", label: "Glass thickness", hint: "Width of the polished bevel the light lands on (px)", min: 0, max: 20, step: 0.1 },
      { key: "outlineAngle", label: "Light direction", hint: "Degrees", min: 0, max: 360, step: 1 },
      { key: "outlineMirror", label: "Back reflection", hint: "Glint on the side opposite the light", min: 0, max: 1, step: 0.01 },
      { key: "outlineFade", label: "Highlight length", hint: "How far the glint runs along the rim (px)", min: 0, max: 1200, step: 10 },
    ],
  },
  {
    title: "Depth",
    sliders: [
      { key: "rimShadow", label: "Shadow depth", hint: "Contact shadow on the rim turned away from the light", min: 0, max: 1, step: 0.01 },
      { key: "borderThickness", label: "Edge wall", hint: "Dark outer wall of the rim (px)", min: 0, max: 8, step: 0.1 },
      { key: "borderOpacity", label: "Edge wall opacity", hint: "", min: 0, max: 1, step: 0.01 },
    ],
  },
  {
    title: "Liquid motion",
    sliders: [
      { key: "turbulenceStrength", label: "Reveal turbulence", hint: "Liquid warp while a glass opens (px)", min: 0, max: 40, step: 0.5 },
      { key: "turbulenceScale", label: "Turbulence scale", hint: "Higher = smaller, busier ripples", min: 0.5, max: 8, step: 0.1 },
      { key: "wobble", label: "Reveal ripple", hint: "Droplet ripple while a glass opens", min: 0, max: 4, step: 0.05 },
    ],
  },
];

export interface Preset {
  name: string;
  hint: string;
  values: Partial<GlassMaterial>;
}

/** Starting points; "Library default" is applied by resetting the file. */
export const PRESETS: Preset[] = [
  {
    name: "Clear",
    hint: "Little blur, strong rim lensing: content stays readable and bends at the edges",
    values: {
      blurRadius: 1.5,
      refractionStrength: 56,
      edgeBand: 0.5,
      chromaticOffset: 2.4,
      chromaticBlend: 1,
      tintStrength: 0.06,
      tintColor: [1, 1, 1],
      vibrancy: 0.3,
      vibrancySaturation: 0.25,
      outlineStrength: 1.6,
      outlineThickness: 5,
      outlineMirror: 0.8,
      borderThickness: 1.2,
      borderOpacity: 0.12,
      rimShadow: 0.25,
    },
  },
  {
    name: "Frosted",
    hint: "Heavy blur and tint, for maximum legibility over busy content",
    values: {
      blurRadius: 20,
      refractionStrength: 22,
      edgeBand: 0.3,
      chromaticOffset: 1,
      tintStrength: 0.32,
      tintColor: [0.08, 0.08, 0.1],
      vibrancy: 0.7,
      vibrancySaturation: 0.5,
    },
  },
];

export function toHex([r, g, b]: [number, number, number]): string {
  const c = (v: number) =>
    Math.round(Math.min(1, Math.max(0, v)) * 255)
      .toString(16)
      .padStart(2, "0");
  return `#${c(r)}${c(g)}${c(b)}`;
}

export function fromHex(hex: string): [number, number, number] {
  const n = parseInt(hex.slice(1), 16);
  return [((n >> 16) & 255) / 255, ((n >> 8) & 255) / 255, (n & 255) / 255];
}

/**
 * The named looks offered in Settings › Liquid Glass. "Apple Liquid Glass"
 * is Driplet's own tuned material (restored from the backend, not listed
 * here); anything edited by hand shows as "Custom".
 */
export const NAMED_PRESETS: Preset[] = [
  {
    name: "Crystal Clear",
    hint: "Almost no blur or tint: pure lensing at the rim",
    values: {
      blurRadius: 0.5,
      refractionStrength: 64,
      edgeBand: 0.55,
      chromaticOffset: 2.8,
      chromaticBlend: 1,
      tintStrength: 0.02,
      tintColor: [1, 1, 1],
      vibrancy: 0.15,
      vibrancySaturation: 0.15,
      outlineStrength: 1.8,
      outlineThickness: 5,
      outlineMirror: 0.85,
      borderThickness: 1,
      borderOpacity: 0.1,
      rimShadow: 0.2,
    },
  },
  PRESETS.find((p) => p.name === "Frosted")!,
  {
    name: "Dark Glass",
    hint: "Smoked glass: dark tint and soft blur, light text stays legible",
    values: {
      blurRadius: 10,
      refractionStrength: 34,
      edgeBand: 0.4,
      chromaticOffset: 1.4,
      chromaticBlend: 0.8,
      tintStrength: 0.48,
      tintColor: [0.05, 0.05, 0.07],
      vibrancy: 0.5,
      vibrancySaturation: 0.35,
      outlineStrength: 1.2,
      outlineThickness: 4,
      outlineMirror: 0.6,
      borderThickness: 1.4,
      borderOpacity: 0.2,
      rimShadow: 0.4,
    },
  },
];

/** True when every value of the preset matches the material. */
export function matchesPreset(material: GlassMaterial, preset: Preset): boolean {
  return Object.entries(preset.values).every(([key, value]) => {
    const current = material[key as keyof GlassMaterial];
    if (Array.isArray(value) && Array.isArray(current)) {
      return value.every((v, i) => Math.abs(v - (current as number[])[i]) < 1e-3);
    }
    return typeof value === "number" && typeof current === "number" && Math.abs(value - current) < 1e-3;
  });
}

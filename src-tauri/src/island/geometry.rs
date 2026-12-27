//! Island geometry shared by the hover tracker and the glass surface.
//!
//! The island window is a fixed, transparent canvas big enough for the
//! largest expanded card. The visible island is a rect inside it that the
//! frontend reports; the window ignores the pointer everywhere else so the
//! empty canvas never blocks clicks on whatever is underneath.
//!
//! The webview runs with `--force-device-scale-factor=1`, so CSS pixels
//! are physical pixels. Island sizes in the settings are logical pixels:
//! the frontend multiplies them by the monitor scale (`scale()`), and the
//! canvas grows with the scale so the largest card always fits.

use std::sync::atomic::{AtomicU32, Ordering};

use serde::{Deserialize, Serialize};

/// Canvas size in logical pixels (DIPs). It holds the largest expanded card
/// the settings allow (500 x 260) with room around it; at 125 % scaling it is
/// the 720 x 480 physical canvas Driplet always had.
const CANVAS_LOGICAL: (f64, f64) = (576.0, 384.0);

/// The island monitor's scale factor (1.0 = 100 %), stored as f32 bits.
static SCALE_BITS: AtomicU32 = AtomicU32::new(0x3FA0_0000); // 1.25

pub fn set_scale(scale: f64) {
    SCALE_BITS.store((scale as f32).to_bits(), Ordering::Relaxed);
}

pub fn scale() -> f64 {
    f32::from_bits(SCALE_BITS.load(Ordering::Relaxed)) as f64
}

/// The canvas in physical pixels for a monitor scale factor.
pub fn canvas_size(scale: f64) -> (u32, u32) {
    ((CANVAS_LOGICAL.0 * scale).round() as u32, (CANVAS_LOGICAL.1 * scale).round() as u32)
}

/// Gap between the top edge and the island in floating-island placement.
pub const FLOATING_TOP_GAP: i32 = 8;

/// Anti-aliasing tolerance of the hit test: a pointer within this distance
/// of the drawn silhouette counts as on it. Small on purpose: the glass
/// reacts to contact, not to an approaching pointer.
pub const HOVER_SLACK_PX: i32 = 1;

/// The visible island inside the canvas, in canvas-relative pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IslandRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub radius: f32,
}

impl IslandRect {
    pub fn as_array(&self) -> [f32; 4] {
        [self.x, self.y, self.width, self.height]
    }

    /// Whether a canvas-relative point is on the visible shape: the same
    /// rounded rect (corner radius included) the glass draws, tested by its
    /// signed distance, so the transparent corners never count as hover.
    pub fn contains(&self, px: i32, py: i32) -> bool {
        self.signed_distance(px as f32 + 0.5, py as f32 + 0.5) <= HOVER_SLACK_PX as f32
    }

    /// Signed distance from a point to the rounded rect (negative inside).
    pub fn signed_distance(&self, px: f32, py: f32) -> f32 {
        let half_w = self.width * 0.5;
        let half_h = self.height * 0.5;
        let radius = self.radius.clamp(0.0, half_w.min(half_h));
        let qx = (px - (self.x + half_w)).abs() - (half_w - radius);
        let qy = (py - (self.y + half_h)).abs() - (half_h - radius);
        let outside = qx.max(0.0).hypot(qy.max(0.0));
        outside + qx.max(qy).min(0.0) - radius
    }
}

#[cfg(test)]
mod hit_tests {
    use super::IslandRect;

    // The taskbar capsule: 600 × 52, fully round ends.
    const BAR: IslandRect = IslandRect { x: 100.0, y: 100.0, width: 600.0, height: 52.0, radius: 26.0 };

    #[test]
    fn inside_the_capsule_counts() {
        assert!(BAR.contains(400, 125)); // middle
        assert!(BAR.contains(400, 100)); // top edge
        assert!(BAR.contains(110, 126)); // inside the round end
    }

    #[test]
    fn near_but_outside_never_counts() {
        assert!(!BAR.contains(400, 96)); // 4 px above the top edge
        assert!(!BAR.contains(400, 157)); // 5 px below the bottom edge
        assert!(!BAR.contains(94, 126)); // 6 px left of the end
        // The transparent corner of the bounding box is not glass.
        assert!(!BAR.contains(102, 102));
        assert!(!BAR.contains(697, 149));
    }

    #[test]
    fn thin_line_is_hittable_at_the_screen_edge() {
        let line = IslandRect { x: 280.0, y: 0.0, width: 160.0, height: 4.0, radius: 2.0 };
        assert!(line.contains(360, 0));
        assert!(!line.contains(360, 8));
    }
}

/// How the frontend wants the glass to travel to a new rect. Mirrors the
/// CSS transition it runs on the DOM so glass and content move together.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RectTransition {
    pub duration_ms: f32,
    /// CSS cubic-bezier control points `[x1, y1, x2, y2]`.
    pub easing: [f32; 4],
}

impl Default for RectTransition {
    fn default() -> Self {
        Self {
            duration_ms: 320.0,
            easing: [0.32, 0.72, 0.0, 1.0],
        }
    }
}

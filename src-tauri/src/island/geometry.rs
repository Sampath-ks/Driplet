//! Island geometry shared by the hover tracker and the glass surface.
//!
//! The island window is a fixed, transparent canvas big enough for the
//! largest expanded card. The visible island is a rect inside it that the
//! frontend reports; the window ignores the pointer everywhere else so the
//! empty canvas never blocks clicks on whatever is underneath.
//!
//! The webview runs with `--force-device-scale-factor=1`, so CSS pixels
//! are physical pixels and no DPI conversion happens anywhere here.

use serde::{Deserialize, Serialize};

/// Canvas size in physical pixels. Must hold the largest expanded card.
pub const CANVAS_WIDTH: u32 = 720;
pub const CANVAS_HEIGHT: u32 = 480;

/// Gap between the top edge and the island in floating-island placement.
pub const FLOATING_TOP_GAP: i32 = 8;

/// Slack around the island that still counts as "on it", so a pointer
/// resting on the very edge of the screen opens a notch reliably.
pub const HOVER_SLACK_PX: i32 = 4;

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

    /// Whether a canvas-relative point is on the island (with slack).
    pub fn contains(&self, px: i32, py: i32) -> bool {
        let slack = HOVER_SLACK_PX as f32;
        let (px, py) = (px as f32, py as f32);
        px >= self.x - slack
            && px <= self.x + self.width + slack
            && py >= self.y - slack
            && py <= self.y + self.height + slack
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

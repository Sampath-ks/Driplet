//! The liquid-glass backdrop under the island.
//!
//! One surface is created at the full canvas size; island resizes only move
//! the drawn shape inside it (`set_shape_rect_px_eased`), which is a
//! constant-buffer update per frame with no window or swap-chain resizes.

use liquid_glass::{GlassConfig, GlassShape, GlassSurface, SurfaceAnchor};

use super::geometry::{IslandRect, RectTransition};

pub struct IslandGlass {
    surface: Option<GlassSurface>,
    host: isize,
}

impl IslandGlass {
    pub fn new(host: isize) -> Self {
        Self { surface: None, host }
    }

    pub fn is_enabled(&self) -> bool {
        self.surface.is_some()
    }

    /// Creates the surface (spawning or attaching to glass-broker.exe).
    /// Must run on the thread that owns the host window.
    pub fn enable(&mut self, rect: IslandRect) -> Result<(), String> {
        if self.surface.is_some() {
            return Ok(());
        }
        liquid_glass::install_activation_subclass(self.host)?;
        let mut surface = GlassSurface::create(
            self.host,
            GlassConfig {
                corner_radius_px: rect.radius,
                shape: GlassShape::Rounded,
                surface_anchor: SurfaceAnchor::HostBounds,
                // Never capturable: the Global backdrop is a screen capture,
                // so a capturable surface refracts its own previous frame
                // and collapses into an opaque dark blob.
                exclude_from_capture: true,
                ..Default::default()
            },
        )?;
        surface.set_shape_rect_px(rect.as_array(), rect.radius)?;
        self.surface = Some(surface);
        Ok(())
    }

    /// Drops the surface: stops its feed, and the monitor capture with it
    /// when this was the session's last Global surface. Used for the solid
    /// themes, which need no glass at all.
    pub fn disable(&mut self) {
        self.surface = None;
    }

    pub fn move_to(&mut self, rect: IslandRect, transition: RectTransition) -> Result<(), String> {
        let Some(surface) = self.surface.as_mut() else {
            return Ok(());
        };
        if transition.duration_ms <= 0.0 {
            return surface.set_shape_rect_px(rect.as_array(), rect.radius);
        }
        surface.set_shape_rect_px_eased(
            rect.as_array(),
            rect.radius,
            transition.duration_ms / 1000.0,
            transition.easing,
            0.0,
        )
    }

    /// Re-stacks the surface under the host after the host moved.
    pub fn sync_bounds(&mut self) -> Result<(), String> {
        match self.surface.as_mut() {
            Some(surface) => surface.sync_bounds_nonblocking(self.host),
            None => Ok(()),
        }
    }

    pub fn is_paused(&self) -> bool {
        self.surface.as_ref().map_or(true, |surface| surface.is_paused())
    }

    /// Pauses rendering, e.g. while a fullscreen game owns the screen.
    pub fn set_paused(&mut self, paused: bool) {
        if let Some(surface) = self.surface.as_mut() {
            surface.set_paused(paused);
        }
    }
}

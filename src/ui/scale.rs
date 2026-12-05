//! User-selected scaling for responsive UI layouts, independent of text-only scaling.
use std::cell::Cell;

use super::VirtualUi;
use macroquad::prelude::{screen_height, screen_width, vec2, Vec2};

pub const MIN_UI_SCALE: f32 = 0.75;
pub const MAX_UI_SCALE: f32 = 2.0;

thread_local! {
    static UI_SCALE: Cell<f32> = const { Cell::new(1.0) };
}

/// Reject non-finite preferences and constrain the supported zoom range.
pub fn sanitize_ui_scale(scale: f32) -> f32 {
    if scale.is_finite() {
        scale.clamp(MIN_UI_SCALE, MAX_UI_SCALE)
    } else {
        1.0
    }
}

pub fn set_ui_scale(scale: f32) {
    UI_SCALE.with(|value| value.set(sanitize_ui_scale(scale)));
}

pub fn ui_scale() -> f32 {
    UI_SCALE.with(Cell::get)
}

/// Full-window fitting policy for games that lay out content against the viewport.
#[derive(Debug, Clone, Copy)]
pub struct ScreenFit {
    one_to_one_min: Vec2,
    one_to_one_max: Vec2,
    minimum_auto_scale: f32,
}

impl ScreenFit {
    /// Use one window pixel per layout unit between 1280×720 and 1920×1080.
    /// Small windows shrink to 85%, then leave further compaction to the game.
    pub const FULL_HD: Self = Self::new(vec2(1280.0, 720.0), vec2(1920.0, 1080.0), 0.85);

    /// Set the two ends of the one-to-one range and the floor for automatic
    /// scaling. The limiting window dimension controls both axes.
    ///
    /// Panics if sizes are non-finite, non-positive, or out of order, or if
    /// the floor is outside (0, 1].
    pub const fn new(one_to_one_min: Vec2, one_to_one_max: Vec2, minimum_auto_scale: f32) -> Self {
        assert!(one_to_one_min.x > 0.0 && one_to_one_min.y > 0.0);
        assert!(one_to_one_max.x.is_finite() && one_to_one_max.y.is_finite());
        assert!(one_to_one_max.x >= one_to_one_min.x && one_to_one_max.y >= one_to_one_min.y);
        assert!(minimum_auto_scale > 0.0 && minimum_auto_scale <= 1.0);
        Self {
            one_to_one_min,
            one_to_one_max,
            minimum_auto_scale,
        }
    }

    /// Fit the current window and apply the toolkit's UI scale preference on top.
    /// Call once per frame to keep drawing and input aligned after a resize.
    pub fn viewport(self) -> VirtualUi {
        self.for_window_size(vec2(screen_width(), screen_height()), ui_scale())
    }

    /// Fit an explicit window size in logical screen pixels, such as browser
    /// CSS pixels. The preference multiplies the automatic scale. Games own
    /// their compact layout, scrolling, or minimum viewport guard.
    pub fn for_window_size(self, window_size: Vec2, preference_scale: f32) -> VirtualUi {
        let size = if window_size.is_finite() {
            window_size.max(Vec2::ONE)
        } else {
            Vec2::ONE
        };
        let small_window_fit = (size / self.one_to_one_min).min_element();
        let large_window_fit = (size / self.one_to_one_max).min_element();
        let automatic_scale =
            small_window_fit.clamp(self.minimum_auto_scale, 1.0) * large_window_fit.max(1.0);
        let scale = automatic_scale * sanitize_ui_scale(preference_scale);
        VirtualUi {
            logical_width: size.x / scale,
            logical_height: size.y / scale,
            scale,
            offset: Vec2::ZERO,
        }
    }
}

impl VirtualUi {
    /// Full-window UI coordinates. A scale of 0.75 exposes more layout space,
    /// while 2.0 exposes less. Hosts reflow their panels against these bounds;
    /// world rendering uses its own camera and is unaffected.
    pub fn responsive() -> Self {
        Self::from_responsive_screen_size(screen_width(), screen_height(), ui_scale())
    }

    pub fn from_responsive_screen_size(width: f32, height: f32, scale: f32) -> Self {
        let scale = sanitize_ui_scale(scale);
        Self {
            logical_width: width / scale,
            logical_height: height / scale,
            scale,
            offset: macroquad::prelude::Vec2::ZERO,
        }
    }

    /// Responsive viewport using the current user preference. Lay out content
    /// against its logical dimensions, draw with `begin`, and map input with
    /// `screen_to_ui`. Minimum dimensions prevent clipping on small screens;
    /// when necessary the requested scale is reduced to fit them.
    pub fn scaled(min_width: f32, min_height: f32) -> Self {
        Self::from_scaled_screen_size(
            screen_width(),
            screen_height(),
            ui_scale(),
            min_width,
            min_height,
        )
    }

    /// Injected form for responsive layout and input tests without a window.
    pub fn from_scaled_screen_size(
        width: f32,
        height: f32,
        scale: f32,
        min_width: f32,
        min_height: f32,
    ) -> Self {
        let scale = sanitize_ui_scale(scale);
        Self::from_screen_size(
            (width / scale).max(min_width),
            (height / scale).max(min_height),
            width,
            height,
        )
    }
}

#[cfg(test)]
mod tests;

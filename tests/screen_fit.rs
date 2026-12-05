//! Screen fitting composes the UI preference with automatic scaling and DPI.

use macroquad::prelude::{vec2, Vec2};
use macroquad_toolkit::ui::ScreenFit;

#[test]
fn screen_fit_fills_the_window_at_each_scale() {
    for (size, preference, expected_scale) in [
        (vec2(800.0, 560.0), 1.0, 0.85),
        (vec2(1200.0, 675.0), 1.0, 0.9375),
        (vec2(1600.0, 900.0), 1.0, 1.0),
        (vec2(2560.0, 1080.0), 1.0, 1.0),
        (vec2(3840.0, 2160.0), 1.0, 2.0),
        (vec2(3840.0, 2160.0), 1.5, 3.0),
    ] {
        let viewport = ScreenFit::FULL_HD.for_window_size(size, preference);
        assert_eq!(viewport.scale, expected_scale);
        assert_eq!(viewport.offset, Vec2::ZERO);
        assert_eq!(
            viewport.viewport_for_dpi(2.0),
            (0, 0, (size.x * 2.0) as i32, (size.y * 2.0) as i32)
        );
        let point = size * 0.5;
        assert!(
            viewport
                .ui_to_screen(viewport.screen_to_ui(point))
                .distance(point)
                < 0.001
        );
    }
}

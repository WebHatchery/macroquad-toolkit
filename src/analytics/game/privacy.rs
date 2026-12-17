use crate::persistence::{load_json_key, save_json_key};
use macroquad::prelude::*;

const CHOICE_KEY: &str = "analytics_enabled";

pub(super) struct Host {
    pub configure: bool,
    pub disabled: bool,
    pub source: &'static str,
}

#[cfg(target_arch = "wasm32")]
pub(super) fn host() -> Host {
    extern "C" {
        fn analytics_host_flags() -> u32;
    }
    let flags = unsafe { analytics_host_flags() };
    Host {
        configure: flags & 1 != 0,
        disabled: flags & 2 != 0,
        source: if flags & 4 != 0 {
            "itch"
        } else {
            "webhatchery"
        },
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn host() -> Host {
    Host {
        configure: std::env::args_os().any(|arg| arg == "--analytics-settings"),
        disabled: false,
        source: "webhatchery",
    }
}

#[cfg(target_arch = "wasm32")]
pub(super) fn foreground() -> bool {
    extern "C" {
        fn analytics_foreground() -> bool;
    }
    unsafe { analytics_foreground() }
}

#[cfg(target_os = "windows")]
pub(super) fn foreground() -> bool {
    #[link(name = "user32")]
    extern "system" {
        fn GetForegroundWindow() -> *mut std::ffi::c_void;
        fn GetWindowThreadProcessId(window: *mut std::ffi::c_void, process: *mut u32) -> u32;
    }
    let mut foreground_process = 0;
    unsafe {
        GetWindowThreadProcessId(GetForegroundWindow(), &mut foreground_process);
    }
    foreground_process == std::process::id()
}

#[cfg(not(any(target_arch = "wasm32", target_os = "windows")))]
pub(super) fn foreground() -> bool {
    true
}

pub(super) async fn choice(game: &str, configure: bool) -> bool {
    if !configure {
        if let Ok(enabled) = load_json_key::<bool>(game, CHOICE_KEY) {
            return enabled;
        }
    }

    loop {
        if let Some(enabled) = draw_choice() {
            let result = save_json_key(game, CHOICE_KEY, &enabled);
            if let Err(error) = &result {
                macroquad::logging::warn!("Could not save analytics preference: {}", error);
            }
            next_frame().await;
            return enabled && result.is_ok();
        }
        next_frame().await;
    }
}

fn draw_choice() -> Option<bool> {
    clear_background(Color::from_rgba(16, 22, 31, 255));
    let width = (screen_width() - 32.0).clamp(300.0, 540.0);
    let body = "Share anonymous playtime and game progress to help WebHatchery improve its games. Analytics uses a random installation ID and sends no names, emails or save files.";
    let change = if cfg!(target_arch = "wasm32") {
        "Change this later from Gameplay privacy on the game page."
    } else {
        "Change this later by starting the game with --analytics-settings."
    };
    let lines = crate::ui::wrap_text(body, width, 20.0);
    let change_lines = crate::ui::wrap_text(change, width, 18.0);
    let height = 168.0 + lines.len() as f32 * 24.0 + change_lines.len() as f32 * 22.0;
    let scale = ((screen_width() - 16.0) / width)
        .min((screen_height() - 16.0) / height)
        .clamp(0.01, 1.0);
    let visible = vec2(screen_width(), screen_height()) / scale;
    let origin = (visible - vec2(width, height)) / 2.0;
    // For a window target, Camera2D applies its own Y inversion.
    let mut camera = Camera2D::from_display_rect(Rect::new(0.0, 0.0, visible.x, visible.y));
    camera.zoom.y = -camera.zoom.y;
    push_camera_state();
    set_camera(&camera);

    let Vec2 { x: left, y: top } = origin;
    draw_text("Gameplay privacy", left, top + 29.0, 32.0, WHITE);
    let mut y = top + 64.0;
    for line in &lines {
        draw_text(line, left, y, 20.0, WHITE);
        y += 24.0;
    }
    y += 8.0;
    for line in &change_lines {
        draw_text(line, left, y, 18.0, LIGHTGRAY);
        y += 22.0;
    }
    let off = Rect::new(left, y + 4.0, width, 44.0);
    let on = Rect::new(left, off.bottom() + 8.0, width, 44.0);
    draw_button(off, "Keep analytics off", Color::from_rgba(45, 56, 72, 255));
    draw_button(on, "Share analytics", Color::from_rgba(24, 94, 114, 255));

    let released = touches()
        .iter()
        .find(|touch| touch.phase == TouchPhase::Ended)
        .map(|touch| touch.position)
        .or_else(|| is_mouse_button_released(MouseButton::Left).then(|| mouse_position().into()))
        .map(|point| camera.screen_to_world(point));
    pop_camera_state();
    released.and_then(|point| {
        if off.contains(point) {
            Some(false)
        } else if on.contains(point) {
            Some(true)
        } else {
            None
        }
    })
}

fn draw_button(bounds: Rect, label: &str, color: Color) {
    draw_rectangle(bounds.x, bounds.y, bounds.w, bounds.h, color);
    let label_width = measure_text(label, None, 20, 1.0).width;
    draw_text(
        label,
        bounds.center().x - label_width / 2.0,
        bounds.center().y + 6.0,
        20.0,
        WHITE,
    );
}

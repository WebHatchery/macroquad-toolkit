//! Paginated, touch-first common settings panel in caller-supplied coordinates.
use super::{GameSettings, SettingsSession};
use crate::ui::{draw_text_centered_in_box, Pointer};
use macroquad::prelude::*;

/// Only expose systems the game actually uses. All features are opt-in.
#[derive(Debug, Clone, Copy, Default)]
pub struct SettingsFeatures {
    pub audio: bool,
    pub voice: bool,
    pub ui_audio: bool,
    pub ambience: bool,
    pub fullscreen: bool,
    pub ui_scale: bool,
    pub text_scale: bool,
    pub effects: bool,
    /// Autosave on/off.
    pub autosave: bool,
    /// Autosave cadence in seconds, for games that autosave on a timer.
    pub autosave_interval: bool,
    pub controls: bool,
    pub controller: bool,
    pub camera: bool,
    pub camera_rotation: bool,
    /// Frame-rate counter toggle (`GameSettings::show_fps`).
    pub show_fps: bool,
    /// Simulation speed a new run starts at (`GameSettings::default_speed`).
    pub default_speed: bool,
}

/// A game-specific on/off row stored in `GameSettings::flags[key]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SettingsToggle {
    pub key: &'static str,
    pub label: &'static str,
    pub default: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsPanelAction {
    None,
    Apply,
    Cancel,
}

#[derive(Debug, Default)]
pub struct SettingsPanel {
    page: usize,
}

/// Shared touch button for settings extensions. Coordinates match `pointer`.
pub fn panel_button(rect: Rect, label: &str, pointer: Pointer) -> bool {
    draw_rectangle(
        rect.x,
        rect.y,
        rect.w,
        rect.h,
        Color::new(0.16, 0.2, 0.28, 1.0),
    );
    draw_text_centered_in_box(
        label,
        rect.x + 4.0,
        rect.y,
        rect.w - 8.0,
        rect.h,
        18.0,
        WHITE,
    );
    pointer.released && rect.contains(pointer.position)
}

enum Row {
    Toggle(&'static str, fn(&mut GameSettings) -> &mut bool),
    Flag(SettingsToggle),
    /// `GameSettings::default_speed`, shown as a 1x-4x multiplier.
    Speed,
    Number(
        &'static str,
        fn(&mut GameSettings) -> &mut f32,
        f32,
        f32,
        f32,
    ),
}

impl SettingsPanel {
    /// Draw after switching to the UI camera. Pass a rectangle at least
    /// 320x300 logical pixels and a Pointer transformed into the same space.
    /// Call `commit` on Apply, then apply runtime settings only on success.
    pub fn draw(
        &mut self,
        rect: Rect,
        pointer: Pointer,
        session: &mut SettingsSession,
        features: SettingsFeatures,
    ) -> SettingsPanelAction {
        self.draw_with(rect, pointer, session, features, &[])
    }

    /// [`draw`](Self::draw) plus game-specific toggles after the shared rows.
    pub fn draw_with(
        &mut self,
        rect: Rect,
        pointer: Pointer,
        session: &mut SettingsSession,
        features: SettingsFeatures,
        toggles: &[SettingsToggle],
    ) -> SettingsPanelAction {
        let mut rows = Vec::new();
        if features.fullscreen {
            rows.push(Row::Toggle("Fullscreen", |s| &mut s.fullscreen));
        }
        if features.audio {
            rows.push(Row::Number(
                "Master volume",
                |s| &mut s.master_volume,
                0.0,
                1.0,
                0.05,
            ));
            rows.push(Row::Number(
                "Music volume",
                |s| &mut s.music_volume,
                0.0,
                1.0,
                0.05,
            ));
            rows.push(Row::Number(
                "Sound effects",
                |s| &mut s.sfx_volume,
                0.0,
                1.0,
                0.05,
            ));
            rows.push(Row::Toggle("Mute in background", |s| {
                &mut s.mute_when_unfocused
            }));
        }
        if features.voice {
            rows.push(Row::Number(
                "Voice volume",
                |s| &mut s.voice_volume,
                0.0,
                1.0,
                0.05,
            ));
        }
        if features.ui_audio {
            rows.push(Row::Number(
                "UI volume",
                |s| &mut s.ui_volume,
                0.0,
                1.0,
                0.05,
            ));
        }
        if features.ambience {
            rows.push(Row::Number(
                "Ambience",
                |s| &mut s.ambience_volume,
                0.0,
                1.0,
                0.05,
            ));
        }
        if features.ui_scale {
            rows.push(Row::Number(
                "UI scale",
                |s| &mut s.ui_scale,
                crate::ui::MIN_UI_SCALE,
                crate::ui::MAX_UI_SCALE,
                0.1,
            ));
        }
        if features.text_scale {
            rows.push(Row::Number(
                "Text scale",
                |s| &mut s.ui_text_scale,
                0.5,
                3.0,
                0.1,
            ));
        }
        if features.show_fps {
            rows.push(Row::Toggle("Show FPS", |s| &mut s.show_fps));
        }
        if features.effects {
            rows.push(Row::Toggle("Screen shake", |s| &mut s.screen_shake));
            rows.push(Row::Toggle("Reduced motion", |s| &mut s.reduced_motion));
        }
        if features.autosave {
            rows.push(Row::Toggle("Autosave", |s| &mut s.autosave_enabled));
        }
        if features.autosave_interval {
            rows.push(Row::Number(
                "Save interval (seconds)",
                |s| &mut s.autosave_interval,
                5.0,
                600.0,
                5.0,
            ));
        }
        if features.controls {
            rows.push(Row::Number(
                "Mouse X sensitivity",
                |s| &mut s.controls.mouse_sensitivity[0],
                0.1,
                5.0,
                0.1,
            ));
            rows.push(Row::Number(
                "Mouse Y sensitivity",
                |s| &mut s.controls.mouse_sensitivity[1],
                0.1,
                5.0,
                0.1,
            ));
            rows.push(Row::Toggle("Invert X", |s| &mut s.controls.invert_x));
            rows.push(Row::Toggle("Invert Y", |s| &mut s.controls.invert_y));
        }
        if features.controller {
            rows.push(Row::Number(
                "Stick X sensitivity",
                |s| &mut s.controls.stick_sensitivity[0],
                0.1,
                5.0,
                0.1,
            ));
            rows.push(Row::Number(
                "Stick Y sensitivity",
                |s| &mut s.controls.stick_sensitivity[1],
                0.1,
                5.0,
                0.1,
            ));
            rows.push(Row::Number(
                "Stick dead zone",
                |s| &mut s.controls.dead_zone,
                0.0,
                0.95,
                0.05,
            ));
            rows.push(Row::Toggle("Vibration", |s| &mut s.controls.vibration));
            rows.push(Row::Number(
                "Vibration strength",
                |s| &mut s.controls.vibration_strength,
                0.0,
                1.0,
                0.1,
            ));
        }
        if features.camera {
            rows.push(Row::Number(
                "Camera pan speed",
                |s| &mut s.camera.pan_speed,
                0.1,
                5.0,
                0.1,
            ));
            rows.push(Row::Number(
                "Camera zoom speed",
                |s| &mut s.camera.zoom_speed,
                0.1,
                5.0,
                0.1,
            ));
            rows.push(Row::Toggle("Edge scrolling", |s| {
                &mut s.camera.edge_scrolling
            }));
            rows.push(Row::Number(
                "Edge scroll speed",
                |s| &mut s.camera.edge_scroll_speed,
                0.1,
                5.0,
                0.1,
            ));
            rows.push(Row::Number(
                "Camera smoothing",
                |s| &mut s.camera.smoothing,
                0.0,
                1.0,
                0.05,
            ));
        }
        if features.camera_rotation {
            rows.push(Row::Number(
                "Camera rotation speed",
                |s| &mut s.camera.rotation_speed,
                0.1,
                5.0,
                0.1,
            ));
        }
        if features.default_speed {
            rows.push(Row::Speed);
        }
        rows.extend(toggles.iter().copied().map(Row::Flag));
        let fits = rows.len() as f32 * 76.0 + 56.0 <= rect.h;
        let footer = if fits { 56.0 } else { 112.0 };
        let count = ((rect.h - footer) / 76.0).floor().max(1.0) as usize;
        let pages = rows.len().div_ceil(count).max(1);
        self.page = self.page.min(pages - 1);
        for (index, row) in rows
            .into_iter()
            .skip(self.page * count)
            .take(count)
            .enumerate()
        {
            let area = Rect::new(rect.x, rect.y + index as f32 * 76.0, rect.w, 72.0);
            match row {
                Row::Toggle(label, field) => {
                    let value = field(&mut session.draft);
                    if panel_button(
                        area,
                        &format!("{label}: {}", if *value { "On" } else { "Off" }),
                        pointer,
                    ) {
                        *value = !*value;
                    }
                }
                Row::Flag(toggle) => {
                    let value = session.draft.flag(toggle.key, toggle.default);
                    let text = format!("{}: {}", toggle.label, if value { "On" } else { "Off" });
                    if panel_button(area, &text, pointer) {
                        session.draft.set_flag(toggle.key, !value);
                    }
                }
                Row::Speed => speed_row(area, &mut session.draft.default_speed, pointer),
                Row::Number(label, field, min, max, step) => {
                    number_row(
                        area,
                        label,
                        field(&mut session.draft),
                        min,
                        max,
                        step,
                        pointer,
                    );
                }
            }
        }
        let w = (rect.w - 16.0) / 3.0;
        if pages > 1 {
            let nav_y = rect.bottom() - 104.0;
            if panel_button(Rect::new(rect.x, nav_y, w, 48.0), "Previous", pointer) {
                self.page = self.page.saturating_sub(1);
            }
            draw_text_centered_in_box(
                &format!("{} / {pages}", self.page + 1),
                rect.x + w + 8.0,
                nav_y,
                w,
                48.0,
                18.0,
                WHITE,
            );
            if panel_button(Rect::new(rect.right() - w, nav_y, w, 48.0), "Next", pointer) {
                self.page = (self.page + 1).min(pages - 1);
            }
        }
        let y = rect.bottom() - 48.0;
        if panel_button(Rect::new(rect.x, y, w, 48.0), "Defaults", pointer) {
            session.reset_defaults();
        }
        if panel_button(Rect::new(rect.x + w + 8.0, y, w, 48.0), "Cancel", pointer) {
            session.cancel();
            return SettingsPanelAction::Cancel;
        }
        if panel_button(Rect::new(rect.right() - w, y, w, 48.0), "Apply", pointer) {
            return SettingsPanelAction::Apply;
        }
        SettingsPanelAction::None
    }
}

fn speed_row(rect: Rect, speed: &mut i32, pointer: Pointer) {
    draw_text_centered_in_box(
        &format!("New game speed: {}x", (*speed).max(1)),
        rect.x + 52.0,
        rect.y,
        rect.w - 104.0,
        rect.h,
        18.0,
        WHITE,
    );
    if panel_button(Rect::new(rect.x, rect.y, 48.0, rect.h), "-", pointer) {
        *speed = (*speed - 1).clamp(1, 4);
    }
    if panel_button(
        Rect::new(rect.right() - 48.0, rect.y, 48.0, rect.h),
        "+",
        pointer,
    ) {
        *speed = (*speed + 1).clamp(1, 4);
    }
}

/// Numeric adjustment with explicit tap targets, actual values, and bounds.
pub fn number_row(
    rect: Rect,
    label: &str,
    value: &mut f32,
    min: f32,
    max: f32,
    step: f32,
    pointer: Pointer,
) {
    draw_text_centered_in_box(
        &format!("{label}: {value:.2}"),
        rect.x + 52.0,
        rect.y,
        rect.w - 104.0,
        rect.h,
        18.0,
        WHITE,
    );
    if panel_button(Rect::new(rect.x, rect.y, 48.0, rect.h), "-", pointer) {
        *value = (*value - step).clamp(min, max);
    }
    if panel_button(
        Rect::new(rect.right() - 48.0, rect.y, 48.0, rect.h),
        "+",
        pointer,
    ) {
        *value = (*value + step).clamp(min, max);
    }
}

//! The full-window settings frame: title, tabs, and the space left for content.
//!
//! Every tab, shared or supplied by the game, is drawn inside this one frame.
use super::{menu_style, panel::styled_button, MenuStyle};
use crate::ui::{
    draw_text_centered_in_box_ex, measure_text_size, prepare_font_text,
    truncate_text_to_width_with_style, Pointer, TextStyle,
};
use macroquad::prelude::*;

/// Where a settings page puts its content. All sizes are in the caller's
/// coordinates; multiply design sizes by `scale`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct SettingsWindow {
    pub scale: f32,
    /// Everything under the header, down to the bottom margin.
    pub content: Rect,
    /// An inactive tab that was chosen this frame.
    pub chosen_tab: Option<usize>,
}

/// Text and controls grow with the window beyond a 1440x810 layout.
pub(super) fn settings_scale(area: Rect) -> f32 {
    (area.w / 1440.0).min(area.h / 810.0).clamp(1.0, 4.0)
}

/// Fill `area` with the settings frame and return the content space.
pub(crate) fn draw_settings_window(
    area: Rect,
    title: &str,
    tabs: &[&str],
    active: usize,
    pointer: Pointer,
) -> SettingsWindow {
    let style = menu_style();
    let scale = settings_scale(area);
    let compact = area.w < 640.0 || area.h < 480.0;
    let margin = if compact { 12.0 } else { 32.0 * scale };
    let inner = Rect::new(
        area.x + margin,
        area.y + margin,
        area.w - margin * 2.0,
        area.h - margin * 2.0,
    );
    let title_size = if compact { 28.0 } else { 38.0 * scale };
    prepare_text(&style, title_size, scale);
    if let Some(painter) = super::menu_painter() {
        (painter.background)(area);
    } else {
        draw_rectangle(area.x, area.y, area.w, area.h, style.background);
    }

    let tab_h = 44.0 * scale;
    // A short window has no height to spare for a separate title row.
    let inline = area.h < 480.0 && area.w >= 560.0 && !tabs.is_empty();
    let title_h = if inline {
        tab_h
    } else if compact {
        36.0
    } else {
        52.0 * scale
    };
    draw_label(
        title,
        Rect::new(inner.x, inner.y, inner.w, title_h),
        style.heading(title_size, style.text),
    );

    let (tab_x, tab_y) = if inline {
        (inner.x + 160.0, inner.y)
    } else {
        (inner.x, inner.y + title_h + 8.0 * scale)
    };
    let mut bottom = inner.y + title_h;
    let mut chosen_tab = None;
    if !tabs.is_empty() {
        bottom = tab_y + tab_h;
        let gap = 8.0 * scale;
        let share = (inner.right() - tab_x - gap * (tabs.len() - 1) as f32) / tabs.len() as f32;
        let width = share.min(300.0 * scale);
        for (index, label) in tabs.iter().enumerate() {
            let rect = Rect::new(tab_x + index as f32 * (width + gap), tab_y, width, tab_h);
            if index == active {
                draw_text_centered_in_box_ex(
                    label,
                    rect.x + 4.0,
                    rect.y,
                    rect.w - 8.0,
                    rect.h,
                    style.heading(20.0 * scale, style.accent),
                );
                let line = 3.0 * scale;
                draw_rectangle(rect.x, rect.bottom() - line, rect.w, line, style.accent);
            } else if styled_button(
                rect,
                label,
                pointer,
                style.heading(20.0 * scale, style.text),
                false,
            ) {
                chosen_tab = Some(index);
            }
        }
    }
    draw_line(inner.x, bottom, inner.right(), bottom, 1.0, style.edge);
    let top = bottom + if compact { 8.0 } else { 20.0 * scale };
    SettingsWindow {
        scale,
        content: Rect::new(inner.x, top, inner.w, inner.bottom() - top),
        chosen_tab,
    }
}

/// Cache the page's glyphs before any are batched, so the first frame at a new
/// window size does not draw from an atlas that is still growing.
fn prepare_text(style: &MenuStyle, title_size: f32, scale: f32) {
    let ascii: String = (' '..='~').collect();
    let prepare = |styles: &[TextStyle<'_>]| {
        let samples: Vec<_> = styles
            .iter()
            .map(|text| (text.params().font_size, ascii.as_str()))
            .collect();
        if let Some(font) = styles.first().and_then(TextStyle::resolved_font) {
            prepare_font_text(font, &samples);
        }
    };
    prepare(&[
        style.heading(title_size, style.text),
        style.heading(22.0 * scale, style.text),
        style.heading(20.0 * scale, style.text),
    ]);
    prepare(&[
        style.body(20.0 * scale, style.text),
        style.body(18.0 * scale, style.text),
    ]);
}

/// A section heading with a rule along the bottom of `rect`.
pub(super) fn settings_heading(rect: Rect, label: &str, scale: f32) {
    let style = menu_style();
    draw_label(label, rect, style.heading(22.0 * scale, style.accent));
    let faint = Color {
        a: 0.45,
        ..style.edge
    };
    draw_line(
        rect.x,
        rect.bottom(),
        rect.right(),
        rect.bottom(),
        1.0,
        faint,
    );
}

/// A left-aligned setting name, shortened to fit `rect`.
pub(super) fn settings_label(rect: Rect, label: &str, scale: f32) {
    let style = menu_style();
    draw_label(label, rect, style.body(20.0 * scale, style.text));
}

/// A settings control in the shared style. `selected` marks the current
/// choice of a group.
pub(super) fn settings_button(
    rect: Rect,
    label: &str,
    selected: bool,
    scale: f32,
    pointer: Pointer,
) -> bool {
    let style = menu_style();
    styled_button(
        rect,
        label,
        pointer,
        style.body(18.0 * scale, style.text),
        selected,
    )
}

fn draw_label(label: &str, rect: Rect, style: TextStyle<'_>) {
    let label = truncate_text_to_width_with_style(label, rect.w, style);
    // Centre on cap height so every label in a row shares a baseline.
    let cap = measure_text_size("H", style).height;
    draw_text_ex(
        &label,
        rect.x,
        rect.y + (rect.h + cap) * 0.5,
        style.params(),
    );
}

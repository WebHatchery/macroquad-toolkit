//! Paginated, touch-first common settings panel in caller-supplied coordinates.
use super::rows::{sections, NumberRow, Row, Section};
use super::window::{settings_button, settings_heading, settings_label, settings_scale};
use super::{menu_style, SettingsExtension, SettingsSession};
use crate::ui::{draw_text_centered_in_box_ex, measure_text_size, Pointer, TextStyle};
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

/// What one tab of the settings page shows. Tab 0 is General.
#[derive(Clone, Copy)]
pub(crate) struct SettingsPage<'a> {
    pub(crate) tab: usize,
    pub(crate) features: SettingsFeatures,
    pub(crate) toggles: &'a [SettingsToggle],
}

/// The unsaved edits a page works on.
pub(crate) struct Draft<'a> {
    pub(crate) session: &'a mut SettingsSession,
    pub(crate) extension: &'a mut SettingsExtension,
}

impl Draft<'_> {
    /// Defaults apply to the visible tab, not to edits the player cannot see.
    fn reset(&mut self, tab: usize) {
        if tab == 0 {
            self.session.reset_defaults();
        }
        for choice in self.extension.choices_mut(tab) {
            choice.value = choice.default;
        }
    }
}

/// Shared touch button for settings extensions. Coordinates match `pointer`.
pub fn panel_button(rect: Rect, label: &str, pointer: Pointer) -> bool {
    settings_button(rect, label, false, 1.0, pointer)
}

pub(super) fn styled_button(
    rect: Rect,
    label: &str,
    pointer: Pointer,
    text: TextStyle<'_>,
    selected: bool,
) -> bool {
    if let Some(painter) = super::menu_painter() {
        (painter.button)(rect, label, pointer, text, selected);
        return pointer.released_on(rect);
    }
    let style = menu_style();
    let fill = if pointer.hovering_over(rect) || pointer.pressing(rect) {
        style.control_hover
    } else {
        style.control
    };
    draw_rectangle(rect.x, rect.y, rect.w, rect.h, fill);
    if selected {
        draw_rectangle_lines(rect.x, rect.y, rect.w, rect.h, 4.0, style.accent);
    }
    draw_text_centered_in_box_ex(label, rect.x + 4.0, rect.y, rect.w - 8.0, rect.h, text);
    pointer.released_on(rect)
}

/// One slot in a column: a section heading, or a row of that section.
#[derive(Clone, Copy)]
enum Cell {
    Heading(usize),
    Row(usize, usize),
}

/// Fill columns of `limit` slots, keeping a section whole when it fits one.
/// Returns `None` when a section is too long and `split` is not allowed.
fn flow(sections: &[Section], limit: usize, split: bool) -> Option<Vec<Vec<Cell>>> {
    let mut columns: Vec<Vec<Cell>> = vec![Vec::new()];
    for (index, section) in sections.iter().enumerate() {
        let size = section.rows.len() + 1;
        if size > limit && !split {
            return None;
        }
        let used = columns.last().map_or(0, Vec::len);
        // A long section may start here, but never with a heading alone.
        let starts_here = used + size <= limit || (size > limit && used + 2 <= limit);
        if used > 0 && !starts_here {
            columns.push(Vec::new());
        }
        let cells = std::iter::once(Cell::Heading(index))
            .chain((0..section.rows.len()).map(|row| Cell::Row(index, row)));
        for cell in cells {
            if columns.last().is_some_and(|column| column.len() >= limit) {
                columns.push(Vec::new());
            }
            if let Some(column) = columns.last_mut() {
                column.push(cell);
            }
        }
    }
    Some(columns)
}

/// Balance the sections over one page if they fit, otherwise fill pages.
fn arrange(sections: &[Section], capacity: usize, per_page: usize) -> Vec<Vec<Cell>> {
    (1..=capacity)
        .find_map(|limit| flow(sections, limit, false).filter(|columns| columns.len() <= per_page))
        .or_else(|| flow(sections, capacity, true))
        .unwrap_or_default()
}

impl SettingsPanel {
    /// Draw after switching to the UI camera. Pass a rectangle at least
    /// 320x300 logical pixels and a Pointer transformed into the same space;
    /// wide rectangles use two columns and larger text.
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
        let page = SettingsPage {
            tab: 0,
            features,
            toggles,
        };
        let mut draft = Draft {
            session,
            extension: &mut SettingsExtension::default(),
        };
        self.draw_page((rect, settings_scale(rect)), pointer, &mut draft, page)
    }

    pub(crate) fn draw_page(
        &mut self,
        (rect, scale): (Rect, f32),
        pointer: Pointer,
        draft: &mut Draft<'_>,
        content: SettingsPage<'_>,
    ) -> SettingsPanelAction {
        let sections = &sections(content, draft.extension);
        let button_h = 48.0 * scale;
        let pitch = 56.0 * scale;
        let gap = 40.0 * scale;
        let per_page = if rect.w >= 880.0 * scale { 2 } else { 1 };
        // Wide windows page from the footer row; narrow ones need a second row.
        let wide = rect.w >= 760.0 * scale;
        let slots = |footer: f32| ((rect.h - footer) / pitch).floor().max(2.0) as usize;
        let mut columns = arrange(sections, slots(pitch), per_page);
        if columns.len() > per_page && !wide {
            columns = arrange(sections, slots(pitch * 2.0), per_page);
        }
        let pages = columns.len().div_ceil(per_page).max(1);
        self.page = self.page.min(pages - 1);

        let width = (rect.w - gap * (per_page - 1) as f32) / per_page as f32;
        let page = columns.iter().skip(self.page * per_page).take(per_page);
        for (column, cells) in page.enumerate() {
            let x = rect.x + column as f32 * (width + gap);
            for (slot, cell) in cells.iter().enumerate() {
                let area = Rect::new(x, rect.y + slot as f32 * pitch, width, button_h);
                match *cell {
                    Cell::Heading(section) => {
                        settings_heading(area, &sections[section].title, scale);
                    }
                    Cell::Row(section, row) => {
                        let row = &sections[section].rows[row];
                        draw_row((area, scale), row, draft, content.tab, pointer);
                    }
                }
            }
        }
        if pages > 1 {
            let row = if wide { 1.0 } else { 2.0 };
            let y = rect.bottom() - button_h - (row - 1.0) * pitch;
            self.draw_pager(rect, y, pages, scale, pointer);
        }
        draw_footer(rect, scale, draft, content.tab, pointer)
    }

    fn draw_pager(&mut self, rect: Rect, y: f32, pages: usize, scale: f32, pointer: Pointer) {
        let button = vec2(100.0, 48.0) * scale;
        let half = 146.0 * scale;
        let center = rect.center().x;
        let previous = Rect::new(center - half, y, button.x, button.y);
        if settings_button(previous, "Previous", false, scale, pointer) {
            self.page = self.page.saturating_sub(1);
        }
        let next = Rect::new(center + half - button.x, y, button.x, button.y);
        if settings_button(next, "Next", false, scale, pointer) {
            self.page = (self.page + 1).min(pages - 1);
        }
        let style = menu_style();
        draw_text_centered_in_box_ex(
            &format!("{} / {pages}", self.page + 1),
            previous.right(),
            y,
            next.x - previous.right(),
            button.y,
            style.body(18.0 * scale, style.text),
        );
    }
}

fn draw_footer(
    rect: Rect,
    scale: f32,
    draft: &mut Draft<'_>,
    tab: usize,
    pointer: Pointer,
) -> SettingsPanelAction {
    let gap = 8.0 * scale;
    let h = 48.0 * scale;
    let w = ((rect.w - gap * 2.0) / 3.0).min(180.0 * scale);
    // Keep the pager clear of the buttons at the narrowest one-row width.
    let w = if rect.w >= 760.0 * scale {
        w.min((rect.w - 308.0 * scale) / 4.0)
    } else {
        w
    };
    let y = rect.bottom() - h;
    let button =
        |x: f32, label: &str| settings_button(Rect::new(x, y, w, h), label, false, scale, pointer);
    if button(rect.x, "Defaults") {
        draft.reset(tab);
    }
    if button(rect.right() - w * 2.0 - gap, "Cancel") {
        draft.session.cancel();
        return SettingsPanelAction::Cancel;
    }
    if button(rect.right() - w, "Apply") {
        return SettingsPanelAction::Apply;
    }
    SettingsPanelAction::None
}

/// Setting name on the left, its control on the right.
fn draw_row(
    (area, scale): (Rect, f32),
    row: &Row,
    edits: &mut Draft<'_>,
    tab: usize,
    pointer: Pointer,
) {
    let w = (area.w * 0.54).min(340.0 * scale);
    let control = Rect::new(area.right() - w, area.y, w, area.h);
    let name = Rect::new(area.x, area.y, area.w - w - 12.0 * scale, area.h);
    let draft = &mut edits.session.draft;
    match row {
        Row::Toggle(label, field) => {
            settings_label(name, label, scale);
            let value = field(draft);
            if on_off(control, *value, scale, pointer) {
                *value = !*value;
            }
        }
        Row::Flag(toggle) => {
            settings_label(name, toggle.label, scale);
            let value = draft.flag(toggle.key, toggle.default);
            if on_off(control, value, scale, pointer) {
                draft.set_flag(toggle.key, !value);
            }
        }
        Row::Speed => {
            settings_label(name, "New game speed", scale);
            let speed = draft.default_speed.clamp(1, 4);
            let step = stepper(control, &format!("{speed}x"), None, scale, pointer);
            if step != 0 {
                draft.default_speed = (speed + step).clamp(1, 4);
            }
        }
        Row::Number(row) => {
            settings_label(name, row.label, scale);
            number_control(control, row, (row.field)(draft), scale, pointer);
        }
        Row::Choice(section, index) => {
            let choice = &mut edits.extension.sections_mut(tab)[*section].choices[*index];
            if let [off, on] = choice.options.as_slice() {
                settings_label(name, &choice.label, scale);
                let label = if choice.value == 1 { on } else { off };
                if settings_button(control, label, choice.value == 1, scale, pointer) {
                    choice.value = 1 - choice.value.min(1);
                }
            } else {
                let (name, control) = wide_control(area, scale);
                settings_label(name, &choice.label, scale);
                let current = Some(choice.value);
                if let Some(value) = segments(control, &choice.options, current, scale, pointer) {
                    choice.value = value;
                }
            }
        }
        Row::SetAll => {
            let Some((_, options, current)) = edits.extension.set_all(tab) else {
                return;
            };
            if let Some(value) = segments(area, options, current, scale, pointer) {
                for choice in edits.extension.choices_mut(tab) {
                    choice.value = value;
                }
            }
        }
    }
}

/// Name and control areas for a row of three or more options.
fn wide_control(area: Rect, scale: f32) -> (Rect, Rect) {
    let w = (area.w * 0.62).min(440.0 * scale);
    (
        Rect::new(area.x, area.y, area.w - w - 12.0 * scale, area.h),
        Rect::new(area.right() - w, area.y, w, area.h),
    )
}

/// One button per option, sized by its text; returns the option chosen.
fn segments(
    rect: Rect,
    options: &[String],
    current: Option<usize>,
    scale: f32,
    pointer: Pointer,
) -> Option<usize> {
    let style = menu_style();
    let text = style.body(18.0 * scale, style.text);
    let widths: Vec<f32> = options
        .iter()
        .map(|option| measure_text_size(option, text).width)
        .collect();
    let gap = 4.0 * scale;
    let count = options.len().max(1) as f32;
    let spare = rect.w - gap * (count - 1.0) - widths.iter().sum::<f32>();
    let mut x = rect.x;
    let mut chosen = None;
    for (index, (option, width)) in options.iter().zip(&widths).enumerate() {
        let w = (width + spare / count).max(0.0);
        let button = Rect::new(x, rect.y, w, rect.h);
        if settings_button(button, option, current == Some(index), scale, pointer) {
            chosen = Some(index);
        }
        x += w + gap;
    }
    chosen
}

fn on_off(rect: Rect, value: bool, scale: f32, pointer: Pointer) -> bool {
    settings_button(
        rect,
        if value { "On" } else { "Off" },
        value,
        scale,
        pointer,
    )
}

fn number_control(rect: Rect, row: &NumberRow, value: &mut f32, scale: f32, pointer: Pointer) {
    let text = if row.max >= 100.0 {
        format!("{value:.0}")
    } else {
        format!("{:.0}%", *value * 100.0)
    };
    let filled = (*value - row.min) / (row.max - row.min);
    let step = stepper(rect, &text, Some(filled), scale, pointer);
    if step != 0 {
        *value = (*value + step as f32 * row.step).clamp(row.min, row.max);
    }
}

/// Minus and plus buttons around a value; returns the step chosen.
fn stepper(rect: Rect, text: &str, filled: Option<f32>, scale: f32, pointer: Pointer) -> i32 {
    let style = menu_style();
    let w = 48.0 * scale;
    let minus = Rect::new(rect.x, rect.y, w, rect.h);
    let plus = Rect::new(rect.right() - w, rect.y, w, rect.h);
    let middle = Rect::new(minus.right(), rect.y, plus.x - minus.right(), rect.h);
    draw_text_centered_in_box_ex(
        text,
        middle.x,
        middle.y,
        middle.w,
        middle.h,
        style.body(18.0 * scale, style.text),
    );
    if let Some(filled) = filled {
        let inset = 12.0 * scale;
        let bar = Rect::new(
            middle.x + inset,
            middle.bottom() - 8.0 * scale,
            middle.w - inset * 2.0,
            4.0 * scale,
        );
        draw_rectangle(bar.x, bar.y, bar.w, bar.h, style.control);
        let fill = bar.w * filled.clamp(0.0, 1.0);
        draw_rectangle(bar.x, bar.y, fill, bar.h, style.accent);
    }
    if settings_button(minus, "-", false, scale, pointer) {
        return -1;
    }
    if settings_button(plus, "+", false, scale, pointer) {
        return 1;
    }
    0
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
    let style = menu_style();
    draw_text_centered_in_box_ex(
        &format!("{label}: {value:.2}"),
        rect.x + 52.0,
        rect.y,
        rect.w - 104.0,
        rect.h,
        style.body(18.0, style.text),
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

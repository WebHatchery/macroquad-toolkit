//! Drawing and pointer handling for the menu, always in screen space.
use super::state::{MainItem, MenuView};
use super::{quit_game, with};
use crate::settings::{
    draw_settings_window, menu_painter, menu_style, panel_button, Draft, GameSettings,
    SettingsFeatures, SettingsPage, SettingsPanelAction,
};
use crate::ui::{draw_text_centered_in_box_ex, Pointer};
use macroquad::prelude::*;

/// The frozen game frame is tinted rather than covered, so the composited
/// frame stays opaque (screenshots of a translucent cover come out washed out).
const BACKDROP: Color = Color::new(0.36, 0.36, 0.4, 1.0);

/// Apply the settings the game exposes. Fields a game does not surface are
/// left to the game, so the menu never overrides a game's own UI scale or
/// knocks a browser out of fullscreen.
pub(crate) fn apply_runtime(settings: &GameSettings, features: SettingsFeatures) {
    apply_runtime_ex(settings, features, true);
}

/// `gesture`: browsers refuse fullscreen without a user gesture, so a saved
/// fullscreen preference is applied at startup only natively.
pub(crate) fn apply_runtime_ex(settings: &GameSettings, features: SettingsFeatures, gesture: bool) {
    if features.fullscreen && (gesture || !cfg!(target_arch = "wasm32")) {
        macroquad::window::set_fullscreen(settings.fullscreen);
    }
    if features.ui_scale {
        crate::ui::set_ui_scale(settings.ui_scale);
    }
    if features.text_scale {
        crate::ui::set_ui_text_scale(settings.ui_text_scale);
    }
    if features.effects {
        settings.apply_effects();
    }
}

/// Copy the frame the game just drew, so the menu can sit over it.
fn grab_screen() -> Texture2D {
    set_default_camera();
    // Queue a no-op draw so the flush below binds the default framebuffer
    // even if the game's last pass targeted a render texture.
    draw_rectangle(-4.0, -4.0, 1.0, 1.0, Color::new(0.0, 0.0, 0.0, 0.0));
    unsafe { get_internal_gl().flush() };
    let (w, h) = macroquad::miniquad::window::screen_size();
    // A texture of our own: a render target's texture is freed with its
    // render pass, and its GL name then gets reused under us.
    let image = Image::gen_image_color(w.max(1.0) as u16, h.max(1.0) as u16, BLACK);
    let texture = Texture2D::from_image(&image);
    texture.set_filter(FilterMode::Linear);
    texture.grab_screen();
    texture
}

pub(crate) fn snapshot_and_draw() {
    let texture = grab_screen();
    with(|menu| menu.snapshot = Some(texture));
    draw_open_menu();
}

pub(crate) fn draw_open_menu() {
    set_default_camera();
    let (sw, sh) = (screen_width(), screen_height());
    clear_background(BLACK);
    if let Some(texture) = with(|menu| menu.snapshot.clone()) {
        draw_texture_ex(
            &texture,
            0.0,
            0.0,
            BACKDROP,
            DrawTextureParams {
                dest_size: Some(vec2(sw, sh)),
                flip_y: true,
                ..Default::default()
            },
        );
    }
    let pointer = Pointer::read(|p| p);
    let quit = match with(|menu| menu.view()) {
        MenuView::Main => draw_main(sw, sh, pointer),
        MenuView::Settings => {
            draw_settings(sw, sh, pointer);
            false
        }
        MenuView::Closed => false,
    };
    if quit {
        quit_game();
    }
}

fn card(rect: Rect, title: &str) {
    let style = menu_style();
    if let Some(painter) = menu_painter() {
        (painter.card)(rect);
    } else {
        draw_rectangle(rect.x, rect.y, rect.w, rect.h, style.card);
        draw_rectangle_lines(rect.x, rect.y, rect.w, rect.h, 2.0, style.edge);
    }
    draw_text_centered_in_box_ex(
        title,
        rect.x,
        rect.y + 8.0,
        rect.w,
        40.0,
        style.heading(30.0, style.text),
    );
}

fn label(item: MainItem) -> &'static str {
    match item {
        MainItem::Shared(index) => with(|menu| {
            menu.menu_actions
                .get(index)
                .map_or("", |action| action.label)
        }),
        MainItem::Custom(index) => {
            with(|menu| menu.actions.get(index).map_or("", |action| action.label))
        }
        MainItem::Resume => "Resume",
        MainItem::Settings => "Settings",
        MainItem::ExitToMenu => "Exit to Menu",
        MainItem::ExitGame => "Exit Game",
    }
}

/// Returns true when Exit Game was chosen.
fn draw_main(sw: f32, sh: f32, pointer: Pointer) -> bool {
    let (items, in_game) = with(|menu| (menu.main_items(), menu.in_game));
    let count = items.len();
    let selected = with(|menu| {
        if is_key_pressed(KeyCode::Down) || is_key_pressed(KeyCode::S) {
            menu.selected = (menu.selected + 1) % count;
        }
        if is_key_pressed(KeyCode::Up) || is_key_pressed(KeyCode::W) {
            menu.selected = (menu.selected + count - 1) % count;
        }
        menu.selected = menu.selected.min(count - 1);
        menu.selected
    });
    let button_h = 52.0;
    let gap = 10.0;
    let w = (sw - 32.0).clamp(220.0, 380.0);
    let h = 64.0 + count as f32 * (button_h + gap) + 14.0;
    let rect = Rect::new((sw - w) / 2.0, ((sh - h) / 2.0).max(8.0), w, h);
    card(rect, if in_game { "Paused" } else { "Menu" });
    let keyboard = is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::KpEnter);
    let style = menu_style();
    let mut chosen = None;
    for (index, item) in items.iter().enumerate() {
        let button = Rect::new(
            rect.x + 20.0,
            rect.y + 64.0 + index as f32 * (button_h + gap),
            rect.w - 40.0,
            button_h,
        );
        if pointer.hovering_over(button) {
            with(|menu| menu.selected = index);
        }
        let focused = index == selected;
        let clicked = if let Some(painter) = menu_painter() {
            (painter.button)(
                button,
                label(*item),
                pointer,
                style.body(18.0, style.text),
                focused,
            );
            pointer.released_on(button)
        } else {
            let clicked = panel_button(button, label(*item), pointer);
            if focused {
                draw_rectangle_lines(button.x, button.y, button.w, button.h, 3.0, style.accent);
            }
            clicked
        };
        if clicked || (focused && keyboard) {
            chosen = Some(*item);
        }
    }
    chosen.is_some_and(|item| with(|menu| menu.activate(item)))
}

/// The settings page fills the window, wherever it was opened from.
fn draw_settings(sw: f32, sh: f32, pointer: Pointer) {
    let (mut tabs, tab, page) = with(|menu| {
        let tabs = menu.extension_draft.tabs.iter();
        let tabs: Vec<_> = tabs.map(|tab| tab.label.clone()).collect();
        (tabs, menu.tab, menu.settings_page)
    });
    tabs.insert(0, "General".to_owned());
    // A page the game draws itself sits after the tabs drawn here.
    tabs.extend(page.map(|page| page.label.to_owned()));
    let mut labels: Vec<_> = tabs.iter().map(String::as_str).collect();
    if labels.len() == 1 {
        labels.clear();
    }
    let area = Rect::new(0.0, 0.0, sw, sh);
    let window = draw_settings_window(area, "Settings", &labels, tab, pointer);
    if let Some(chosen) = window.chosen_tab {
        with(|menu| match page {
            Some(page) if chosen + 1 == tabs.len() => menu.visit_page(page),
            _ => menu.select_tab(chosen),
        });
        return;
    }
    let mut body = window.content;
    let error = with(|menu| menu.error.clone());
    if error.is_some() {
        body.h -= 32.0 * window.scale;
    }
    let action = with(|menu| {
        let features = menu.features;
        let toggles = menu.toggles.clone();
        let mut panel = std::mem::take(&mut menu.panel);
        let action = match menu.session.as_mut() {
            Some(session) => {
                let mut draft = Draft {
                    session,
                    extension: &mut menu.extension_draft,
                };
                let page = SettingsPage {
                    tab,
                    features,
                    toggles: &toggles,
                };
                panel.draw_page((body, window.scale), pointer, &mut draft, page)
            }
            None => SettingsPanelAction::Cancel,
        };
        menu.panel = panel;
        action
    });
    if let Some(error) = error {
        let style = menu_style();
        draw_text_centered_in_box_ex(
            &error,
            body.x,
            body.bottom() + 4.0,
            body.w,
            28.0 * window.scale,
            style.body(16.0 * window.scale, RED),
        );
    }
    match action {
        SettingsPanelAction::Apply => {
            let applied = with(|menu| {
                let name = menu.game_name.clone();
                let features = menu.features;
                menu.apply_with(|s| s.save(&name)).map(|s| (s, features))
            });
            if let Some((settings, features)) = applied {
                apply_runtime(&settings, features);
            }
        }
        SettingsPanelAction::Cancel => with(|menu| menu.cancel_settings()),
        SettingsPanelAction::None => {}
    }
}

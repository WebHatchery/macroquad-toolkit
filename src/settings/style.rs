//! Colours and fonts shared by the settings window and the pause menu.
use crate::ui::TextStyle;
use macroquad::prelude::*;
use std::cell::RefCell;

/// A game's look for the shared menus. Fonts default to the toolkit UI font.
#[derive(Debug, Clone)]
pub struct MenuStyle {
    /// Opaque fill behind the full-window settings page.
    pub background: Color,
    /// Fill of the pause-menu card.
    pub card: Color,
    pub control: Color,
    pub control_hover: Color,
    pub edge: Color,
    pub accent: Color,
    pub text: Color,
    pub heading_font: Option<Font>,
    pub body_font: Option<Font>,
}

impl Default for MenuStyle {
    fn default() -> Self {
        Self {
            background: Color::new(0.05, 0.065, 0.095, 1.0),
            card: Color::new(0.07, 0.09, 0.13, 0.97),
            control: Color::new(0.16, 0.2, 0.28, 1.0),
            control_hover: Color::new(0.22, 0.28, 0.39, 1.0),
            edge: Color::new(0.45, 0.55, 0.75, 1.0),
            accent: Color::new(1.0, 0.82, 0.35, 1.0),
            text: WHITE,
            heading_font: None,
            body_font: None,
        }
    }
}

impl MenuStyle {
    pub fn heading(&self, size: f32, color: Color) -> TextStyle<'_> {
        styled(self.heading_font.as_ref(), size, color)
    }

    pub fn body(&self, size: f32, color: Color) -> TextStyle<'_> {
        styled(self.body_font.as_ref(), size, color)
    }
}

fn styled(font: Option<&Font>, size: f32, color: Color) -> TextStyle<'_> {
    let style = TextStyle::new(size, color);
    match font {
        Some(font) => style.with_font(font),
        None => style,
    }
}

thread_local! {
    static STYLE: RefCell<MenuStyle> = RefCell::new(MenuStyle::default());
}

/// Dress the shared menus in the game's own palette and fonts.
pub fn set_menu_style(style: MenuStyle) {
    STYLE.with(|slot| *slot.borrow_mut() = style);
}

/// The style the shared menus currently use.
pub fn menu_style() -> MenuStyle {
    STYLE.with(|slot| slot.borrow().clone())
}

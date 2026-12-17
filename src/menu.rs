//! The shared in-game menu: Escape pause menu, settings page, and exit.
//!
//! Every game gets the same three things from this module:
//!
//! - **Escape opens a menu** with Resume, Settings, Exit to Menu (only while
//!   a run is in progress) and Exit Game, plus any game entries registered
//!   with [`set_menu_actions`] (always) or [`set_pause_actions`] (in game).
//! - **One full-window settings page** — the toolkit [`SettingsPanel`](crate::settings::SettingsPanel) — with volume
//!   controls always present, even in games that have no audio yet.
//! - **An exit path** for title screens: [`quit_game`].
//!
//! The menu is a per-thread singleton so deep state machines can reach it
//! (`menu::open_settings()` from a title button) without plumbing. A game
//! wires it into its main loop once:
//!
//! ```no_run
//! use macroquad_toolkit::menu::{self, MenuEvent};
//! use macroquad_toolkit::settings::SettingsFeatures;
//! # async fn run() {
//! menu::install("my_game", SettingsFeatures::default());
//! loop {
//!     if menu::begin_frame() {
//!         // update + draw the game as usual
//!         menu::end_frame();
//!     }
//!     while let Some(event) = menu::take_event() {
//!         match event {
//!             MenuEvent::ExitToMenu => { /* return to the title screen */ }
//!             MenuEvent::SettingsApplied(_settings) => { /* re-apply audio */ }
//!             MenuEvent::Action(_id) => { /* a set_pause_actions / set_menu_actions entry */ }
//!         }
//!     }
//!     macroquad::window::next_frame().await;
//! }
//! # }
//! ```
//!
//! While the menu is open the game neither updates nor draws: the menu paints
//! a frozen copy of the last game frame behind itself, so immediate-mode
//! buttons in the game cannot fire through the overlay.
//!
//! **Escape arbitration.** Game code that uses Escape to close its own
//! dialog calls [`take_escape`] instead of `is_key_pressed(KeyCode::Escape)`.
//! The menu opens only when nothing took the key that frame.

mod exit;
mod state;
mod view;

pub use exit::quit_game;
pub use state::MenuView;

use crate::settings::{GameSettings, SettingsExtension, SettingsFeatures, SettingsToggle};
use macroquad::prelude::*;
use state::MenuState;
use std::cell::RefCell;

/// Something the game must react to.
#[derive(Debug, Clone, PartialEq)]
pub enum MenuEvent {
    /// The player chose "Exit to Menu": end the run and show the title.
    ExitToMenu,
    /// New settings were saved. Display, UI scale and effect preferences are
    /// already applied; games apply audio volumes (or anything else they own).
    SettingsApplied(GameSettings),
    /// A game-supplied pause entry ([`set_pause_actions`]) was chosen; the
    /// menu has closed. Carries the entry's `id`.
    Action(&'static str),
}

/// A game-specific pause-menu entry such as "Save Game", listed between
/// Settings and Exit to Menu while a run is in progress.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PauseAction {
    pub id: &'static str,
    pub label: &'static str,
}

thread_local! {
    static MENU: RefCell<MenuState> = RefCell::new(MenuState::default());
}

fn with<R>(f: impl FnOnce(&mut MenuState) -> R) -> R {
    MENU.with(|menu| f(&mut menu.borrow_mut()))
}

/// Load saved settings for `game_name`, apply them, and enable the menu.
///
/// Volume controls are always shown, whatever `features` says. Call once at
/// startup, after the window exists.
pub fn install(game_name: &str, features: SettingsFeatures) -> GameSettings {
    install_with_defaults(game_name, features, GameSettings::default())
}

/// [`install`] with game-specific defaults for fields absent from saves.
pub fn install_with_defaults(
    game_name: &str,
    features: SettingsFeatures,
    defaults: GameSettings,
) -> GameSettings {
    let saved =
        GameSettings::load_with_defaults(game_name, &defaults).unwrap_or_else(|_| defaults.clone());
    with(|menu| menu.install(game_name, features, saved.clone(), defaults));
    view::apply_runtime_ex(&saved, with(|menu| menu.features), false);
    saved
}

/// Game-specific on/off rows for the settings page, stored in
/// `GameSettings::flags`. Call after [`install`].
pub fn set_toggles(toggles: &[SettingsToggle]) {
    with(|menu| menu.toggles = toggles.to_vec());
}

/// Add the game's own sections and tabs to the shared settings page, so players
/// edit them with the common settings under one Apply. Call after [`install`],
/// and again whenever the game changes one of these values itself.
///
/// After Apply the game receives [`MenuEvent::SettingsApplied`]; read the new
/// values with [`settings_choice`], then use and save them.
pub fn set_settings_extension(extension: SettingsExtension) {
    with(|menu| menu.extension = extension);
}

/// The applied option index of a choice from [`set_settings_extension`].
pub fn settings_choice(key: &str) -> Option<usize> {
    with(|menu| menu.extension.value(key))
}

/// [`open_settings`] on a tab from [`set_settings_extension`]: 0 is General
/// and 1 is the game's first tab.
pub fn open_settings_tab(tab: usize) {
    with(|menu| menu.request_tab(tab));
}

/// Offer a page the game draws itself, for controls that choices cannot
/// express. Prefer [`set_settings_extension`], which stays in the shared page.
/// Its tab leaves the shared page for the game's. Handle its [`MenuEvent::Action`] and call [`return_to_settings`] when done.
/// The common draft and the original return destination survive the detour.
pub fn set_settings_page(page: PauseAction) {
    with(|menu| menu.settings_page = Some(page));
}

/// Resume the common editor after closing a game-owned detail page.
/// Returns false when the game opened the detail page independently.
pub fn return_to_settings() -> bool {
    with(|menu| menu.resume_settings())
}

/// Game-specific pause entries (Save, Load, ...). Shown only while
/// [`set_in_game`] is true; choosing one closes the menu and sends
/// [`MenuEvent::Action`].
pub fn set_pause_actions(actions: &[PauseAction]) {
    with(|menu| menu.actions = actions.to_vec());
}

/// Game-specific entries shown on the menu at all times (title and in game),
/// right after Settings: for a game's own options screen, say. Choosing one
/// closes the menu and sends [`MenuEvent::Action`].
pub fn set_menu_actions(actions: &[PauseAction]) {
    with(|menu| menu.menu_actions = actions.to_vec());
}

/// The committed settings (what was last applied).
pub fn settings() -> GameSettings {
    with(|menu| menu.settings().clone())
}

/// Replace the committed settings after the game changed one itself (a
/// hotkey such as F3 for the FPS counter), so the settings page starts from
/// it and a later Apply does not undo it. The game saves it as usual.
pub fn replace_settings(settings: GameSettings) {
    with(|menu| menu.replace_settings(settings));
}

/// Tell the menu whether a run is in progress. "Exit to Menu" is offered only
/// while this is true; title screens leave it false.
pub fn set_in_game(in_game: bool) {
    with(|menu| menu.in_game = in_game);
}

/// Is the menu (pause or settings view) showing?
pub fn is_open() -> bool {
    with(|menu| menu.view() != MenuView::Closed)
}

/// Open the pause menu, e.g. from a visible Pause/Menu button.
pub fn open() {
    with(|menu| menu.request(MenuView::Main));
}

/// Open the settings page directly, e.g. from a title-screen Settings button.
/// Apply/Cancel return straight to the game.
pub fn open_settings() {
    with(|menu| menu.request(MenuView::Settings));
}

/// Close the menu.
pub fn close() {
    with(|menu| menu.close());
}

/// Claim this frame's Escape press for the game's own use (closing a dialog,
/// cancelling a placement). Returns true when Escape was pressed this frame
/// and nothing has claimed it yet; the pause menu then stays shut.
pub fn take_escape() -> bool {
    with(|menu| menu.take_escape(is_key_pressed(KeyCode::Escape)))
}

/// Start a frame. Returns `true` when the game should update and draw as
/// normal. Returns `false` when the menu is open: it has drawn itself over the
/// frozen game frame and the game should skip its update and draw.
pub fn begin_frame() -> bool {
    let escape = is_key_pressed(KeyCode::Escape);
    let open = with(|menu| menu.begin(escape));
    if open {
        view::draw_open_menu();
    }
    !open
}

/// End a frame the game drew. Opens the menu if Escape went unclaimed (or a
/// button asked for it) and paints it straight away so there is no flicker.
pub fn end_frame() {
    if with(|menu| menu.end()) {
        view::snapshot_and_draw();
    }
}

/// Next event for the game, if any.
pub fn take_event() -> Option<MenuEvent> {
    with(|menu| menu.events.pop_front())
}

/// A standard title-screen button pair stacked in `rect` (Settings above
/// Exit). Draws in the current camera; pass a pointer position in the same
/// space. Games with their own title button lists can instead call
/// [`open_settings`] and [`quit_game`] from their own buttons.
pub fn title_buttons(rect: Rect, pointer: crate::ui::Pointer) {
    let gap = 8.0;
    let h = (rect.h - gap) / 2.0;
    let settings = Rect::new(rect.x, rect.y, rect.w, h);
    let exit = Rect::new(rect.x, rect.y + h + gap, rect.w, h);
    if crate::settings::panel_button(settings, "Settings", pointer) {
        open_settings();
    }
    if crate::settings::panel_button(exit, "Exit", pointer) {
        quit_game();
    }
}

#[cfg(test)]
mod tests;

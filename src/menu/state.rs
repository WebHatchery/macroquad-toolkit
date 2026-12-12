//! Window-free menu state machine, so the open/close/Escape rules are testable.
use super::MenuEvent;
use super::PauseAction;
use crate::settings::{
    GameSettings, SettingsExtension, SettingsFeatures, SettingsPanel, SettingsSession,
    SettingsToggle,
};
use macroquad::texture::Texture2D;
use std::collections::VecDeque;

/// Which page of the menu is showing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MenuView {
    #[default]
    Closed,
    /// Resume / Settings / Exit to Menu / Exit Game.
    Main,
    /// The shared settings page.
    Settings,
}

/// Entries of the main page, in display order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MainItem {
    Resume,
    Settings,
    /// A game-supplied entry (index into `menu_actions`), always shown.
    Shared(usize),
    /// A game-supplied entry (index into `actions`), shown while in game.
    Custom(usize),
    ExitToMenu,
    ExitGame,
}

#[derive(Default)]
pub(crate) struct MenuState {
    installed: bool,
    pub(crate) game_name: String,
    pub(crate) features: SettingsFeatures,
    pub(crate) toggles: Vec<SettingsToggle>,
    pub(crate) actions: Vec<PauseAction>,
    pub(crate) menu_actions: Vec<PauseAction>,
    pub(crate) settings_page: Option<PauseAction>,
    /// Game preferences shown on the settings page, as last applied.
    pub(crate) extension: SettingsExtension,
    /// Unsaved edits to `extension` while the page is open.
    pub(crate) extension_draft: SettingsExtension,
    /// Selected settings tab; 0 is General.
    pub(crate) tab: usize,
    /// Tab the next settings page opens on.
    first_tab: usize,
    settings: GameSettings,
    defaults: GameSettings,
    pub(crate) in_game: bool,
    view: MenuView,
    /// Where Cancel/Apply on the settings page goes back to.
    return_to: MenuView,
    pending: Option<MenuView>,
    escape_pressed: bool,
    escape_taken: bool,
    pub(crate) events: VecDeque<MenuEvent>,
    pub(crate) selected: usize,
    pub(crate) session: Option<SettingsSession>,
    pub(crate) panel: SettingsPanel,
    pub(crate) snapshot: Option<Texture2D>,
    pub(crate) error: Option<String>,
}

impl MenuState {
    pub(crate) fn install(
        &mut self,
        game_name: &str,
        mut features: SettingsFeatures,
        settings: GameSettings,
        defaults: GameSettings,
    ) {
        // Volume controls are part of the shared page whether or not the game
        // has sound yet, so players always find the same settings.
        features.audio = true;
        self.settings_page = None;
        self.extension = SettingsExtension::default();
        self.installed = true;
        self.game_name = game_name.to_string();
        self.features = features;
        self.settings = settings;
        self.defaults = defaults;
    }

    pub(crate) fn settings(&self) -> &GameSettings {
        &self.settings
    }

    pub(crate) fn replace_settings(&mut self, settings: GameSettings) {
        self.settings = settings;
    }

    pub(crate) fn view(&self) -> MenuView {
        self.view
    }

    pub(crate) fn main_items(&self) -> Vec<MainItem> {
        let mut items = vec![MainItem::Resume, MainItem::Settings];
        items.extend((0..self.menu_actions.len()).map(MainItem::Shared));
        if self.in_game {
            items.extend((0..self.actions.len()).map(MainItem::Custom));
            items.push(MainItem::ExitToMenu);
        }
        items.push(MainItem::ExitGame);
        items
    }

    pub(crate) fn request(&mut self, view: MenuView) {
        if !self.installed || view == MenuView::Closed {
            return;
        }
        if self.view == MenuView::Closed {
            self.pending = Some(view);
        } else {
            // Already showing over a frozen frame: just switch pages.
            self.show(view);
        }
    }

    pub(crate) fn take_escape(&mut self, pressed: bool) -> bool {
        if pressed && !self.escape_taken {
            self.escape_taken = true;
            return true;
        }
        false
    }

    /// Returns whether the menu is open for this frame (the game skips it).
    pub(crate) fn begin(&mut self, escape: bool) -> bool {
        self.escape_pressed = escape;
        self.escape_taken = false;
        if self.view != MenuView::Closed && escape {
            self.escape_taken = true;
            self.back();
        }
        self.view != MenuView::Closed
    }

    /// Returns true when the menu opened at the end of this frame.
    pub(crate) fn end(&mut self) -> bool {
        if !self.installed || self.view != MenuView::Closed {
            self.pending = None;
            return false;
        }
        let wanted = self
            .pending
            .take()
            .or_else(|| (self.escape_pressed && !self.escape_taken).then_some(MenuView::Main));
        self.escape_pressed = false;
        match wanted {
            Some(view) => {
                self.show(view);
                true
            }
            None => false,
        }
    }

    fn show(&mut self, view: MenuView) {
        self.selected = 0;
        self.error = None;
        match view {
            MenuView::Settings => {
                if self.session.is_some() {
                    self.view = MenuView::Settings;
                } else {
                    self.return_to = MenuView::Closed;
                    self.open_settings_page();
                }
            }
            other => self.view = other,
        }
    }

    pub(crate) fn request_tab(&mut self, tab: usize) {
        self.first_tab = tab;
        self.request(MenuView::Settings);
    }

    pub(crate) fn select_tab(&mut self, tab: usize) {
        self.tab = tab;
        self.panel = SettingsPanel::default();
    }

    pub(crate) fn visit_page(&mut self, page: PauseAction) {
        self.view = MenuView::Closed;
        self.snapshot = None;
        self.events.push_back(MenuEvent::Action(page.id));
    }

    pub(crate) fn resume_settings(&mut self) -> bool {
        if self.view != MenuView::Closed || self.session.is_none() {
            return false;
        }
        self.request(MenuView::Settings);
        true
    }

    fn open_settings_page(&mut self) {
        self.session = Some(SettingsSession::new(
            self.settings.clone(),
            self.defaults.clone(),
        ));
        self.extension_draft = self.extension.clone();
        let tab = std::mem::take(&mut self.first_tab);
        self.select_tab(tab.min(self.extension.tabs.len()));
        self.view = MenuView::Settings;
    }

    /// Escape / Cancel: settings page goes back, main page resumes.
    pub(crate) fn back(&mut self) {
        match self.view {
            MenuView::Settings => self.leave_settings(),
            _ => self.close(),
        }
    }

    pub(crate) fn close(&mut self) {
        self.view = MenuView::Closed;
        self.session = None;
        self.snapshot = None;
        self.error = None;
    }

    fn leave_settings(&mut self) {
        self.session = None;
        self.error = None;
        if self.return_to == MenuView::Closed {
            self.close();
        } else {
            self.view = self.return_to;
        }
    }

    /// Activate a main-page entry. Returns true when the game should quit.
    pub(crate) fn activate(&mut self, item: MainItem) -> bool {
        match item {
            MainItem::Resume => self.close(),
            MainItem::Settings => {
                self.return_to = MenuView::Main;
                self.open_settings_page();
            }
            MainItem::ExitToMenu => {
                self.close();
                self.events.push_back(MenuEvent::ExitToMenu);
            }
            MainItem::Shared(index) => {
                if let Some(action) = self.menu_actions.get(index) {
                    let id = action.id;
                    self.close();
                    self.events.push_back(MenuEvent::Action(id));
                }
            }
            MainItem::Custom(index) => {
                if let Some(action) = self.actions.get(index) {
                    let id = action.id;
                    self.close();
                    self.events.push_back(MenuEvent::Action(id));
                }
            }
            MainItem::ExitGame => return true,
        }
        false
    }

    /// Persist the draft with `save`; on success adopt it and leave the page.
    pub(crate) fn apply_with(
        &mut self,
        save: impl FnOnce(&GameSettings) -> Result<(), String>,
    ) -> Option<GameSettings> {
        let session = self.session.as_mut()?;
        match session.commit_with(save) {
            Ok(()) => {
                let applied = session.draft.clone();
                self.settings = applied.clone();
                self.extension = self.extension_draft.clone();
                self.events
                    .push_back(MenuEvent::SettingsApplied(applied.clone()));
                self.leave_settings();
                Some(applied)
            }
            Err(error) => {
                self.error = Some(format!("Could not save settings: {error}"));
                None
            }
        }
    }

    pub(crate) fn cancel_settings(&mut self) {
        self.leave_settings();
    }
}

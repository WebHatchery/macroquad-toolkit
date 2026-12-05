use super::state::{MainItem, MenuState, MenuView};
use super::MenuEvent;
use crate::settings::{GameSettings, SettingsFeatures};

fn installed() -> MenuState {
    let mut menu = MenuState::default();
    menu.install(
        "menu_test",
        SettingsFeatures::default(),
        GameSettings::default(),
        GameSettings::default(),
    );
    menu
}

#[test]
fn volume_controls_are_always_offered() {
    assert!(installed().features.audio);
}

#[test]
fn unclaimed_escape_opens_the_pause_menu() {
    let mut menu = installed();
    assert!(!menu.begin(true));
    assert!(menu.end());
    assert_eq!(menu.view(), MenuView::Main);
}

#[test]
fn claimed_escape_leaves_the_menu_shut() {
    let mut menu = installed();
    menu.begin(true);
    assert!(menu.take_escape(true));
    assert!(!menu.take_escape(true), "a press is claimed once");
    assert!(!menu.end());
    assert_eq!(menu.view(), MenuView::Closed);
}

#[test]
fn escape_while_open_resumes_without_reopening() {
    let mut menu = installed();
    menu.begin(true);
    menu.end();
    assert!(!menu.begin(true), "escape resumed the game");
    assert!(
        !menu.take_escape(true),
        "the game does not see the same press"
    );
    assert!(!menu.end());
}

#[test]
fn escape_on_settings_returns_to_the_pause_page() {
    let mut menu = installed();
    menu.begin(true);
    menu.end();
    menu.activate(MainItem::Settings);
    assert_eq!(menu.view(), MenuView::Settings);
    assert!(menu.begin(true));
    assert_eq!(menu.view(), MenuView::Main);
}

#[test]
fn settings_opened_from_a_title_return_to_the_title() {
    let mut menu = installed();
    menu.begin(false);
    menu.request(MenuView::Settings);
    assert!(menu.end());
    assert_eq!(menu.view(), MenuView::Settings);
    menu.cancel_settings();
    assert_eq!(menu.view(), MenuView::Closed);
}

#[test]
fn exit_to_menu_is_offered_only_in_game() {
    let mut menu = installed();
    assert!(!menu.main_items().contains(&MainItem::ExitToMenu));
    menu.in_game = true;
    assert_eq!(
        menu.main_items(),
        vec![
            MainItem::Resume,
            MainItem::Settings,
            MainItem::ExitToMenu,
            MainItem::ExitGame
        ]
    );
    menu.begin(true);
    menu.end();
    assert!(!menu.activate(MainItem::ExitToMenu));
    assert_eq!(menu.view(), MenuView::Closed);
    assert_eq!(menu.events.pop_front(), Some(MenuEvent::ExitToMenu));
    assert!(menu.activate(MainItem::ExitGame), "exit game asks to quit");
}

#[test]
fn applying_settings_saves_and_reports_them() {
    let mut menu = installed();
    menu.request(MenuView::Settings);
    menu.begin(false);
    menu.end();
    menu.session.as_mut().unwrap().draft.master_volume = 0.25;
    let applied = menu.apply_with(|_| Ok(())).expect("saved");
    assert_eq!(applied.master_volume, 0.25);
    assert_eq!(menu.settings().master_volume, 0.25);
    assert!(matches!(
        menu.events.pop_front(),
        Some(MenuEvent::SettingsApplied(_))
    ));
}

#[test]
fn a_failed_save_keeps_the_page_open() {
    let mut menu = installed();
    menu.request(MenuView::Settings);
    menu.begin(false);
    menu.end();
    assert!(menu.apply_with(|_| Err("disk full".into())).is_none());
    assert_eq!(menu.view(), MenuView::Settings);
    assert!(menu.error.is_some());
}

#[test]
fn uninstalled_menu_never_opens() {
    let mut menu = MenuState::default();
    menu.begin(true);
    menu.request(MenuView::Main);
    assert!(!menu.end());
}

#[test]
fn pause_actions_appear_in_game_and_report_their_id() {
    let mut menu = installed();
    menu.actions = vec![super::PauseAction {
        id: "save",
        label: "Save Game",
    }];
    assert!(!menu.main_items().contains(&MainItem::Custom(0)));
    menu.in_game = true;
    assert_eq!(menu.main_items()[2], MainItem::Custom(0));
    menu.begin(true);
    menu.end();
    menu.activate(MainItem::Custom(0));
    assert_eq!(menu.view(), MenuView::Closed);
    assert_eq!(menu.events.pop_front(), Some(MenuEvent::Action("save")));
}

#[test]
fn game_flags_default_until_saved() {
    let mut settings = GameSettings::default();
    assert!(settings.flag("quiet_hud", true));
    settings.set_flag("quiet_hud", false);
    assert!(!settings.flag("quiet_hud", true));
}

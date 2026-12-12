//! Which common settings a game shows, grouped under section headings.
use super::{GameSettings, SettingsExtension, SettingsPage};
use super::{SettingsFeatures, SettingsToggle};

pub(super) enum Row {
    Toggle(&'static str, fn(&mut GameSettings) -> &mut bool),
    Flag(SettingsToggle),
    /// `GameSettings::default_speed`, shown as a 1x-4x multiplier.
    Speed,
    Number(NumberRow),
    /// A game choice: its section and position within the current tab.
    Choice(usize, usize),
    /// Sets every choice of the current tab.
    SetAll,
}

pub(super) struct NumberRow {
    pub(super) label: &'static str,
    pub(super) field: fn(&mut GameSettings) -> &mut f32,
    pub(super) min: f32,
    pub(super) max: f32,
    pub(super) step: f32,
}

pub(super) struct Section {
    pub(super) title: String,
    pub(super) rows: Vec<Row>,
}

fn number(
    label: &'static str,
    field: fn(&mut GameSettings) -> &mut f32,
    (min, max, step): (f32, f32, f32),
) -> Row {
    Row::Number(NumberRow {
        label,
        field,
        min,
        max,
        step,
    })
}

const VOLUME: (f32, f32, f32) = (0.0, 1.0, 0.05);
const RATE: (f32, f32, f32) = (0.1, 5.0, 0.1);

/// The sections of one tab: common settings and game additions on General,
/// game sections alone on the others.
pub(super) fn sections(page: SettingsPage<'_>, extension: &SettingsExtension) -> Vec<Section> {
    let mut sections = if page.tab == 0 {
        common(page.features, page.toggles)
    } else {
        Vec::new()
    };
    let added = extension.sections(page.tab).iter().enumerate();
    let mut added: Vec<_> = added
        .map(|(index, section)| Section {
            title: section.title.clone(),
            rows: (0..section.choices.len())
                .map(|row| Row::Choice(index, row))
                .collect(),
        })
        .collect();
    if let Some((label, _, _)) = extension.set_all(page.tab) {
        added.insert(
            0,
            Section {
                title: label.to_owned(),
                rows: vec![Row::SetAll],
            },
        );
    }
    // Game sections follow Display, the shortest, so columns stay balanced.
    let at = usize::from(page.tab == 0 && sections.len() > 1);
    sections.splice(at..at, added);
    sections
}

fn common(features: SettingsFeatures, toggles: &[SettingsToggle]) -> Vec<Section> {
    let mut game = game(features);
    game.extend(toggles.iter().copied().map(Row::Flag));
    [
        ("Display", display(features)),
        ("Audio", audio(features)),
        ("Game", game),
        ("Controls", controls(features)),
        ("Controller", controller(features)),
        ("Camera", camera(features)),
    ]
    .into_iter()
    .filter(|(_, rows)| !rows.is_empty())
    .map(|(title, rows)| Section {
        title: title.to_owned(),
        rows,
    })
    .collect()
}

fn display(features: SettingsFeatures) -> Vec<Row> {
    let mut rows = Vec::new();
    if features.fullscreen {
        rows.push(Row::Toggle("Fullscreen", |s| &mut s.fullscreen));
    }
    if features.ui_scale {
        let range = (crate::ui::MIN_UI_SCALE, crate::ui::MAX_UI_SCALE, 0.1);
        rows.push(number("UI scale", |s| &mut s.ui_scale, range));
    }
    if features.text_scale {
        rows.push(number(
            "Text scale",
            |s| &mut s.ui_text_scale,
            (0.5, 3.0, 0.1),
        ));
    }
    if features.show_fps {
        rows.push(Row::Toggle("Show FPS", |s| &mut s.show_fps));
    }
    if features.effects {
        rows.push(Row::Toggle("Screen shake", |s| &mut s.screen_shake));
        rows.push(Row::Toggle("Reduced motion", |s| &mut s.reduced_motion));
    }
    rows
}

fn audio(features: SettingsFeatures) -> Vec<Row> {
    let mut rows = Vec::new();
    if features.audio {
        rows.push(number("Master volume", |s| &mut s.master_volume, VOLUME));
        rows.push(number("Music volume", |s| &mut s.music_volume, VOLUME));
        rows.push(number("Sound effects", |s| &mut s.sfx_volume, VOLUME));
    }
    if features.voice {
        rows.push(number("Voice volume", |s| &mut s.voice_volume, VOLUME));
    }
    if features.ui_audio {
        rows.push(number("UI volume", |s| &mut s.ui_volume, VOLUME));
    }
    if features.ambience {
        rows.push(number("Ambience", |s| &mut s.ambience_volume, VOLUME));
    }
    if features.audio {
        rows.push(Row::Toggle("Mute in background", |s| {
            &mut s.mute_when_unfocused
        }));
    }
    rows
}

fn game(features: SettingsFeatures) -> Vec<Row> {
    let mut rows = Vec::new();
    if features.autosave {
        rows.push(Row::Toggle("Autosave", |s| &mut s.autosave_enabled));
    }
    if features.autosave_interval {
        rows.push(number(
            "Save interval (seconds)",
            |s| &mut s.autosave_interval,
            (5.0, 600.0, 5.0),
        ));
    }
    if features.default_speed {
        rows.push(Row::Speed);
    }
    rows
}

fn controls(features: SettingsFeatures) -> Vec<Row> {
    if !features.controls {
        return Vec::new();
    }
    vec![
        number(
            "Mouse X sensitivity",
            |s| &mut s.controls.mouse_sensitivity[0],
            RATE,
        ),
        number(
            "Mouse Y sensitivity",
            |s| &mut s.controls.mouse_sensitivity[1],
            RATE,
        ),
        Row::Toggle("Invert X", |s| &mut s.controls.invert_x),
        Row::Toggle("Invert Y", |s| &mut s.controls.invert_y),
    ]
}

fn controller(features: SettingsFeatures) -> Vec<Row> {
    if !features.controller {
        return Vec::new();
    }
    vec![
        number(
            "Stick X sensitivity",
            |s| &mut s.controls.stick_sensitivity[0],
            RATE,
        ),
        number(
            "Stick Y sensitivity",
            |s| &mut s.controls.stick_sensitivity[1],
            RATE,
        ),
        number(
            "Stick dead zone",
            |s| &mut s.controls.dead_zone,
            (0.0, 0.95, 0.05),
        ),
        Row::Toggle("Vibration", |s| &mut s.controls.vibration),
        number(
            "Vibration strength",
            |s| &mut s.controls.vibration_strength,
            (0.0, 1.0, 0.1),
        ),
    ]
}

fn camera(features: SettingsFeatures) -> Vec<Row> {
    let mut rows = Vec::new();
    if features.camera {
        rows.extend([
            number("Camera pan speed", |s| &mut s.camera.pan_speed, RATE),
            number("Camera zoom speed", |s| &mut s.camera.zoom_speed, RATE),
            Row::Toggle("Edge scrolling", |s| &mut s.camera.edge_scrolling),
            number(
                "Edge scroll speed",
                |s| &mut s.camera.edge_scroll_speed,
                RATE,
            ),
            number("Camera smoothing", |s| &mut s.camera.smoothing, VOLUME),
        ]);
    }
    if features.camera_rotation {
        rows.push(number(
            "Camera rotation speed",
            |s| &mut s.camera.rotation_speed,
            RATE,
        ));
    }
    rows
}

//! Game-owned preferences shown inside the shared settings page.
//!
//! The game describes its choices as data. The toolkit draws and edits them
//! with the common ones, so one Apply, Cancel and Defaults covers everything.

/// One game preference with a short list of options. Two options draw as a
/// switch (list the "off" option first); more draw as a row of buttons.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingsChoice {
    pub key: String,
    pub label: String,
    pub options: Vec<String>,
    /// Index of the current option.
    pub value: usize,
    /// Index the Defaults button returns to.
    pub default: usize,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SettingsSection {
    pub title: String,
    pub choices: Vec<SettingsChoice>,
}

/// An extra tab beside General.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SettingsTab {
    pub label: String,
    /// Label of a leading row that sets every choice in the tab at once. Use it
    /// only when all choices in the tab share the same options.
    pub set_all: Option<String>,
    pub sections: Vec<SettingsSection>,
}

/// Everything a game adds to the shared settings page.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SettingsExtension {
    /// Sections added to the General tab.
    pub general: Vec<SettingsSection>,
    pub tabs: Vec<SettingsTab>,
}

impl SettingsExtension {
    /// The selected option of the choice called `key`.
    pub fn value(&self, key: &str) -> Option<usize> {
        self.general
            .iter()
            .chain(self.tabs.iter().flat_map(|tab| &tab.sections))
            .flat_map(|section| &section.choices)
            .find(|choice| choice.key == key)
            .map(|choice| choice.value)
    }

    /// Sections shown on page tab `tab`, where 0 is General.
    pub(super) fn sections(&self, tab: usize) -> &[SettingsSection] {
        match tab.checked_sub(1) {
            None => &self.general,
            Some(index) => self.tabs.get(index).map_or(&[], |tab| &tab.sections),
        }
    }

    pub(super) fn sections_mut(&mut self, tab: usize) -> &mut [SettingsSection] {
        match tab.checked_sub(1) {
            None => &mut self.general,
            Some(index) => self
                .tabs
                .get_mut(index)
                .map_or(&mut [], |tab| &mut tab.sections),
        }
    }

    pub(super) fn choices_mut(&mut self, tab: usize) -> impl Iterator<Item = &mut SettingsChoice> {
        self.sections_mut(tab)
            .iter_mut()
            .flat_map(|section| &mut section.choices)
    }

    /// The "set all" row of a tab: its label, options, and the option every
    /// choice currently shares.
    pub(super) fn set_all(&self, tab: usize) -> Option<(&str, &[String], Option<usize>)> {
        let label = self.tabs.get(tab.checked_sub(1)?)?.set_all.as_deref()?;
        let mut choices = self.sections(tab).iter().flat_map(|s| &s.choices);
        let first = choices.next()?;
        let shared = choices.all(|choice| choice.value == first.value);
        Some((label, &first.options, shared.then_some(first.value)))
    }
}

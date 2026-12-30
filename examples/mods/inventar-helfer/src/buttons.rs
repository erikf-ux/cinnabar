//! The buttons beside the inventory and what each of them does.

use crate::presets::{MAX_PRESETS, Settings};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Sort,
    SortStorage,
    SortBy,
    PutAll,
    PutMatching,
    TakeAll,
    Apply(usize),
    Save,
    Edit,
    Pick(usize),
    Overwrite(usize),
    Delete(usize),
    Back,
}

/// Which buttons are up.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    Main,
    /// Choosing the preset to change.
    Presets,
    /// Changing one preset; its name can be typed.
    Preset(usize),
}

/// Letters of a name that fit the narrowest button.
const NARROW_CHARS: usize = 6;
/// The average advance of the game's letters, and what a button keeps free around its words.
const LETTER: f64 = 5.5;
const PADDING: f64 = 8.0;

fn fits(label: &str, width: f64) -> bool {
    label.chars().count() as f64 * LETTER + PADDING <= width
}

/// How a button is coloured.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Action,
    Preset,
    Quiet,
    Danger,
}

pub struct Row {
    pub button: Button,
    pub label: String,
    pub tone: Tone,
}

/// The buttons of `page`, top to bottom. `storage` tells whether a chest is open, `width` the
/// width of a button in GUI units, which decides between long and short words.
pub fn rows(page: Page, settings: &Settings, storage: bool, width: f64) -> Vec<Row> {
    let row = |button, label: &str, tone| Row {
        button,
        label: match button {
            _ if fits(label, width) => label.to_owned(),
            Button::Sort => "Sort".into(),
            Button::SortStorage => "Kiste".into(),
            Button::PutAll => "Rein".into(),
            Button::PutMatching => "Gleich".into(),
            Button::TakeAll => "Raus".into(),
            Button::SortBy => label.trim_start_matches("Nach ").into(),
            Button::Save => "+ Neu".into(),
            Button::Edit => "Ändern".into(),
            Button::Overwrite(_) => "Neu".into(),
            Button::Apply(_) | Button::Pick(_) | Button::Delete(_) | Button::Back => {
                let short = label.replace("Preset ", "P");
                short.chars().take(NARROW_CHARS).collect()
            }
        },
        tone,
    };
    match page {
        Page::Main => {
            let mut rows = vec![row(Button::Sort, "Sortieren", Tone::Action)];
            if storage {
                rows.extend([
                    row(Button::SortStorage, "Kiste sortieren", Tone::Action),
                    row(Button::PutAll, "Alles rein", Tone::Action),
                    row(Button::PutMatching, "Passendes rein", Tone::Action),
                    row(Button::TakeAll, "Alles raus", Tone::Action),
                ]);
            }
            rows.push(row(Button::SortBy, settings.sort_by.label(), Tone::Quiet));
            rows.extend(
                settings
                    .presets
                    .iter()
                    .enumerate()
                    .map(|(index, preset)| row(Button::Apply(index), &preset.name, Tone::Preset)),
            );
            if settings.presets.len() < MAX_PRESETS {
                rows.push(row(Button::Save, "+ Preset", Tone::Quiet));
            }
            if !settings.presets.is_empty() {
                rows.push(row(Button::Edit, "Bearbeiten", Tone::Quiet));
            }
            rows
        }
        Page::Presets => {
            let mut rows: Vec<_> = settings
                .presets
                .iter()
                .enumerate()
                .map(|(index, preset)| row(Button::Pick(index), &preset.name, Tone::Preset))
                .collect();
            rows.push(row(Button::Back, "Zurück", Tone::Quiet));
            rows
        }
        Page::Preset(index) => vec![
            row(Button::Overwrite(index), "Neu speichern", Tone::Action),
            row(Button::Delete(index), "Löschen", Tone::Danger),
            row(Button::Back, "Zurück", Tone::Quiet),
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{model::View, presets::Preset};

    fn settings(presets: usize) -> Settings {
        Settings {
            presets: (0..presets)
                .map(|index| Preset::of(format!("Preset {index}"), &View::default()))
                .collect(),
            ..Settings::default()
        }
    }

    #[test]
    fn chest_buttons_need_a_chest_and_saving_needs_a_free_place() {
        let has = |rows: &[Row], button| rows.iter().any(|row| row.button == button);
        let alone = rows(Page::Main, &settings(0), false, 92.0);
        assert!(has(&alone, Button::Sort) && has(&alone, Button::Save));
        assert!(!has(&alone, Button::PutAll) && !has(&alone, Button::Edit));
        let full = rows(Page::Main, &settings(MAX_PRESETS), true, 92.0);
        assert!(has(&full, Button::TakeAll) && has(&full, Button::Apply(MAX_PRESETS - 1)));
        assert!(!has(&full, Button::Save) && has(&full, Button::Edit));
        assert!(full.len() <= 14);
        // Long words where they fit, short ones where they do not.
        let label = |width| rows(Page::Main, &settings(1), true, width)[1].label.clone();
        assert_eq!(label(92.0), "Kiste sortieren");
        assert_eq!(label(60.0), "Kiste");
        for row in rows(Page::Main, &settings(MAX_PRESETS), true, 41.0) {
            assert!(fits(&row.label, 41.0), "{}", row.label);
        }
        assert!(has(
            &rows(Page::Presets, &settings(2), true, 40.0),
            Button::Pick(1)
        ));
        assert!(has(
            &rows(Page::Preset(1), &settings(2), true, 40.0),
            Button::Delete(1)
        ));
    }
}

//! Saved layouts and the settings file they live in.

use crate::boost::Boost;
use crate::chat::Chat;
use crate::glass::Glass;
use crate::model::{Key, PLAYER_SLOTS, Slot, View};
use serde::{Deserialize, Serialize};

/// More would not fit beside a small screen's inventory.
pub const MAX_PRESETS: usize = 6;
pub const MAX_NAME_CHARS: usize = 14;

/// Which item belongs into which player slot, hotbar first.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Preset {
    pub name: String,
    #[serde(with = "items")]
    items: Vec<Option<Key>>,
}

impl Preset {
    /// The current inventory as a layout.
    pub fn of(name: String, view: &View) -> Self {
        Self {
            name,
            items: (0..PLAYER_SLOTS)
                .map(|slot| {
                    view.stack(Slot::Player(slot))
                        .map(|stack| stack.key.clone())
                })
                .collect(),
        }
    }

    pub fn item(&self, slot: u8) -> Option<&Key> {
        self.items.get(usize::from(slot))?.as_ref()
    }

    pub fn is_empty(&self) -> bool {
        self.items.iter().all(Option::is_none)
    }
}

/// How the sort buttons order items.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SortBy {
    #[default]
    Category,
    Name,
    Count,
}

impl SortBy {
    pub fn next(self) -> Self {
        match self {
            Self::Category => Self::Name,
            Self::Name => Self::Count,
            Self::Count => Self::Category,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Category => "Nach Art",
            Self::Name => "Nach Name",
            Self::Count => "Nach Menge",
        }
    }
}

/// The brightness slider ends where the Gamma mod's does.
pub const MAX_GAMMA: f32 = 1500.0;
pub const MIN_ZOOM: f32 = 1.5;
/// The strongest zoom the camera interface allows.
pub const MAX_ZOOM: f32 = 10.0;

/// Sorting clicks in a second; the fastest setting has no limit of its own.
pub const MIN_SPEED: f32 = 2.0;
pub const MAX_SPEED: f32 = 40.0;

/// Everything the player chose. Files of older versions, and of Inventar-Helfer, which this mod
/// continues, lack the newer fields.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub sort_by: SortBy,
    pub presets: Vec<Preset>,
    pub speed: f32,
    /// Fullbright, and how bright it is in percent.
    pub light: bool,
    pub gamma: f32,
    pub zoom: bool,
    /// How far the zoom key magnifies.
    pub zoom_level: f32,
    /// The buttons beside the inventory.
    pub buttons: bool,
    pub wheel: bool,
    pub drag: bool,
    pub key_light: String,
    pub key_zoom: String,
    pub key_menu: String,
    pub boost: Boost,
    pub glass: Glass,
    pub chat: Chat,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            sort_by: SortBy::default(),
            presets: Vec::new(),
            speed: MAX_SPEED,
            light: false,
            gamma: MAX_GAMMA,
            zoom: true,
            zoom_level: 4.0,
            buttons: true,
            wheel: true,
            drag: true,
            key_light: "KeyG".into(),
            key_zoom: "KeyC".into(),
            key_menu: "KeyM".into(),
            boost: Boost::default(),
            glass: Glass::default(),
            chat: Chat::default(),
        }
    }
}

impl Settings {
    /// Reads the settings file; an unreadable one starts over.
    pub fn parse(json: &str) -> Self {
        let mut settings: Self = serde_json::from_str(json).unwrap_or_default();
        settings.presets.truncate(MAX_PRESETS);
        settings.speed = settings.speed.clamp(MIN_SPEED, MAX_SPEED);
        settings.gamma = settings.gamma.clamp(0.0, MAX_GAMMA);
        settings.zoom_level = settings.zoom_level.clamp(MIN_ZOOM, MAX_ZOOM);
        settings.boost.sanitize();
        settings.glass.sanitize();
        settings.chat.sanitize();
        settings
    }

    pub fn json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    /// The first `Preset N` no layout is called yet.
    pub fn free_name(&self) -> String {
        (1..)
            .map(|number| format!("Preset {number}"))
            .find(|name| self.presets.iter().all(|preset| preset.name != *name))
            .unwrap_or_default()
    }
}

/// A name as typed, on one line and short enough for its button.
pub fn clean_name(text: &str) -> Option<String> {
    let name: String = text
        .chars()
        .filter(|c| !c.is_control() && *c != '§')
        .take(MAX_NAME_CHARS)
        .collect();
    let name = name.trim();
    (!name.is_empty()).then(|| name.to_owned())
}

/// Slots as `identifier` or `identifier@aux`, which keeps all layouts inside the settings file.
mod items {
    use super::{Key, PLAYER_SLOTS};
    use serde::{Deserialize, Deserializer, Serializer, ser::SerializeSeq};

    const VANILLA: &str = "minecraft:";

    pub fn serialize<S: Serializer>(items: &[Option<Key>], out: S) -> Result<S::Ok, S::Error> {
        let mut list = out.serialize_seq(Some(items.len()))?;
        for item in items {
            let text = item.as_ref().map_or_else(String::new, |key| {
                let name = key
                    .identifier
                    .strip_prefix(VANILLA)
                    .unwrap_or(&key.identifier);
                if key.aux == 0 {
                    name.to_owned()
                } else {
                    format!("{name}@{}", key.aux)
                }
            });
            list.serialize_element(&text)?;
        }
        list.end()
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(from: D) -> Result<Vec<Option<Key>>, D::Error> {
        let texts = Vec::<String>::deserialize(from)?;
        Ok(texts
            .into_iter()
            .take(usize::from(PLAYER_SLOTS))
            .map(|text| {
                let (name, aux) = text
                    .rsplit_once('@')
                    .and_then(|(name, aux)| Some((name, aux.parse().ok()?)))
                    .unwrap_or((&text, 0));
                (!name.is_empty()).then(|| Key {
                    identifier: if name.contains(':') {
                        name.to_owned()
                    } else {
                        format!("{VANILLA}{name}")
                    },
                    aux,
                })
            })
            .collect())
    }
}

#[cfg(test)]
mod tests;

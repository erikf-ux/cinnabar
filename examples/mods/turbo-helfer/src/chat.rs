//! The chat's look and history: glass, a long memory, times and counted repeats.

use crate::glass::Glass;
use mod_api::player_mod::cinnabar::extension::screen::{ChatClock, ChatCombine, ChatStyle};
use serde::{Deserialize, Serialize};

pub const MIN_ROWS: f32 = 100.0;
pub const MAX_ROWS: f32 = 10_000.0;
/// What a chat pane covers at least: its words come in light colours over any world.
const MIN_COVER: f32 = 35.0;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Chat {
    pub on: bool,
    pub glass: bool,
    /// Rows kept.
    pub rows: f32,
    /// Keeps the rows when leaving a server.
    pub keep: bool,
    pub time: bool,
    pub seconds: bool,
    /// Counts repeats in one row.
    pub combine: bool,
    /// Joins a repeat with any earlier row rather than only the last one.
    pub anywhere: bool,
}

impl Default for Chat {
    fn default() -> Self {
        Self {
            on: true,
            glass: true,
            rows: 1_000.0,
            keep: true,
            time: true,
            seconds: true,
            combine: true,
            anywhere: false,
        }
    }
}

impl Chat {
    /// Keeps a settings file, which a player may edit, within what the game accepts.
    pub fn sanitize(&mut self) {
        self.rows = self.rows.clamp(MIN_ROWS, MAX_ROWS);
    }

    /// What the game is asked for, on panes like the inventory's; none keeps its own chat.
    pub fn style(&self, glass: &Glass) -> Option<ChatStyle> {
        let pane = Glass {
            on: self.glass,
            dark: true,
            cover: glass.cover.max(MIN_COVER),
            ..*glass
        };
        self.on.then(|| ChatStyle {
            glass: pane.style(),
            history: self.rows as u32,
            keep: self.keep,
            clock: match (self.time, self.seconds) {
                (false, _) => ChatClock::Off,
                (true, false) => ChatClock::Minutes,
                (true, true) => ChatClock::Seconds,
            },
            combine: match (self.combine, self.anywhere) {
                (false, _) => ChatCombine::Off,
                (true, false) => ChatCombine::Consecutive,
                (true, true) => ChatCombine::All,
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_chat_follows_its_switches_and_stays_in_range() {
        let mut chat: Chat =
            serde_json::from_str(r#"{"rows": 5, "seconds": false, "anywhere": true}"#).unwrap();
        chat.sanitize();
        let glass = Glass {
            on: false,
            cover: 0.0,
            round: 4.0,
            ..Glass::default()
        };
        let style = chat.style(&glass).unwrap();
        assert_eq!((style.history, style.keep), (100, true));
        assert_eq!(style.clock, ChatClock::Minutes);
        assert_eq!(style.combine, ChatCombine::All);
        // Light words need a dark pane, also beside light or no glass in the inventory.
        let pane = style.glass.unwrap();
        assert!(pane.tint.b < 0.5 && pane.tint.a >= 0.35 && pane.radius == 4.0);
        chat.glass = false;
        assert!(chat.style(&glass).unwrap().glass.is_none());
        chat.on = false;
        assert!(chat.style(&glass).is_none());
    }
}

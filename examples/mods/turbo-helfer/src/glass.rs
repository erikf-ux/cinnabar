//! The glass look of the inventory and every other container.

use mod_api::player_mod::cinnabar::extension::{render::Rgba, screen::GlassStyle};
use serde::{Deserialize, Serialize};

pub const MAX_BLUR: f32 = 24.0;
pub const MAX_ROUND: f32 = 16.0;
/// A pane stays glass: beyond this nothing of the world would show.
pub const MAX_COVER: f32 = 85.0;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Glass {
    pub on: bool,
    pub dark: bool,
    /// Draws the game's menus as glass too.
    pub menus: bool,
    /// How much of the world the panes cover, in percent.
    pub cover: f32,
    pub blur: f32,
    pub round: f32,
}

impl Default for Glass {
    fn default() -> Self {
        Self {
            on: true,
            dark: false,
            menus: true,
            cover: 30.0,
            blur: 10.0,
            round: 10.0,
        }
    }
}

impl Glass {
    /// Keeps a settings file, which a player may edit, within what the game accepts.
    pub fn sanitize(&mut self) {
        self.cover = self.cover.clamp(0.0, MAX_COVER);
        self.blur = self.blur.clamp(0.0, MAX_BLUR);
        self.round = self.round.clamp(0.0, MAX_ROUND);
    }

    /// What the game is asked to draw; none keeps its own look.
    pub fn style(&self) -> Option<GlassStyle> {
        let [r, g, b] = if self.dark {
            [0.07, 0.09, 0.13]
        } else {
            [0.92, 0.95, 1.0]
        };
        self.on.then_some(GlassStyle {
            blur: self.blur,
            tint: Rgba {
                r,
                g,
                b,
                a: self.cover / 100.0,
            },
            radius: self.round,
        })
    }
}

impl Glass {
    /// The same for the game's own menus, whether or not the inventory is glass.
    pub fn menu_style(&self) -> Option<GlassStyle> {
        Self {
            on: self.menus,
            ..*self
        }
        .style()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_look_follows_its_switches_and_stays_in_range() {
        let mut glass: Glass =
            serde_json::from_str(r#"{"dark": true, "blur": 900, "cover": -4}"#).unwrap();
        glass.sanitize();
        let style = glass.style().unwrap();
        assert_eq!(
            (style.blur, style.tint.a, style.radius),
            (MAX_BLUR, 0.0, 10.0)
        );
        assert!(style.tint.b < 0.5);
        glass.on = false;
        assert!(glass.style().is_none() && glass.menu_style().is_some());
    }
}

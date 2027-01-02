//! What the mod leaves out of the picture to run faster, as profiles and single switches.

use mod_api::player_mod::cinnabar::extension::performance::{Helpers, Omissions, Options};
use serde::{Deserialize, Serialize};

/// Below the smallest render distance the game knows; here it keeps the game's own.
pub const VIEW_OFF: f32 = 4.0;
pub const MAX_VIEW: f32 = 64.0;
pub const MAX_PLAYERS: f32 = 100.0;
pub const MAX_PLAYER_BLOCKS: f32 = 192.0;
pub const MAX_MOBS: f32 = 100.0;
pub const MAX_DROPS: f32 = 200.0;
/// The game itself draws chests, signs and name tags no farther.
pub const MAX_BLOCKS: f32 = 64.0;
pub const MIN_PARTICLES: f32 = 250.0;
pub const MAX_PARTICLES: f32 = 8000.0;
pub const MAX_PARTICLE_BLOCKS: f32 = 128.0;
/// The game's own frame rate behind other windows.
const USUAL_BACKGROUND: f32 = 30.0;

/// A set of values to start from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Profile {
    /// Looks almost as usual.
    #[default]
    Balanced,
    Fast,
    Fastest,
    /// What the player set up.
    Own,
}

impl Profile {
    pub fn next(self) -> Self {
        match self {
            Self::Balanced => Self::Fast,
            Self::Fast => Self::Fastest,
            Self::Fastest => Self::Own,
            Self::Own => Self::Balanced,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Balanced => "Ausgewogen",
            Self::Fast => "Viel FPS",
            Self::Fastest => "Maximum",
            Self::Own => "Eigenes",
        }
    }

    /// The values behind a built-in profile.
    fn values(self) -> Option<Values> {
        let usual = Values::default();
        match self {
            Self::Balanced => Some(usual),
            Self::Fast => Some(Values {
                no_smoothing: true,
                no_blur: true,
                no_leaves: true,
                no_clouds: true,
                no_lights: true,
                adaptive: true,
                share: 40.0,
                particles: 1000.0,
                particle_blocks: 32.0,
                players: 50.0,
                mobs: 40.0,
                entity: 75.0,
                drops: 48.0,
                blocks: 32.0,
                tags: 48.0,
                no_cosmetics: true,
                no_shadows: true,
                background: 20.0,
                ..usual
            }),
            Self::Fastest => Some(Values {
                no_soft_light: true,
                no_rain: true,
                no_breaking: true,
                resolution: 75.0,
                sounds: true,
                share: 10.0,
                particles: 250.0,
                particle_blocks: 16.0,
                players: 25.0,
                player_blocks: 96.0,
                mobs: 20.0,
                entity: 50.0,
                drops: 24.0,
                blocks: 16.0,
                tags: 32.0,
                ..Self::Fast.values()?
            }),
            Self::Own => None,
        }
    }
}

/// Everything a profile sets. Switches that are off, and sliders at their end, leave the game's
/// own behaviour alone.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Values {
    pub no_smoothing: bool,
    pub no_blur: bool,
    pub no_soft_light: bool,
    pub no_leaves: bool,
    pub no_clouds: bool,
    pub no_rain: bool,
    pub no_lights: bool,
    pub no_breaking: bool,
    pub no_cosmetics: bool,
    pub no_shadows: bool,
    /// World resolution in percent.
    pub resolution: f32,
    /// Lowers the resolution while the GPU is overloaded.
    pub adaptive: bool,
    /// Skips what is behind walls.
    pub culling: bool,
    /// Keeps fewer decoded sounds in memory.
    pub sounds: bool,
    pub background: f32,
    /// Particles in percent, alive at once, and how far.
    pub share: f32,
    pub particles: f32,
    pub particle_blocks: f32,
    pub players: f32,
    pub player_blocks: f32,
    pub mobs: f32,
    /// Distance of everything but players in percent.
    pub entity: f32,
    pub drops: f32,
    pub blocks: f32,
    pub tags: f32,
}

impl Default for Values {
    /// The balanced profile.
    fn default() -> Self {
        Self {
            no_smoothing: false,
            no_blur: false,
            no_soft_light: false,
            no_leaves: false,
            no_clouds: false,
            no_rain: false,
            no_lights: false,
            no_breaking: false,
            no_cosmetics: false,
            no_shadows: false,
            resolution: 100.0,
            adaptive: false,
            culling: true,
            sounds: false,
            background: USUAL_BACKGROUND,
            share: 75.0,
            particles: 2000.0,
            particle_blocks: 48.0,
            players: 80.0,
            player_blocks: MAX_PLAYER_BLOCKS,
            mobs: 80.0,
            entity: 100.0,
            drops: 96.0,
            blocks: 48.0,
            tags: MAX_BLOCKS,
        }
    }
}

/// The performance part of the settings.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Boost {
    pub on: bool,
    pub profile: Profile,
    /// Render distance in chunks; no profile touches it.
    pub view: f32,
    /// Draws known terrain past the render distance.
    pub far: bool,
    /// What is in effect.
    pub values: Values,
    /// The player's own values, kept while a built-in profile is chosen.
    own: Values,
}

impl Default for Boost {
    fn default() -> Self {
        Self {
            on: true,
            profile: Profile::default(),
            view: VIEW_OFF,
            far: false,
            values: Values::default(),
            own: Values::default(),
        }
    }
}

impl Boost {
    /// Keeps a settings file, which a player may edit, within what the game accepts.
    pub fn sanitize(&mut self) {
        self.view = self.view.clamp(VIEW_OFF, MAX_VIEW).round();
        for values in [&mut self.values, &mut self.own] {
            for (value, [low, high]) in [
                (&mut values.resolution, [50.0, 100.0]),
                (&mut values.background, [20.0, 60.0]),
                (&mut values.share, [0.0, 100.0]),
                (&mut values.particles, [MIN_PARTICLES, MAX_PARTICLES]),
                (&mut values.particle_blocks, [8.0, MAX_PARTICLE_BLOCKS]),
                (&mut values.players, [5.0, MAX_PLAYERS]),
                (&mut values.player_blocks, [32.0, MAX_PLAYER_BLOCKS]),
                (&mut values.mobs, [0.0, MAX_MOBS]),
                (&mut values.entity, [50.0, 100.0]),
                (&mut values.drops, [8.0, MAX_DROPS]),
                (&mut values.blocks, [8.0, MAX_BLOCKS]),
                (&mut values.tags, [8.0, MAX_BLOCKS]),
            ] {
                *value = value.clamp(low, high).round();
            }
        }
        if let Some(values) = self.profile.values() {
            self.values = values;
        }
    }

    /// Changes to the next profile; the player's own values come back with theirs.
    pub fn next_profile(&mut self) {
        self.profile = self.profile.next();
        self.values = self.profile.values().unwrap_or(self.own);
    }

    /// After one value was changed by hand, all of them are the player's own.
    pub fn edited(&mut self) {
        self.profile = Profile::Own;
        self.own = self.values;
    }

    /// What the game is asked to leave out; none while switched off.
    pub fn options(&self) -> Option<Options> {
        if !self.on {
            return None;
        }
        let values = &self.values;
        // A slider at its end asks for nothing, so the game's own value stays.
        let below = |value: f32, end: f32| (value < end).then_some(value as u32);
        let mut omit = Omissions::empty();
        for (left_out, visual) in [
            (values.no_smoothing, Omissions::ANTI_ALIASING),
            (values.no_blur, Omissions::MOTION_BLUR),
            (values.no_soft_light, Omissions::SMOOTH_LIGHTING),
            (values.no_leaves, Omissions::TRANSPARENT_LEAVES),
            (values.no_clouds, Omissions::CLOUDS),
            (values.no_lights, Omissions::DYNAMIC_LIGHTS),
            (values.no_rain, Omissions::PRECIPITATION),
            (values.no_breaking, Omissions::BREAK_PARTICLES),
            (values.no_cosmetics, Omissions::OTHER_COSMETICS),
            (values.no_shadows, Omissions::ACTOR_SHADOWS),
        ] {
            if left_out {
                omit |= visual;
            }
        }
        let mut keep = Helpers::empty();
        for (on, helper) in [
            (values.culling, Helpers::OCCLUSION_CULLING),
            (values.adaptive, Helpers::DYNAMIC_RESOLUTION),
            (self.far, Helpers::FAR_TERRAIN),
            (values.sounds, Helpers::SMALL_SOUND_CACHE),
        ] {
            if on {
                keep |= helper;
            }
        }
        Some(Options {
            omit,
            keep,
            render_distance: (self.view > VIEW_OFF).then_some(self.view as u32),
            resolution: below(values.resolution, 100.0),
            entity_distance: below(values.entity, 100.0),
            players: below(values.players, MAX_PLAYERS),
            player_distance: below(values.player_blocks, MAX_PLAYER_BLOCKS),
            mobs: below(values.mobs, MAX_MOBS),
            dropped_items: below(values.drops, MAX_DROPS),
            block_entity_distance: below(values.blocks, MAX_BLOCKS),
            name_tag_distance: below(values.tags, MAX_BLOCKS),
            particle_share: below(values.share, 100.0),
            particles: below(values.particles, MAX_PARTICLES),
            particle_distance: below(values.particle_blocks, MAX_PARTICLE_BLOCKS),
            background_frame_rate: (values.background != USUAL_BACKGROUND)
                .then_some(values.background as u32),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mod_api::performance as bounds;

    const BUILT_IN: [Profile; 3] = [Profile::Balanced, Profile::Fast, Profile::Fastest];

    #[test]
    fn every_profile_stays_within_what_the_game_accepts() {
        for profile in BUILT_IN {
            let mut boost = Boost {
                profile,
                view: MAX_VIEW,
                ..Boost::default()
            };
            boost.sanitize();
            assert_eq!(Some(boost.values), profile.values());
            let options = boost.options().unwrap();
            let blocks = bounds::DISTANCE_BLOCKS;
            for (value, range) in [
                (options.render_distance, bounds::RENDER_DISTANCE),
                (options.resolution, bounds::RESOLUTION_PERCENT),
                (options.entity_distance, bounds::ENTITY_DISTANCE_PERCENT),
                (options.players, bounds::COUNT),
                (options.player_distance, blocks.clone()),
                (options.mobs, bounds::COUNT),
                (options.dropped_items, bounds::COUNT),
                (options.block_entity_distance, blocks.clone()),
                (options.name_tag_distance, blocks.clone()),
                (options.particle_share, bounds::PARTICLE_PERCENT),
                (options.particles, bounds::COUNT),
                (options.particle_distance, blocks),
                (options.background_frame_rate, bounds::BACKGROUND_FRAME_RATE),
            ] {
                assert!(
                    value.is_none_or(|value| range.contains(&value)),
                    "{value:?}"
                );
            }
        }
    }

    /// Nobody's picture changes much on the first start, and the render distance stays theirs.
    #[test]
    fn a_new_player_keeps_the_games_own_picture() {
        let options = Boost::default().options().unwrap();
        assert!(options.omit.is_empty());
        assert_eq!(options.keep, Helpers::OCCLUSION_CULLING);
        assert_eq!((options.render_distance, options.resolution), (None, None));
        let off = Boost {
            on: false,
            ..Boost::default()
        };
        assert!(off.options().is_none());
    }

    #[test]
    fn own_values_survive_a_look_at_the_profiles() {
        let mut boost = Boost::default();
        boost.values.players = 35.0;
        boost.edited();
        let own = boost.values;
        for profile in BUILT_IN {
            boost.next_profile();
            assert_eq!(boost.profile, profile);
            assert_ne!(boost.values, own);
        }
        boost.next_profile();
        assert_eq!((boost.profile, boost.values), (Profile::Own, own));
    }

    #[test]
    fn a_damaged_file_ends_up_in_range() {
        let mut boost: Boost = serde_json::from_str(
            r#"{"view": 900, "profile": "Own", "values": {"players": -3, "share": 1e9}}"#,
        )
        .unwrap();
        boost.sanitize();
        assert_eq!(boost.view, MAX_VIEW);
        assert_eq!((boost.values.players, boost.values.share), (5.0, 100.0));
        assert_eq!(boost.options().unwrap().players, Some(5));
    }
}

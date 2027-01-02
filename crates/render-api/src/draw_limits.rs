//! Local limits on what is drawn, for frame rate on slow devices and crowded servers.

/// What a player lets the client leave out. The default draws everything as usual; no limit ever
/// changes what can be hit or collided with.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DrawLimits {
    /// Other players drawn, nearest first.
    pub players: Option<u16>,
    /// How far away other players are drawn, in blocks.
    pub player_blocks: Option<u16>,
    /// Animals and monsters drawn, nearest first. Vehicles, projectiles and orbs always draw.
    pub mobs: Option<u16>,
    /// Dropped items drawn, nearest first.
    pub dropped_items: Option<u16>,
    /// How far away chests, signs, skulls, banners and item frames are drawn, in blocks.
    pub block_entity_blocks: Option<u16>,
    /// How far away name tags are drawn, in blocks.
    pub name_tag_blocks: Option<u16>,
    /// The round shadows under actors.
    pub actor_shadows: bool,
    /// Share of the particles an effect usually emits, 0 to 100.
    pub particle_percent: u8,
    /// Particles alive at once.
    pub particles: Option<u16>,
    /// How far away particles appear, in blocks.
    pub particle_blocks: Option<u16>,
    /// Particles of blocks being mined and broken.
    pub break_particles: bool,
    /// Falling rain and snow with their splashes.
    pub precipitation: bool,
}

impl DrawLimits {
    /// Draws everything as usual.
    pub const NONE: Self = Self {
        players: None,
        player_blocks: None,
        mobs: None,
        dropped_items: None,
        block_entity_blocks: None,
        name_tag_blocks: None,
        actor_shadows: true,
        particle_percent: 100,
        particles: None,
        particle_blocks: None,
        break_particles: true,
        precipitation: true,
    };

    /// The usual distance in blocks, or `limit` where that is nearer.
    #[must_use]
    pub fn distance(limit: Option<u16>, usual: f32) -> f32 {
        limit.map_or(usual, |blocks| usual.min(f32::from(blocks)))
    }

    /// The usual count, or `limit` where that is lower.
    #[must_use]
    pub fn count(limit: Option<u16>, usual: usize) -> usize {
        limit.map_or(usual, |count| usual.min(usize::from(count)))
    }
}

impl Default for DrawLimits {
    fn default() -> Self {
        Self::NONE
    }
}

#[cfg(test)]
mod tests {
    use super::DrawLimits;

    #[test]
    fn a_limit_only_ever_lowers_the_usual_value() {
        assert_eq!(DrawLimits::default(), DrawLimits::NONE);
        assert_eq!(DrawLimits::distance(None, 64.0), 64.0);
        assert_eq!(DrawLimits::distance(Some(16), 64.0), 16.0);
        assert_eq!(DrawLimits::distance(Some(500), 64.0), 64.0);
        assert_eq!(DrawLimits::count(None, 128), 128);
        assert_eq!(DrawLimits::count(Some(0), 128), 0);
        assert_eq!(DrawLimits::count(Some(500), 128), 128);
    }
}

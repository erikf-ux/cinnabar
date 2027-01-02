//! Bounds of the `performance` interface; the client enforces the same values.

/// Render distance in chunks.
pub const RENDER_DISTANCE: std::ops::RangeInclusive<u32> = 5..=96;
/// World resolution in percent of the window's.
pub const RESOLUTION_PERCENT: std::ops::RangeInclusive<u32> = 25..=100;
/// Distance of actors other than players in percent of the usual one.
pub const ENTITY_DISTANCE_PERCENT: std::ops::RangeInclusive<u32> = 50..=100;
/// Every limit in blocks.
pub const DISTANCE_BLOCKS: std::ops::RangeInclusive<u32> = 4..=512;
/// Every limit on how many of a kind are drawn.
pub const COUNT: std::ops::RangeInclusive<u32> = 0..=8192;
/// Share of usual particles in percent.
pub const PARTICLE_PERCENT: std::ops::RangeInclusive<u32> = 0..=100;
/// Frames per second behind other windows; the game needs 20 to keep its tick.
pub const BACKGROUND_FRAME_RATE: std::ops::RangeInclusive<u32> = 20..=240;

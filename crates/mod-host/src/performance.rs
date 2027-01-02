//! What a mod leaves out of the picture for speed, staged until its callback succeeds.
use super::{Instance, State, cinnabar::extension::performance as wit};
use anyhow::{Result, bail};
use mod_api::performance as bounds;
use std::ops::RangeInclusive;
pub use wit::{Helpers, Omissions, Options};

/// One mod's options. They describe the client rather than a world, so they outlive both.
#[derive(Default)]
pub(super) struct Performance {
    committed: Option<Options>,
    pending: Option<Option<Options>>,
    writes: u32,
}

impl Performance {
    /// Starts one callback's transaction and import budget.
    pub(super) fn begin_callback(&mut self) {
        self.pending = None;
        self.writes = 0;
    }

    /// Takes over what an isolated invocation staged.
    pub(super) fn accept(&mut self, transaction: Self) {
        self.pending = transaction.pending;
    }

    /// Publishes a successful callback's options.
    pub(super) fn commit(&mut self) {
        if let Some(options) = self.pending.take() {
            self.committed = options;
        }
    }
}

/// Names the first value outside its bounds.
fn check(options: &Options) -> Result<(), String> {
    let blocks = bounds::DISTANCE_BLOCKS;
    let values: [(&str, Option<u32>, RangeInclusive<u32>); 13] = [
        (
            "render-distance",
            options.render_distance,
            bounds::RENDER_DISTANCE,
        ),
        ("resolution", options.resolution, bounds::RESOLUTION_PERCENT),
        (
            "entity-distance",
            options.entity_distance,
            bounds::ENTITY_DISTANCE_PERCENT,
        ),
        ("players", options.players, bounds::COUNT),
        ("player-distance", options.player_distance, blocks.clone()),
        ("mobs", options.mobs, bounds::COUNT),
        ("dropped-items", options.dropped_items, bounds::COUNT),
        (
            "block-entity-distance",
            options.block_entity_distance,
            blocks.clone(),
        ),
        (
            "name-tag-distance",
            options.name_tag_distance,
            blocks.clone(),
        ),
        (
            "particle-share",
            options.particle_share,
            bounds::PARTICLE_PERCENT,
        ),
        ("particles", options.particles, bounds::COUNT),
        ("particle-distance", options.particle_distance, blocks),
        (
            "background-frame-rate",
            options.background_frame_rate,
            bounds::BACKGROUND_FRAME_RATE,
        ),
    ];
    for (name, value, range) in values {
        if value.is_some_and(|value| !range.contains(&value)) {
            return Err(format!(
                "{name} must be {} to {}",
                range.start(),
                range.end()
            ));
        }
    }
    Ok(())
}

impl wit::Host for State {
    fn set_options(&mut self, options: Option<Options>) -> Result<Result<(), String>> {
        self.performance.writes += 1;
        if self.performance.writes > mod_api::MAX_IMPORT_WRITES {
            bail!("performance import budget exhausted");
        }
        if !self.grants.performance {
            return Ok(Err("performance capability denied".into()));
        }
        if let Err(error) = options.as_ref().map_or(Ok(()), check) {
            return Ok(Err(error));
        }
        self.performance.pending = Some(options);
        Ok(Ok(()))
    }
}

impl Instance {
    /// Committed options of an active instance that still holds the grant.
    pub(crate) fn performance(&self) -> Option<&Options> {
        let state = self.store.data();
        state
            .performance
            .committed
            .as_ref()
            .filter(|_| self.is_active() && state.grants.performance)
    }
}

#[cfg(test)]
#[path = "performance_tests.rs"]
mod tests;

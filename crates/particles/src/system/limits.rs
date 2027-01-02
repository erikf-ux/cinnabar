//! The player's own limits on particles: how many live at once, how far away and how densely.

use super::{MAX_LIVE_PARTICLES, MAX_SPAWN_DISTANCE, ParticleSystem};
use crate::{
    def::{EffectDef, Lifetime, ParticleDef, Rate},
    draw::MAX_DRAW_DISTANCE,
    molang::Rng,
};

/// Local limits below the client's own. The default changes nothing, not even the random sequence.
///
/// Particles whose events start effects, play sounds or steer their emitter are neither thinned
/// nor kept out by distance; they stay undrawn where the limits hide them. Only `live` removes them.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ParticleLimits {
    /// Share of the particles an effect usually emits, 0 to 100; at 0 no particle is drawn.
    pub percent: u8,
    /// Particles alive at once, if fewer than [`MAX_LIVE_PARTICLES`].
    pub live: Option<u16>,
    /// How far from the camera particles appear, in blocks, if nearer than usual.
    pub blocks: Option<u16>,
}

impl Default for ParticleLimits {
    fn default() -> Self {
        Self {
            percent: 100,
            live: None,
            blocks: None,
        }
    }
}

/// How much one emitter may emit in the current step.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Emission {
    /// Share of the usual particles, 0 to 100.
    share: u8,
    /// Particles a single emission may add although the live budget is spent, displacing older ones.
    pub(crate) beyond_budget: usize,
}

impl Emission {
    pub(crate) const FULL: Self = Self {
        share: 100,
        beyond_budget: 1,
    };

    /// Whether nothing may be emitted at all.
    pub(crate) fn is_none(self) -> bool {
        self.share == 0
    }

    /// Keeps this share of `count`. The fraction left over is rolled, so effects made of single
    /// particles appear at the right rate; a full or empty share rolls nothing.
    pub(crate) fn thin(self, count: usize, rng: &mut Rng) -> usize {
        if self.share == 100 || count == 0 {
            return count;
        }
        let hundredths = count * usize::from(self.share);
        let rest = hundredths % 100;
        hundredths / 100 + usize::from(rest > 0 && rng.unit() * 100.0 < rest as f32)
    }

    /// Scales the number of particles an emitter sustains. Without this an emitter that refills
    /// itself would only fill up more slowly. A lasting single particle stays possible.
    pub(crate) fn capacity(self, usual: f32) -> f32 {
        if self.share == 100 {
            return usual;
        }
        (usual * f32::from(self.share) / 100.0).ceil().min(usual)
    }
}

impl ParticleLimits {
    /// Drops limits that are no lower than the usual ones, so they compare equal to the default.
    fn normalized(self) -> Self {
        Self {
            percent: self.percent.min(100),
            live: self
                .live
                .filter(|&live| usize::from(live) < MAX_LIVE_PARTICLES),
            blocks: self
                .blocks
                .filter(|&blocks| f32::from(blocks) < MAX_SPAWN_DISTANCE),
        }
    }

    /// Particles alive at once.
    pub(super) fn live(&self) -> usize {
        self.live.map_or(MAX_LIVE_PARTICLES, usize::from)
    }

    /// What an emitter of `def` at `position` may emit for a viewer at `camera`.
    pub(super) fn emission(
        &self,
        def: &EffectDef,
        position: [f32; 3],
        camera: [f32; 3],
    ) -> Emission {
        if *self == Self::default() {
            return Emission::FULL;
        }
        let out_of_reach = self.blocks.is_some_and(|blocks| {
            let distance_sq: f32 = (0..3).map(|i| (position[i] - camera[i]).powi(2)).sum();
            distance_sq > f32::from(blocks).powi(2)
        });
        let share = if self.live == Some(0) {
            0
        } else if fires_events(&def.particle) {
            100
        } else if out_of_reach {
            0
        } else {
            self.percent
        };
        // Endless emitters wait for room under a lowered budget. Were each to displace an older
        // particle every step, none would live long enough to be seen.
        let waits = self.live.is_some() && matches!(def.emitter.rate, Rate::Steady { .. });
        Emission {
            share,
            beyond_budget: usize::from(!waits),
        }
    }

    /// Whether a spawn would never show anything. Effects that emit for longer are admitted, since
    /// the camera may come nearer and hosts do not ask for them again.
    pub(super) fn refuses(&self, def: &EffectDef, position: [f32; 3], camera: [f32; 3]) -> bool {
        matches!(def.emitter.rate, Rate::Instant { .. } | Rate::Manual { .. })
            && matches!(def.emitter.lifetime, Lifetime::Once { .. })
            && self.emission(def, position, camera).is_none()
    }

    /// Squared distance within which particles draw; negative when none do.
    pub(crate) fn draw_reach_sq(&self) -> f32 {
        if self.percent == 0 {
            return -1.0;
        }
        self.blocks
            .map_or(MAX_DRAW_DISTANCE, |blocks| {
                f32::from(blocks).min(MAX_DRAW_DISTANCE)
            })
            .powi(2)
    }
}

/// Whether leaving out one of these particles could also leave out an effect, a sound or a change
/// to its emitter's variables.
fn fires_events(particle: &ParticleDef) -> bool {
    !particle.creation_events.is_empty()
        || !particle.expiration_events.is_empty()
        || !particle.timeline.is_empty()
        || !particle.travel_events.is_empty()
        || !particle.looping_travel_events.is_empty()
        || particle
            .collision
            .as_ref()
            .is_some_and(|collision| !collision.events.is_empty())
}

impl ParticleSystem {
    /// Applies the player's limits from now on, dropping the oldest particles a lower budget has no
    /// room for. Passing the current limits again does nothing.
    pub fn set_limits(&mut self, limits: ParticleLimits) {
        let limits = limits.normalized();
        if limits != self.limits {
            self.limits = limits;
            self.enforce_budget();
        }
    }

    /// The limits in force, without those at or above the usual values.
    #[must_use]
    pub fn limits(&self) -> ParticleLimits {
        self.limits
    }

    /// Drops the oldest particles until the live count fits the budget.
    pub(super) fn enforce_budget(&mut self) {
        let mut excess = self.live_particles().saturating_sub(self.limits.live());
        for victim in &mut self.emitters {
            if excess == 0 {
                break;
            }
            if victim.particles.is_empty() {
                continue;
            }
            let take = excess.min(victim.particles.len());
            self.bookkeeping.edit(victim, &mut self.atlas, |victim| {
                victim.particles.drain(..take);
            });
            excess -= take;
        }
    }
}

#[cfg(test)]
mod tests;

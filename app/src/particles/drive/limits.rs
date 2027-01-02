//! The player's draw limits, as the particle drive applies them.

use super::*;
use client_presentation::camera::CameraSettingsAuthority;
use particles::{ParticleLimits, named_request};
use render_api::DrawLimits;

const MAX_RAIN_SPLASHES_PER_FRAME: usize = 64;
const RAIN_SPLASH_EFFECT: &str = assets::facts::ParticleEffect::RainSplashParticle.identifier();

/// The limits in force; nothing is left out before the camera settings exist.
pub(super) fn current(settings: Option<&CameraSettingsAuthority>) -> DrawLimits {
    settings.map_or(DrawLimits::NONE, |settings| *settings.draw_limits())
}

/// The part of the limits the particle simulation enforces itself.
pub(super) fn particle_limits(limits: &DrawLimits) -> ParticleLimits {
    ParticleLimits {
        percent: limits.particle_percent,
        live: limits.particles,
        blocks: limits.particle_blocks,
    }
}

/// Empties the splash queue, drawing its first entries if `shown`. Splashes queued while hidden
/// never appear later.
pub(super) fn spawn_rain_splashes(
    system: &mut ParticleSystem,
    splashes: &mut RainSplashQueue,
    shown: bool,
) {
    let count = if shown {
        MAX_RAIN_SPLASHES_PER_FRAME
    } else {
        0
    };
    for position in splashes.positions.drain(..).take(count) {
        system.spawn(&named_request(RAIN_SPLASH_EFFECT, position, None));
    }
}

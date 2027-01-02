//! Applies the earliest mod's performance options: video settings through unsaved menu overrides,
//! draw limits through the camera authority presentation already reads, and the rest through the
//! resources of their owners.

use crate::frame_pacing::BackgroundFrameRate;
use bevy::prelude::*;
use client_audio::audio::AudioSettings;
use client_presentation::camera::CameraSettingsAuthority;
use client_shell::menu::MenuRuntime;
use client_state::ClientFrameSet;
use launcher::menu::settings_options::SettingId;
use mod_host::performance::{Helpers, Omissions, Options};
use render_api::{DrawLimits, far_terrain::FarTerrainMode};

pub(super) fn configure(app: &mut App) {
    app.init_resource::<BackgroundFrameRate>();
    app.add_systems(
        Update,
        publish
            .after(ClientFrameSet::NetworkSend)
            .before(ClientFrameSet::UiPreparation),
    );
}

const OVERRIDES: usize = 14;

/// Every video setting a mod may hold with the value `options` ask for.
fn overrides(options: Option<&Options>) -> [(SettingId, Option<i32>); OVERRIDES] {
    let value = |value: fn(&Options) -> Option<u32>| options.and_then(value).map(|v| v as i32);
    let held = |on: bool, value: i32| on.then_some(value);
    let omit = |visual| options.is_some_and(|options| options.omit.contains(visual));
    let keep = |helper| options.is_some_and(|options| options.keep.contains(helper));
    [
        (SettingId::RenderDistance, value(|o| o.render_distance)),
        (SettingId::RenderResolution, value(|o| o.resolution)),
        (SettingId::EntityDistance, value(|o| o.entity_distance)),
        (SettingId::Msaa, held(omit(Omissions::ANTI_ALIASING), 1)),
        (
            SettingId::Smaa,
            held(omit(Omissions::ANTI_ALIASING), ui::SmaaMode::Off as i32),
        ),
        (
            SettingId::MotionBlur,
            held(
                omit(Omissions::MOTION_BLUR),
                ui::MotionBlurQuality::Off.index(),
            ),
        ),
        (
            SettingId::SmoothLighting,
            held(omit(Omissions::SMOOTH_LIGHTING), 0),
        ),
        (
            SettingId::TransparentLeaves,
            held(omit(Omissions::TRANSPARENT_LEAVES), 0),
        ),
        (SettingId::RenderClouds, held(omit(Omissions::CLOUDS), 0)),
        (
            SettingId::DynamicLights,
            held(omit(Omissions::DYNAMIC_LIGHTS), 0),
        ),
        (
            SettingId::ShowOtherPlayerCosmetics,
            held(omit(Omissions::OTHER_COSMETICS), 0),
        ),
        (
            SettingId::ChunkOcclusionCulling,
            held(keep(Helpers::OCCLUSION_CULLING), 1),
        ),
        (
            SettingId::DynamicResolution,
            held(keep(Helpers::DYNAMIC_RESOLUTION), 1),
        ),
        (
            SettingId::FarTerrain,
            held(keep(Helpers::FAR_TERRAIN), FarTerrainMode::On.index()),
        ),
    ]
}

/// The limits in `options`, whose values the host already checked.
fn limits(options: Option<&Options>) -> DrawLimits {
    let Some(options) = options else {
        return DrawLimits::NONE;
    };
    let limit = |value: Option<u32>| value.map(|value| value.min(u32::from(u16::MAX)) as u16);
    let drawn = |visual| !options.omit.contains(visual);
    DrawLimits {
        players: limit(options.players),
        player_blocks: limit(options.player_distance),
        mobs: limit(options.mobs),
        dropped_items: limit(options.dropped_items),
        block_entity_blocks: limit(options.block_entity_distance),
        name_tag_blocks: limit(options.name_tag_distance),
        actor_shadows: drawn(Omissions::ACTOR_SHADOWS),
        particle_percent: options
            .particle_share
            .map_or(100, |share| share.min(100) as u8),
        particles: limit(options.particles),
        particle_blocks: limit(options.particle_distance),
        break_particles: drawn(Omissions::BREAK_PARTICLES),
        precipitation: drawn(Omissions::PRECIPITATION),
    }
}

/// Whether a mod may only lower this setting. Its value is a request to draw less, so a player
/// who already draws less keeps that.
fn only_lowers(id: SettingId) -> bool {
    matches!(id, SettingId::RenderResolution | SettingId::EntityDistance)
}

/// Passes on what changed since `applied`. An override is asked for once, so a setting the
/// player then changes in the menu stays changed.
fn hold(
    options: Option<&Options>,
    applied: &mut [Option<i32>; OVERRIDES],
    menu: &mut impl std::ops::DerefMut<Target = MenuRuntime>,
) {
    for ((id, wanted), applied) in overrides(options).into_iter().zip(applied) {
        let value = menu.settings_snapshot().0.value(id);
        if *applied != wanted {
            *applied = wanted;
            let own = menu.overridden_option(id).unwrap_or(value);
            let wanted = wanted.map(|wanted| {
                if only_lowers(id) {
                    wanted.min(own)
                } else {
                    wanted
                }
            });
            menu.set_session_option(id, wanted);
        } else if id == SettingId::RenderResolution
            && let (Some(wanted), Some(own)) = (wanted, menu.overridden_option(id))
            && value != wanted.min(own)
        {
            // The resolution the client recommends follows the window's size and the GPU.
            menu.set_session_option(id, Some(wanted.min(own)));
        }
    }
}

fn publish(
    runtime: Option<Res<super::ModRuntime>>,
    menu: Option<ResMut<MenuRuntime>>,
    camera: Option<ResMut<CameraSettingsAuthority>>,
    audio: Option<ResMut<AudioSettings>>,
    mut background: ResMut<BackgroundFrameRate>,
    mut applied: Local<[Option<i32>; OVERRIDES]>,
) {
    let options = runtime
        .as_deref()
        .filter(|runtime| !runtime.suspended)
        .and_then(|runtime| {
            (0..runtime.hosts.host_count()).find_map(|i| runtime.hosts.host(i).performance())
        });
    if let Some(mut menu) = menu {
        hold(options, &mut applied, &mut menu);
    }
    if let Some(mut camera) = camera {
        let limits = limits(options);
        if *camera.draw_limits() != limits {
            camera.set_draw_limits(limits);
        }
    }
    let save_memory =
        options.is_some_and(|options| options.keep.contains(Helpers::SMALL_SOUND_CACHE));
    if let Some(mut audio) = audio
        && audio.save_memory != save_memory
    {
        audio.save_memory = save_memory;
    }
    let rate = options
        .and_then(|options| options.background_frame_rate)
        .map(|rate| rate.min(u32::from(u16::MAX)) as u16);
    background.set_if_neq(BackgroundFrameRate(rate));
}

#[cfg(test)]
#[path = "performance_tests.rs"]
mod tests;

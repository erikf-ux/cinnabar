use super::{
    crack_tests::{stream, system},
    *,
};
use client_audio::audio::{EchoLedger, EchoOrigin};
use client_presentation::camera::CameraSettingsAuthority;
use render_api::DrawLimits;

/// Runs `test` with block particles drawn or left out.
fn with_routing(break_particles: bool, test: impl FnOnce(&Routing<'_, '_>)) {
    let stream = stream(false);
    let registry = sim::CollisionRegistry::default();
    let world = StreamParticleWorld::new(&stream, &registry, None);
    test(&Routing {
        world: &world,
        stream: &stream,
        mode: stream.network_id_mode(),
        icons: None,
        break_particles,
    });
}

#[test]
fn a_hidden_break_still_pairs_with_its_server_echo() {
    let mut system = system();
    let mut echoes = EchoLedger::default();
    let mut route = |origin, block, shown| {
        with_routing(shown, |routing| {
            route_block_break(&mut system, routing, &mut echoes, origin, 1, block, 0.0);
        });
        system.emitter_count()
    };
    assert_eq!(route(EchoOrigin::Client, [8; 3], false), 0);
    assert_eq!(
        route(EchoOrigin::Packet, [8; 3], true),
        0,
        "the packet repeats a break the player already made"
    );
    assert_eq!(route(EchoOrigin::Packet, [9; 3], true), 1);
}

#[test]
fn cracks_follow_the_block_particle_choice() {
    for (shown, expected) in [(false, 0), (true, 1)] {
        let mut system = system();
        with_routing(shown, |routing| {
            spawn_block_crack(&mut system, routing, [8; 3], 1, 1);
        });
        assert_eq!(system.emitter_count(), expected);
    }
}

#[test]
fn hidden_rain_discards_its_splashes() {
    let mut system = ParticleSystem::default();
    let name = assets::facts::ParticleEffect::RainSplashParticle.identifier();
    let effect = format!(
        r#"{{"particle_effect":{{"description":{{"identifier":"{name}","basic_render_parameters":{{"material":"particles_alpha","texture":"test"}}}},"components":{{"minecraft:emitter_rate_instant":{{"num_particles":1}},"minecraft:emitter_lifetime_once":{{}},"minecraft:particle_lifetime_expression":{{"max_lifetime":1}},"minecraft:particle_appearance_billboard":{{"size":[0.05,0.05]}}}}}}}}"#
    );
    assert!(system.register_effect(effect.as_bytes()));
    for (shown, expected) in [(false, 0), (true, 3)] {
        let mut splashes = RainSplashQueue {
            positions: vec![[0.0; 3]; 3],
        };
        limits::spawn_rain_splashes(&mut system, &mut splashes, shown);
        assert!(splashes.positions.is_empty());
        assert_eq!(system.emitter_count(), expected);
    }
}

#[test]
fn the_drive_applies_the_particle_limits() {
    let drawn = |limits| {
        let mut app = super::wither_tests::scene(10, 0.0);
        super::wither_tests::camera(&mut app, 0.0);
        let mut settings = CameraSettingsAuthority::default();
        settings.set_draw_limits(limits);
        app.insert_resource(settings);
        super::wither_tests::advance(&mut app, 2);
        app.update();
        super::wither_tests::counts(&app).iter().sum::<usize>()
    };
    assert!(drawn(DrawLimits::NONE) > 5);
    for (limits, expected) in [
        (
            DrawLimits {
                particles: Some(5),
                ..DrawLimits::NONE
            },
            5,
        ),
        (
            DrawLimits {
                particle_percent: 0,
                ..DrawLimits::NONE
            },
            0,
        ),
        (
            // The actors stand 64 blocks from the camera.
            DrawLimits {
                particle_blocks: Some(16),
                ..DrawLimits::NONE
            },
            0,
        ),
    ] {
        assert_eq!(drawn(limits), expected, "{limits:?}");
    }
}

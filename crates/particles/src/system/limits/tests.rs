use super::*;
use crate::{EmptyWorld, ParticleView, SpawnRequest};

const ONCE: &str = r#""minecraft:emitter_lifetime_once":{"active_time":1}"#;
const LOOPING: &str = r#""minecraft:emitter_lifetime_looping":{"active_time":1000}"#;

/// Registers a long-lived unlit quad effect with the given emitter and particle components.
fn register(system: &mut ParticleSystem, name: &str, components: &str, events: &str) {
    let json = format!(
        r#"{{"particle_effect":{{"description":{{"identifier":"test:{name}",
        "basic_render_parameters":{{"material":"particles_alpha","texture":"x"}}}},
        "events":{{{events}}},
        "components":{{{components},
        "minecraft:particle_lifetime_expression":{{"max_lifetime":100}},
        "minecraft:particle_appearance_billboard":{{"size":[0.1,0.1],"facing_camera_mode":"rotate_xyz"}}}}}}}}"#
    );
    assert!(system.register_effect(json.as_bytes()), "{json}");
}

fn burst(count: usize) -> String {
    format!(r#"{ONCE},"minecraft:emitter_rate_instant":{{"num_particles":{count}}}"#)
}

fn steady(lifetime: &str, rate: usize, max: usize) -> String {
    format!(
        r#"{lifetime},"minecraft:emitter_rate_steady":{{"spawn_rate":{rate},"max_particles":{max}}}"#
    )
}

/// A system with one effect, `test:effect`.
fn system(components: &str, limits: ParticleLimits) -> ParticleSystem {
    let mut system = ParticleSystem::default();
    register(&mut system, "effect", components, "");
    system.set_limits(limits);
    system
}

fn spawn(system: &mut ParticleSystem, z: f32) -> Option<u64> {
    system.spawn(&SpawnRequest {
        effect: "test:effect".into(),
        position: [0.0, 0.0, z],
        ..SpawnRequest::default()
    })
}

fn view() -> ParticleView {
    ParticleView {
        position: [0.0; 3],
        right: [1.0, 0.0, 0.0],
        up: [0.0, 1.0, 0.0],
        forward: [0.0, 0.0, -1.0],
        half_diagonal: 1.0,
    }
}

fn drawn(system: &mut ParticleSystem) -> usize {
    system.build_draw(&view(), &EmptyWorld).opaque.len()
}

fn percent(percent: u8) -> ParticleLimits {
    ParticleLimits {
        percent,
        ..ParticleLimits::default()
    }
}

fn live(live: u16) -> ParticleLimits {
    ParticleLimits {
        live: Some(live),
        ..ParticleLimits::default()
    }
}

fn blocks(blocks: u16) -> ParticleLimits {
    ParticleLimits {
        blocks: Some(blocks),
        ..ParticleLimits::default()
    }
}

#[test]
fn limits_at_or_above_the_usual_values_change_nothing() {
    let run = |limits| {
        let components = format!(
            r#"{},"minecraft:emitter_shape_sphere":{{"radius":3}}"#,
            steady(LOOPING, 200, 50)
        );
        let mut system = system(&components, limits);
        for z in [-5.0, -20.0, -120.0] {
            spawn(&mut system, z).unwrap();
        }
        let mut frames = Vec::new();
        for _ in 0..20 {
            system.tick(0.05, &EmptyWorld);
            frames.push(system.build_draw(&view(), &EmptyWorld).opaque);
        }
        (system.limits(), frames)
    };
    let usual = run(ParticleLimits::default());
    assert!(!usual.1[19].is_empty());
    let raised = run(ParticleLimits {
        percent: u8::MAX,
        live: Some(u16::MAX),
        blocks: Some(u16::MAX),
    });
    assert!(raised == usual);
}

#[test]
fn a_lower_budget_keeps_the_newest_particles_and_applies_at_once() {
    let mut system = system(&burst(40), ParticleLimits::default());
    let ids = [-1.0, -2.0, -3.0].map(|z| spawn(&mut system, z).unwrap());
    system.tick(0.01, &EmptyWorld);
    assert_eq!(system.live_particles(), 120);
    system.set_limits(live(50));
    assert_eq!(system.live_particles(), 50, "lowered without a tick");
    let left = ids.map(|id| system.emitter(id).unwrap().particles.len());
    assert_eq!(left, [0, 10, 40]);
    let newest = spawn(&mut system, -4.0).unwrap();
    system.tick(0.01, &EmptyWorld);
    assert_eq!(system.live_particles(), 50);
    assert!(!system.emitter(newest).unwrap().particles.is_empty());
    system.set_limits(ParticleLimits::default());
    spawn(&mut system, -5.0).unwrap();
    system.tick(0.01, &EmptyWorld);
    assert_eq!(system.live_particles(), 90, "raised again");
}

#[test]
fn endless_emitters_do_not_replace_each_others_particles_under_a_lower_budget() {
    let mut system = system(&steady(LOOPING, 1000, 1000), live(20));
    for _ in 0..30 {
        spawn(&mut system, -1.0).unwrap();
    }
    for _ in 0..10 {
        system.tick(0.05, &EmptyWorld);
        assert_eq!(system.live_particles(), 20);
    }
    let youngest = system
        .emitters
        .iter()
        .flat_map(|emitter| &emitter.particles)
        .map(|particle| particle.age)
        .fold(f32::INFINITY, f32::min);
    assert!(youngest > 0.4, "particles live on: {youngest}");
}

#[test]
fn a_budget_of_none_leaves_no_particle_even_within_a_tick() {
    for components in [burst(1), steady(LOOPING, 100, 10)] {
        let components = format!(
            r#"{components},"minecraft:particle_lifetime_events":{{"creation_event":"ping"}}"#
        );
        let mut system = ParticleSystem::default();
        let ping = r#""ping":{"sound_effect":{"event_name":"test.ping"}}"#;
        register(&mut system, "effect", &components, ping);
        system.set_limits(live(0));
        spawn(&mut system, -1.0);
        system.tick(0.1, &EmptyWorld);
        assert_eq!(system.live_particles(), 0);
        assert!(system.take_sounds().is_empty(), "none was created");
    }
}

#[test]
fn a_share_thins_bursts_exactly_and_single_particles_fairly() {
    let mut bursts = system(&burst(10), percent(50));
    spawn(&mut bursts, -1.0).unwrap();
    bursts.tick(0.01, &EmptyWorld);
    assert_eq!(bursts.live_particles(), 5);

    for (share, expected) in [(25, 480..=720), (75, 1680..=1920)] {
        let mut singles = system(&burst(1), percent(share));
        let mut shown = 0;
        for _ in 0..24 {
            for _ in 0..100 {
                spawn(&mut singles, -1.0).unwrap();
            }
            singles.tick(0.01, &EmptyWorld);
            shown += singles.live_particles();
            assert_eq!(
                singles.emitter_count(),
                singles.live_particles(),
                "emitters without a particle leave at once"
            );
            singles.clear();
        }
        assert!(expected.contains(&shown), "{share} percent: {shown}");
    }
}

#[test]
fn a_share_of_none_emits_nothing_and_hides_what_is_left() {
    let mut system = system(&burst(3), ParticleLimits::default());
    spawn(&mut system, -3.0).unwrap();
    system.tick(0.01, &EmptyWorld);
    assert_eq!(drawn(&mut system), 3);
    system.set_limits(percent(0));
    assert_eq!(drawn(&mut system), 0);
    assert!(spawn(&mut system, -3.0).is_none());
    system.tick(0.01, &EmptyWorld);
    assert_eq!(system.live_particles(), 3);
}

#[test]
fn endless_effects_sustain_a_share_of_their_particles_and_return_when_raised() {
    for (max, share, sustained) in [(30, 50, 15), (30, 0, 0), (1, 10, 1)] {
        let mut system = system(&steady(LOOPING, 200, max), percent(share));
        spawn(&mut system, -1.0).unwrap();
        for _ in 0..40 {
            system.tick(0.05, &EmptyWorld);
        }
        assert_eq!(system.live_particles(), sustained, "{share} of {max}");
        system.set_limits(ParticleLimits::default());
        for _ in 0..10 {
            system.tick(0.05, &EmptyWorld);
        }
        assert_eq!(system.live_particles(), max);
    }
}

/// A single parent particle starts a burst of four and plays a sound.
fn nested(limits: ParticleLimits) -> ParticleSystem {
    let mut system = ParticleSystem::default();
    let parent = format!(
        r#"{},"minecraft:particle_lifetime_events":{{"creation_event":"boom"}}"#,
        burst(1)
    );
    let boom = r#""boom":{"sequence":[{"sound_effect":{"event_name":"test.boom"}},
        {"particle_effect":{"effect":"test:child","type":"emitter"}}]}"#;
    register(&mut system, "effect", &parent, boom);
    register(&mut system, "child", &burst(4), "");
    system.set_limits(limits);
    system
}

#[test]
fn particles_that_start_effects_and_sounds_are_never_left_out() {
    for (limits, children) in [(percent(50), 2), (percent(0), 0), (blocks(16), 0)] {
        for _ in 0..20 {
            let mut system = nested(limits);
            spawn(&mut system, -20.0).unwrap();
            system.tick(0.01, &EmptyWorld);
            system.tick(0.01, &EmptyWorld);
            assert_eq!(system.take_sounds().len(), 1, "{limits:?}");
            assert_eq!(system.live_particles(), 1 + children, "{limits:?}");
            let shown = if children == 0 { 0 } else { 1 + children };
            assert_eq!(drawn(&mut system), shown, "{limits:?}");
        }
    }
}

#[test]
fn a_nearer_reach_refuses_far_bursts_and_hides_far_particles() {
    let mut system = system(&burst(1), ParticleLimits::default());
    let far = spawn(&mut system, -20.0).unwrap();
    spawn(&mut system, -10.0).unwrap();
    system.tick(0.01, &EmptyWorld);
    assert_eq!(drawn(&mut system), 2);
    system.set_limits(blocks(16));
    assert_eq!(drawn(&mut system), 1);
    assert!(spawn(&mut system, -20.0).is_none());
    assert!(spawn(&mut system, -10.0).is_some());
    system.discard_hidden(far, Some(&view()));
    assert!(!system.contains_emitter(far));
}

#[test]
fn a_far_endless_effect_starts_once_the_camera_comes_near() {
    let mut system = system(&steady(LOOPING, 100, 10), blocks(16));
    spawn(&mut system, -20.0).expect("hosts never ask for it again");
    system.tick(0.2, &EmptyWorld);
    assert_eq!(system.live_particles(), 0);
    system.set_camera([0.0, 0.0, -10.0]);
    system.tick(0.2, &EmptyWorld);
    assert_eq!(system.live_particles(), 10);
}

#[test]
fn shared_foliage_emitters_follow_the_same_limits() {
    let components = r#""minecraft:emitter_lifetime_expression":{},
        "minecraft:emitter_rate_manual":{"max_particles":1000}"#;
    let leaves = |limits| {
        let mut system = system(components, limits);
        for _ in 0..400 {
            system.spawn_biome_tinted("test:effect", [0, 0, -20], [1.0; 4]);
        }
        system.live_particles()
    };
    assert_eq!(leaves(ParticleLimits::default()), 400);
    assert!((150..=250).contains(&leaves(percent(50))));
    assert_eq!(leaves(percent(0)), 0);
    assert_eq!(leaves(blocks(16)), 0);
    assert_eq!(leaves(live(30)), 30);
    assert_eq!(leaves(live(0)), 0);
}

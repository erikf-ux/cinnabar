use super::tests::effect;
use super::*;
use crate::atlas::ParticleAtlas;

/// A burst of `count` particles, which needs no random number of its own.
fn emitter(count: usize) -> Emitter {
    let json = format!(
        r#"{{"particle_effect":{{"description":{{"identifier":"t",
        "basic_render_parameters":{{"material":"particles_alpha","texture":"x"}}}},
        "components":{{"minecraft:emitter_lifetime_once":{{"active_time":1}},
        "minecraft:emitter_rate_instant":{{"num_particles":{count}}},
        "minecraft:emitter_shape_sphere":{{"radius":1}},
        "minecraft:particle_lifetime_expression":{{"max_lifetime":1}},
        "minecraft:particle_appearance_billboard":{{"size":[0.1,0.1]}}}}}}}}"#
    );
    Emitter::new(
        1,
        effect(&json),
        ParticleAtlas::default().fallback(),
        &SpawnRequest::default(),
        7,
    )
}

#[test]
fn a_full_share_draws_random_numbers_only_for_its_particles() {
    for count in [0, 1, 5] {
        let (mut advanced, mut reference) = (emitter(count), emitter(count));
        advanced.advance(0.05, &mut Outputs::default(), 100);
        for _ in 0..count {
            reference.spawn_particle(&mut Outputs::default());
        }
        assert_eq!(advanced.particles.len(), count);
        assert_eq!(advanced.rng.next_u32(), reference.rng.next_u32());
    }
}

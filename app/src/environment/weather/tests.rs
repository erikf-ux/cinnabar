use super::*;
use bevy::prelude::{App, Update};
use protocol::{
    BiomeDefinitionEvent, BiomeDefinitionsEvent, LevelChunkEvent, LevelChunkMode, WorldBootstrap,
    WorldEvent,
};
use render_api::DrawLimits;
use std::{sync::Arc, time::Duration};

const CAMERA: [f32; 3] = [8.0, -50.0, 8.0];

/// A rainy overworld whose only loaded column has a biome it rains in.
fn rainy_app() -> App {
    let mut stream = WorldStream::new(WorldBootstrap {
        local_player_unique_id: 1,
        dimension: 0,
        local_player_runtime_id: 1,
        player_position: CAMERA,
        world_spawn_position: [0; 3],
        air_network_id: protocol_ids::SEQUENTIAL_AIR_NETWORK_ID,
        block_network_ids_are_hashes: false,
    });
    stream
        .submit(
            1,
            WorldEvent::BiomeDefinitions(BiomeDefinitionsEvent {
                definitions: Arc::from([BiomeDefinitionEvent {
                    biome_id: Some(7),
                    name: "example:rainy".into(),
                    temperature: 0.8,
                    downfall: 0.8,
                    snow_foliage: 0.0,
                    max_snow_accumulation: None,
                    map_water_color: 0xff44_6688,
                }]),
            }),
        )
        .unwrap();
    // Uniform raw biome 7, which the remaining vertical slots inherit.
    let mut payload = vec![1, 14];
    payload.extend(std::iter::repeat_n(
        0xff,
        protocol::vanilla_dimension_range(0)
            .unwrap()
            .sub_chunk_count
            - 1,
    ));
    payload.push(0);
    stream
        .submit(
            2,
            WorldEvent::LevelChunk(LevelChunkEvent {
                dimension: 0,
                x: 0,
                z: 0,
                mode: LevelChunkMode::Inline { count: 0 },
                payload,
            }),
        )
        .unwrap();
    test_time::eventually("rainy column publication", || {
        stream.poll(CAMERA, 0);
        stream.committed_sequence() >= 2
    });
    assert_eq!(stream.camera_biome_id(CAMERA), Some(7));

    let mut app = App::new();
    app.insert_resource(AtmosphereFrame::from_bedrock_time(6_000.0, 1.0, 0.0))
        .insert_resource(ClientWorld::with_stream(stream))
        .init_resource::<Time<Real>>()
        .init_resource::<PrecipitationScene>()
        .init_resource::<RainSplashQueue>()
        .init_resource::<PrecipitationMixResource>()
        .init_resource::<CameraSettingsAuthority>()
        .add_systems(Update, update_precipitation_scene);
    app.world_mut().spawn((
        FlyCamera::default(),
        Transform::from_translation(CAMERA.into()),
    ));
    app
}

/// Runs a second of frames and returns the last one's layers and mix.
fn run(
    app: &mut App,
) -> (
    Vec<render_model::PrecipitationLayerRecord>,
    PrecipitationMix,
) {
    for _ in 0..10 {
        app.world_mut()
            .resource_mut::<Time<Real>>()
            .advance_by(Duration::from_millis(100));
        app.update();
    }
    (
        app.world().resource::<PrecipitationScene>().layers.clone(),
        app.world().resource::<PrecipitationMixResource>().0,
    )
}

fn show_precipitation(app: &mut App, precipitation: bool) {
    app.world_mut()
        .resource_mut::<CameraSettingsAuthority>()
        .set_draw_limits(DrawLimits {
            precipitation,
            ..DrawLimits::NONE
        });
}

#[test]
fn hidden_rain_draws_nothing_and_continues_as_if_it_had_been_shown() {
    let (mut hidden, mut shown) = (rainy_app(), rainy_app());
    let (layers, mix) = run(&mut hidden);
    assert!(!layers.is_empty());
    assert!(mix.rain > 0.0);
    assert_eq!(run(&mut shown).0, layers);

    show_precipitation(&mut hidden, false);
    let (layers, hidden_mix) = run(&mut hidden);
    assert!(layers.is_empty());
    assert_eq!(hidden_mix, mix, "the rain's sound and light read the mix");
    run(&mut shown);

    show_precipitation(&mut hidden, true);
    assert_eq!(run(&mut hidden), run(&mut shown));
}

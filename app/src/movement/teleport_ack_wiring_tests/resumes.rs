//! Whatever silences a playing client's movement ends without a new session.
use super::*;
use client_session::CapturedPackets;
use gameplay::movement::PhysicsAuthorityFault;

/// A session in open air, where a player whose input flows falls and reports its turning.
struct Playing {
    app: App,
    wire: CapturedPackets,
    sequence: u64,
    yaw: f32,
    completions: usize,
}

impl Playing {
    fn start() -> Self {
        let mut physics = LocalPhysicsController::default();
        physics.reanchor_network_position([0.0, 90.0, 0.0], 100, false);
        let mut app = wiring_app(authorized_ticker(false), physics);
        app.world_mut()
            .resource_mut::<ClientWorld>()
            .set_stream(respawn::stream_of_air());
        let (network, wire) = NetworkHandle::<PackApplication>::stub_capturing_packets();
        app.insert_resource(network)
            .insert_resource(AcceptanceRun::new(None, None, false))
            .insert_resource(client_presentation::camera::AutoFly::new(false))
            .init_resource::<client_state::SemanticInputSnapshot>()
            .add_systems(
                Update,
                (
                    advance_dimension_transfer,
                    crate::movement::advance_local_physics,
                )
                    .chain()
                    .after(reconcile_world_stream_before_physics),
            );
        let mut playing = Self {
            app,
            wire,
            sequence: 5,
            yaw: 0.0,
            completions: 0,
        };
        playing.health(20.0);
        assert_eq!(playing.play(3).len(), 3);
        playing
    }

    fn receive(&mut self, event: WorldEvent) {
        self.sequence += 1;
        submit(&mut self.app, self.sequence, event);
    }

    fn health(&mut self, current: f32) {
        self.receive(WorldEvent::Actor(protocol::ActorEvent::Attributes(
            protocol::ActorAttributesUpdateEvent {
                runtime_id: 1,
                dimension: 0,
                tick: 0,
                attributes: std::sync::Arc::from([protocol::ActorAttribute {
                    name: protocol_ids::Attribute::Health.wire_name().into(),
                    min: 0.0,
                    max: 20.0,
                    current,
                    default: None,
                    modifiers: Default::default(),
                }]),
            },
        )));
    }

    fn respawn(&mut self, state: u8) {
        self.receive(WorldEvent::Respawn(RespawnEvent {
            position: [0.0, 90.0, 0.0],
            state,
            runtime_entity_id: 0,
        }));
    }

    fn teleport(&mut self) {
        self.receive(WorldEvent::MovePlayer(MovePlayerEvent {
            runtime_id: 1,
            position: [0.0, 90.0, 0.0],
            teleported: true,
            mode: protocol::MovePlayerMode::Teleport,
            ..MovePlayerEvent::default()
        }));
    }

    /// Plays `ticks` frames of one tick each, turning a degree in each, and returns the
    /// `[yaw, height]` of every input that reached the wire.
    fn play(&mut self, ticks: usize) -> Vec<[f32; 2]> {
        let mut inputs = Vec::new();
        for _ in 0..ticks {
            self.yaw += 1.0;
            let world = self.app.world_mut();
            world
                .resource_mut::<LocalViewPose>()
                .set_rotation(session_world::bedrock_camera_rotation(self.yaw, 0.0));
            world
                .resource_mut::<bevy::prelude::Time<bevy::time::Real>>()
                .advance_by(simulation_clock::TICK_DURATION);
            self.app.update();
            let world = self.app.world_mut();
            world.resource_scope(|world, mut ticker: bevy::prelude::Mut<MovementTicker>| {
                let network = world.resource::<NetworkHandle<PackApplication>>();
                let mut written = Vec::new();
                flush_player_auth_inputs(
                    &mut ticker,
                    8,
                    Some(evidence_context()),
                    |identity, packet| {
                        written.push(identity);
                        network.send_movement_packet(packet)
                    },
                )
                .unwrap();
                for identity in written {
                    assert!(ticker.acknowledge_physics_send(identity));
                }
                ticker.discard_tick_evidence();
            });
            for packet in self.wire.drain() {
                if packet == protocol::respawn_ready_packet(1) {
                    self.completions += 1;
                } else {
                    let input = player_auth_input_trace_sample(&packet).unwrap();
                    inputs.push([input.yaw, input.position[1]]);
                }
            }
        }
        inputs
    }
}

/// Minigame servers revive a player by restoring health and teleporting, so waiting for the ready
/// control would silence movement for the rest of the session.
#[test]
fn every_way_back_to_life_resumes_movement() {
    type Script = fn(&mut Playing);
    let lives: [(&str, usize, Script); 8] = [
        ("health", 0, |game| {
            game.health(0.0);
            game.play(40);
            game.health(20.0);
        }),
        ("health and a teleport", 0, |game| {
            game.health(0.0);
            game.play(40);
            game.health(20.0);
            game.teleport();
        }),
        ("both lives in one frame", 0, |game| {
            game.health(0.0);
            game.health(20.0);
            game.teleport();
        }),
        ("an abandoned handshake", 0, |game| {
            game.respawn(0);
            game.health(0.0);
            game.play(40);
            game.health(20.0);
            game.teleport();
        }),
        ("a search after the revival", 0, |game| {
            game.health(0.0);
            game.health(20.0);
            game.play(1);
            game.respawn(0);
        }),
        ("a search without a death", 0, |game| {
            game.respawn(0);
            game.teleport();
        }),
        ("a finished handshake", 1, |game| {
            game.respawn(0);
            game.health(0.0);
            game.play(40);
            game.respawn(1);
            game.health(20.0);
        }),
        ("a ready control after the revival", 1, |game| {
            game.health(0.0);
            game.play(40);
            game.health(20.0);
            game.play(40);
            game.respawn(1);
        }),
    ];
    for (name, completions, back_to_life) in lives {
        let mut game = Playing::start();
        back_to_life(&mut game);
        // Allows for the frame that discards the time since the last anchor, and the grace.
        game.play(8);
        let inputs = game.play(5);
        assert_eq!(inputs.len(), 5, "{name}: every tick sends its input");
        for pair in inputs.windows(2) {
            assert_eq!(pair[1][0], pair[0][0] + 1.0, "{name}: turning is reported");
            assert!(pair[1][1] < pair[0][1], "{name}: the player falls");
        }
        assert_eq!(game.completions, completions, "{name}");
    }
}

#[test]
fn a_dead_player_stays_silent_and_a_ready_control_still_precedes_its_input() {
    let mut game = Playing::start();
    game.health(0.0);
    assert!(game.play(200).is_empty());
    // Dragonfly restores health just before its ready control.
    game.health(20.0);
    assert!(game.play(3).is_empty());
    assert_eq!(game.completions, 0);
    game.respawn(1);
    game.play(4);
    assert_eq!(game.completions, 1);
    assert_eq!(game.play(5).len(), 5);
}

/// A fault used to end movement until the player rejoined.
#[test]
fn a_movement_fault_is_a_pause() {
    let mut game = Playing::start();
    let world = game.app.world_mut();
    world
        .resource_mut::<MovementTicker>()
        .record_physics_fault(PhysicsAuthorityFault::OutboxOverflow);
    world.resource_mut::<LocalPhysicsController>().deactivate();
    assert!(game.play(19).is_empty());
    // A server that moves the player meanwhile still decides where it goes on.
    game.teleport();
    game.play(4);
    let inputs = game.play(5);
    assert_eq!(inputs.len(), 5);
    assert_eq!(inputs[4][0], game.yaw);
    assert!(inputs[0][1] < 90.0 && inputs[0][1] > 85.0, "{inputs:?}");
}

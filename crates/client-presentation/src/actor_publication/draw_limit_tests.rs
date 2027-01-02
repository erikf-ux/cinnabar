//! The local limits on drawn players and mobs: which bodies a crowded frame leaves out.
use super::*;
use protocol::{ActorLinkEvent, ActorLinkType, ActorMetadata, ActorMetadataValue};
use protocol_ids::ActorFlag;

const PLAYERS: [u64; 3] = [1, 2, 3];
/// The fixture's local player, whose id follows the crowd's.
const LOCAL: u64 = 4;
const MOBS: [u64; 3] = [11, 12, 13];
/// The sequence of the first event after the fixture's own.
const NEXT: u64 = LOCAL + 1 + MOBS.len() as u64;

/// Later ids stand nearer, so runtime-id order would keep exactly the wrong bodies.
fn feet(id: u64) -> [f32; 3] {
    let x = if id > LOCAL { 2.0 } else { -2.0 };
    [x, 0.0, -30.0 + 5.0 * (id % 10) as f32]
}

fn world(feet_of: impl Fn(u64) -> [f32; 3]) -> (WorldStream, ActorArtworkPages) {
    let (assets, artwork) = catalog(None, true, "Geometry.default");
    let mut stream = crowd_world(
        &assets,
        PLAYERS.len() as u64,
        |id| skin(id, false),
        &feet_of,
    );
    for (sequence, id) in (LOCAL + 1..).zip(MOBS) {
        let spawn = spawn(id, creeper(), feet_of(id));
        submit(
            &mut stream,
            sequence,
            WorldEvent::Actor(ActorEvent::Spawn(spawn)),
        );
    }
    stream.advance_actor_interpolation_frame(3);
    (stream, artwork)
}

fn creeper() -> ActorKind {
    ActorKind::Entity {
        identifier: "minecraft:creeper".into(),
    }
}

fn submit(stream: &mut WorldStream, sequence: u64, event: WorldEvent) {
    stream.submit(sequence, event).unwrap();
}

fn limited(players: Option<u16>, mobs: Option<u16>) -> Caches {
    Caches {
        limits: bodies::BodyLimits {
            players,
            mobs,
            player_distance: None,
        },
        ..Default::default()
    }
}

/// The sorted ids of the remote bodies drawn from eye height at `x`, looking ahead.
fn drawn_from(
    stream: &WorldStream,
    artwork: &ActorArtworkPages,
    caches: &mut Caches,
    x: f32,
) -> Vec<u64> {
    let ahead = view();
    let view = render_model::ActorCullView {
        camera_position: ahead.camera_position + Vec3::X * x,
        clip_from_world: ahead.clip_from_world * glam::Mat4::from_translation(-Vec3::X * x),
        ..ahead
    };
    let sampled = caches.sample_with_view(stream, artwork, 0.5, Some(view)).0;
    let mut drawn: Vec<_> = sampled
        .remotes
        .iter()
        .map(|body| body.submission.input.identity.runtime_id)
        .collect();
    drawn.sort_unstable();
    drawn
}

fn drawn(stream: &WorldStream, artwork: &ActorArtworkPages, caches: &mut Caches) -> Vec<u64> {
    drawn_from(stream, artwork, caches, 0.0)
}

#[test]
fn players_and_mobs_are_counted_apart_and_the_nearest_stay() {
    let (stream, artwork) = world(feet);
    for (players, mobs, expected) in [
        (None, None, vec![1, 2, 3, 11, 12, 13]),
        (Some(2), None, vec![2, 3, 11, 12, 13]),
        (None, Some(1), vec![1, 2, 3, 13]),
        (Some(1), Some(2), vec![3, 12, 13]),
        (Some(0), Some(0), vec![]),
        (Some(9), Some(9), vec![1, 2, 3, 11, 12, 13]),
    ] {
        let mut caches = limited(players, mobs);
        for frame in 0..2 {
            assert_eq!(
                drawn(&stream, &artwork, &mut caches),
                expected,
                "{players:?} players, {mobs:?} mobs, frame {frame}"
            );
        }
    }
}

/// Mods find outlined actors only among the drawn ones, so they lift both limits.
#[test]
fn mod_outlines_lift_the_limits() {
    let mut camera = CameraSettingsAuthority::default();
    camera.set_draw_limits(render_api::DrawLimits {
        players: Some(1),
        mobs: Some(1),
        ..Default::default()
    });
    let (stream, artwork) = world(feet);
    for (outlines, expected) in [(false, vec![3, 13]), (true, vec![1, 2, 3, 11, 12, 13])] {
        camera.set_outlines_actors(outlines);
        let mut caches = Caches {
            limits: bodies::BodyLimits::of(&camera),
            ..Default::default()
        };
        assert_eq!(drawn(&stream, &artwork, &mut caches), expected);
    }
}

/// Bodies behind the camera or a wall are not drawn, so they must not hide the ones in view.
#[test]
fn unseen_bodies_take_no_place() {
    let (stream, artwork) = world(|id| match id {
        3 | 13 => [0.0, 0.0, 6.0],
        _ => feet(id),
    });
    let mut caches = limited(Some(1), Some(1));
    assert_eq!(drawn(&stream, &artwork, &mut caches), [2, 12]);
}

/// Two bodies about equally far away must not replace each other as the camera sways.
#[test]
fn a_drawn_body_keeps_its_place_until_a_newcomer_is_clearly_nearer() {
    let (stream, artwork) = world(|id| match id {
        1 => [-4.0, 0.0, -8.0],
        2 => [4.0, 0.0, -8.0],
        11 => [-4.0, 0.0, -9.0],
        12 => [4.0, 0.0, -9.0],
        _ => [0.0, 0.0, 40.0],
    });
    let mut caches = limited(Some(1), Some(1));
    for (x, expected) in [
        (-0.5, [1, 11]),
        (0.5, [1, 11]),
        (-0.5, [1, 11]),
        (3.5, [2, 12]),
        (0.5, [2, 12]),
        (-0.5, [2, 12]),
        (-3.5, [1, 11]),
    ] {
        assert_eq!(
            drawn_from(&stream, &artwork, &mut caches, x),
            expected,
            "camera at {x}"
        );
    }
    // A frame without limits forgets the places.
    caches.limits = Default::default();
    drawn(&stream, &artwork, &mut caches);
    caches.limits = limited(Some(1), Some(1)).limits;
    assert_eq!(drawn_from(&stream, &artwork, &mut caches, 0.5), [2, 12]);
}

/// Requested bodies, the local player's vehicle and its rider draw beside the counted ones.
#[test]
fn required_bodies_draw_without_taking_a_place() {
    let (mut stream, artwork) = world(feet);
    let mut caches = limited(Some(1), Some(1));
    caches.coverage = vec![1, 11];
    assert_eq!(drawn(&stream, &artwork, &mut caches), [1, 3, 11, 13]);

    let player = ActorKind::Player {
        uuid: [9; 16],
        username: "local".into(),
    };
    let local = spawn(LOCAL, player, [0.0, 0.0, -2.0]);
    submit(
        &mut stream,
        NEXT,
        WorldEvent::Actor(ActorEvent::Spawn(local)),
    );
    for (sequence, ridden, rider) in [(NEXT + 1, 11, LOCAL as i64), (NEXT + 2, LOCAL as i64, 1)] {
        let link = ActorLinkEvent {
            dimension: 0,
            ridden_unique_id: ridden,
            rider_unique_id: rider,
            link_type: ActorLinkType::Rider,
            immediate: false,
            rider_initiated: false,
        };
        submit(&mut stream, sequence, WorldEvent::ActorLink(link));
    }
    stream.advance_actor_interpolation_frame(1);
    assert_eq!(stream.authority().ridden_unique_id(LOCAL as i64), Some(11));
    assert_eq!(stream.authority().ridden_unique_id(1), Some(LOCAL as i64));
    let mut caches = limited(Some(0), Some(0));
    caches.limits.player_distance = Some(0.0);
    assert_eq!(drawn(&stream, &artwork, &mut caches), [1, 11]);
}

/// Servers hang text and effects on invisible mobs, which draw nothing to count unless they hold
/// or wear an item.
#[test]
fn bare_invisible_mobs_take_no_place() {
    const INVISIBLE: u64 = 14;
    for (network_id, expected) in [(0, vec![13, INVISIBLE]), (5, vec![INVISIBLE])] {
        let (mut stream, artwork) = world(feet);
        let mut nearest = spawn(INVISIBLE, creeper(), feet(INVISIBLE));
        nearest.held_item = protocol::NetworkItemStack {
            network_id,
            count: 1,
            ..Default::default()
        };
        nearest.metadata = Arc::from([ActorMetadata {
            key: 0,
            value: ActorMetadataValue::Flags(1 << ActorFlag::Invisible.wire_value()),
        }]);
        let event = WorldEvent::Actor(ActorEvent::Spawn(nearest));
        submit(&mut stream, NEXT, event);
        stream.advance_actor_interpolation_frame(1);
        assert!(stream.authority().actor(INVISIBLE).unwrap().is_invisible());
        let mut caches = limited(Some(0), Some(1));
        assert_eq!(
            drawn(&stream, &artwork, &mut caches),
            expected,
            "holding item {network_id}"
        );
    }
}

/// An arrow in the ground at the player's feet must not hide the creeper behind it.
#[test]
fn projectiles_and_vehicles_are_not_counted_as_mobs() {
    const THING: u64 = 14;
    for (identifier, counted) in [
        ("minecraft:arrow", false),
        ("minecraft:boat", false),
        ("minecraft:xp_orb", false),
        ("minecraft:pig", true),
        ("server:custom_boss", true),
    ] {
        let (mut stream, _) = world(feet);
        let kind = ActorKind::Entity {
            identifier: identifier.into(),
        };
        let event = WorldEvent::Actor(ActorEvent::Spawn(spawn(THING, kind, feet(THING))));
        submit(&mut stream, NEXT, event);
        let actor = stream.authority().actor(THING).unwrap();
        let count = limited(Some(0), Some(1)).limits.count(actor);
        assert_eq!(count, counted.then_some(1), "{identifier}");
    }
}

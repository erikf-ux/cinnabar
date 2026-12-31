//! Movement that stopped for good starts again by itself.
use super::*;

const FRAME: Duration = Duration::from_millis(50);

fn playing(tick: u64) -> (MovementTicker, LocalPhysicsController) {
    let position = [0.0, 2.620_01, 0.0];
    let mut physics = LocalPhysicsController::default();
    physics.reanchor_network_position(position, tick, true);
    let mut ticker = MovementTicker::default();
    ticker.reset(7, tick, position);
    ticker.set_source(MovementSource::Physics);
    (ticker, physics)
}

/// Counts `frames` frames of a stopped player.
fn wait(ticker: &mut MovementTicker, physics: &mut LocalPhysicsController, frames: u32) {
    for _ in 0..frames {
        ticker.restart_stopped(FRAME, physics);
    }
}

/// Runs one tick and returns the input that reached the transport for it.
fn step(
    ticker: &mut MovementTicker,
    physics: &mut LocalPhysicsController,
) -> Option<protocol::PlayerAuthInputTraceSample> {
    // The frame after an anchor discards its elapsed time.
    let mut frame = physics.advance(FRAME, forward_physics_input(), &VersionedFloor(1));
    if frame.samples.is_empty() {
        frame = physics.advance(FRAME, forward_physics_input(), &VersionedFloor(1));
    }
    for sample in frame.samples {
        ticker.enqueue_completed_physics(sample).ok()?;
    }
    let mut sent = None;
    let mut written = None;
    flush_player_auth_inputs(ticker, 8, Some(evidence_context()), |identity, packet| {
        sent = protocol::player_auth_input_trace_sample(&packet);
        written = Some(identity);
        Ok::<_, ()>(())
    })
    .unwrap();
    assert!(ticker.acknowledge_physics_send(written?));
    ticker.discard_tick_evidence();
    sent
}

#[test]
fn faulted_movement_resumes_where_it_stopped_on_the_same_clock() {
    let (mut ticker, mut physics) = playing(100);
    let before = step(&mut ticker, &mut physics).unwrap();
    assert_eq!(before.tick, 101);

    ticker.record_physics_fault(PhysicsAuthorityFault::InvalidCompletedSample);
    physics.deactivate();
    wait(&mut ticker, &mut physics, 19);
    assert!(!ticker.physics_is_authorized() && !physics.is_active());
    wait(&mut ticker, &mut physics, 1);
    assert!(ticker.physics_is_authorized() && physics.is_active());
    assert_eq!(physics.network_position(), Some(before.position));

    let after = step(&mut ticker, &mut physics).unwrap();
    assert_eq!(after.tick, 102);
    assert!(
        after.position[2] < before.position[2],
        "the player walks on"
    );
}

/// A server placement during the pause moves the player, but brings a clock of its own.
#[test]
fn a_teleport_during_the_pause_moves_the_player_but_not_its_clock() {
    for server_tick in [0, 5_000_000] {
        let (mut ticker, mut physics) = playing(100);
        ticker.record_physics_fault(PhysicsAuthorityFault::InvalidCompletedSample);
        physics.deactivate();
        let island = [40.0, 2.620_01, -8.0];
        ticker.snap_non_authoritative_anchor(server_tick, island);
        wait(&mut ticker, &mut physics, 20);
        assert_eq!(physics.network_position(), Some(island));
        assert_eq!(step(&mut ticker, &mut physics).unwrap().tick, 101);
    }
}

#[test]
fn a_fault_that_returns_is_retried_until_it_stops() {
    let (mut ticker, mut physics) = playing(100);
    for _ in 0..3 {
        ticker.record_physics_fault(PhysicsAuthorityFault::InvalidCompletedSample);
        physics.deactivate();
        wait(&mut ticker, &mut physics, 19);
        assert!(!physics.is_active());
        wait(&mut ticker, &mut physics, 1);
        assert!(physics.is_active());
    }
    assert_eq!(step(&mut ticker, &mut physics).unwrap().tick, 101);
}

#[test]
fn a_free_camera_an_ended_session_and_a_suspended_app_stay_as_they_are() {
    let (mut ticker, mut physics) = playing(100);
    ticker.set_source(MovementSource::FreeCamera);
    physics.deactivate();
    wait(&mut ticker, &mut physics, 400);
    assert!(!ticker.physics_is_authorized() && !physics.is_active());

    let (mut ticker, mut physics) = playing(100);
    ticker.record_physics_fault(PhysicsAuthorityFault::InvalidCompletedSample);
    physics.deactivate();
    ticker.restart_stopped(Duration::from_secs(3_600), &mut physics);
    assert!(!physics.is_active(), "one long frame is not a long wait");
    ticker.deactivate();
    wait(&mut ticker, &mut physics, 400);
    assert!(!ticker.physics_is_authorized() && !physics.is_active());
}

/// Once a receipt is missing, no later one can match, so nothing but giving up helps.
#[test]
fn a_send_the_transport_never_resolves_stops_movement_only_for_a_while() {
    let (mut ticker, mut physics) = playing(100);
    let frame = physics.advance(FRAME, forward_physics_input(), &VersionedFloor(1));
    for sample in frame.samples {
        ticker.enqueue_completed_physics(sample).unwrap();
    }
    flush_player_auth_inputs(&mut ticker, 8, Some(evidence_context()), |_, _| {
        Ok::<_, ()>(())
    })
    .unwrap();
    reconcile_candidate_physics_correction(
        &mut ticker,
        &mut physics,
        [4.0, 2.620_01, 4.0],
        101,
        true,
        PhysicsCorrectionMode::Snap,
        &VersionedFloor(1),
    )
    .unwrap();
    assert!(!ticker.can_advance_physics_frame());

    wait(&mut ticker, &mut physics, 99);
    assert!(!ticker.can_advance_physics_frame());
    wait(&mut ticker, &mut physics, 1);
    assert!(ticker.can_advance_physics_frame());
    let resumed = step(&mut ticker, &mut physics).unwrap();
    assert_eq!(resumed.tick, 102);
    assert!((resumed.position[0] - 4.0).abs() < 0.5);
}

/// Healthy play never adds up to a stop, however long single sends take.
#[test]
fn movement_that_advances_in_between_is_left_alone() {
    let (mut ticker, mut physics) = playing(100);
    for _ in 0..5 {
        ticker.set_control_fence_pending(true);
        wait(&mut ticker, &mut physics, 90);
        ticker.set_control_fence_pending(false);
        wait(&mut ticker, &mut physics, 1);
    }
    assert_eq!(ticker.reanchor_epoch(), playing(100).0.reanchor_epoch());
    assert_eq!(step(&mut ticker, &mut physics).unwrap().tick, 101);
}

/// A release that names an input whose receipt has passed would fence off every later one.
#[test]
fn a_release_behind_a_written_input_goes_out_at_once() {
    let (mut ticker, mut physics) = playing(100);
    let written = step(&mut ticker, &mut physics).unwrap().tick;
    ticker.hold_release_after_tick(written, vec![protocol::stop_sleeping_packet(1)]);
    let mut released = 0;
    ticker.send_held_release(|packets| {
        released += packets.len();
        Ok(())
    });
    assert_eq!(released, 1);
    assert!(!ticker.has_held_release());
    assert_eq!(step(&mut ticker, &mut physics).unwrap().tick, written + 1);
}

//! Restarts local movement that stopped for good.
//!
//! A fault takes movement's authority away, and a send the transport never resolves keeps every
//! later tick waiting. Neither ends by itself: the player would stay frozen, turning included,
//! until the session ends.

use super::{LocalPhysicsController, MovementSource, MovementTicker};
use std::time::Duration;

/// How long movement stays off after a fault. One that comes straight back is retried as often.
const FAULT_PAUSE: Duration = Duration::from_secs(1);
/// How long the transport may keep ticks waiting. It resolves a send within a few frames.
const TRANSPORT_PATIENCE: Duration = Duration::from_secs(5);
/// The most one frame counts, so an app that was suspended has not waited.
const FRAME_LIMIT: Duration = Duration::from_millis(100);

impl MovementTicker {
    /// Counts one frame in which the player should be able to move, and restarts movement that
    /// has been stopped for too long.
    pub fn restart_stopped(&mut self, elapsed: Duration, physics: &mut LocalPhysicsController) {
        // A free camera chosen on purpose has no fault, and neither has an ended session.
        let halted = if self.physics_is_authorized() {
            !physics.is_active()
        } else {
            self.session_active && self.pending_fault.is_some()
        };
        let waiting = self.physics_is_authorized()
            && !self.terminal_drain
            && !self.can_advance_physics_frame();
        if !halted && !waiting {
            self.stopped_for = Duration::ZERO;
            return;
        }
        self.stopped_for += elapsed.min(FRAME_LIMIT);
        let patience = if halted {
            FAULT_PAUSE
        } else {
            TRANSPORT_PATIENCE
        };
        if self.stopped_for < patience {
            return;
        }
        self.stopped_for = Duration::ZERO;
        if halted {
            self.resume_prediction(physics);
        } else {
            tracing::warn!(
                pending_sends = self.queues.pending_sends.len(),
                unsent = self.queues.outbox.len(),
                control_fence = self.pending_control_fence,
                "movement stopped waiting for sends the transport never resolved"
            );
            self.abandon_pending_sends();
        }
    }

    /// Resumes where the last tick, or a later server placement, left the player. A placement
    /// without authority brings the server's own tick, so the input clock comes from the fault.
    fn resume_prediction(&mut self, physics: &mut LocalPhysicsController) {
        let position = self.previous_position;
        if !position.into_iter().all(f32::is_finite) {
            return;
        }
        let fault = self.pending_fault.take();
        if let Some(record) = &fault {
            self.next_tick = record.next_tick;
        }
        self.set_source(MovementSource::Physics);
        physics.reanchor_network_position_before_advance(position, self.completed_tick(), false);
        tracing::warn!(
            fault = ?fault.map(|record| record.fault),
            tick = self.completed_tick(),
            ?position,
            "restarted local movement"
        );
    }
}

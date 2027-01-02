//! Leaves remote bodies out of crowded frames, as the local draw limits ask.
use super::*;

/// Blocks by which a newcomer must be nearer than a body drawn last frame to take its place, so
/// two bodies about equally far away do not replace each other every frame.
const PLACE_MARGIN_BLOCKS: f32 = 2.0;

/// The local limits on drawn bodies. The default draws every body.
#[derive(Clone, Copy, Debug, Default)]
pub(in super::super) struct BodyLimits {
    /// Other players drawn, nearest first.
    pub players: Option<u16>,
    /// Animals and monsters drawn, nearest first. Vehicles, projectiles and orbs are not counted.
    pub mobs: Option<u16>,
    /// How far away other players are drawn, where that is nearer than usual.
    pub player_distance: Option<f32>,
}

impl BodyLimits {
    /// The player's limits, or none while a mod may outline actors, which only works on drawn ones.
    pub fn of(settings: &CameraSettingsAuthority) -> Self {
        if settings.outlines_actors() {
            return Self::default();
        }
        let usual = render_model::MAX_ACTOR_RENDER_DISTANCE_BLOCKS;
        let distance = settings.player_distance(usual);
        let limits = settings.draw_limits();
        Self {
            players: limits.players,
            mobs: limits.mobs,
            player_distance: (distance < usual).then_some(distance),
        }
    }

    /// How many of this actor's kind may draw; none for kinds that are not counted.
    pub fn count(&self, actor: &client_world::ActorSnapshot) -> Option<u16> {
        if is_player(actor) {
            self.players
        } else {
            self.mobs.filter(|_| actor.is_mob())
        }
    }
}

/// The bodies that took a counted place, kept between frames. Empty while nothing is counted.
#[derive(Default)]
pub(super) struct CrowdPlaces {
    /// Last frame's bodies, sorted.
    previous: Vec<actor_animation::ActorLifetimeId>,
    current: Vec<actor_animation::ActorLifetimeId>,
}

/// What the limits decide for one body.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Place {
    /// Draws without counting.
    Free,
    /// Takes one of the counted places if it turns out to be visible.
    Counted {
        player: bool,
    },
    LeftOut,
}

/// One frame's use of the limits. Only bodies that may be visible take a place, so a crowd behind
/// the camera or a wall never hides the actors in view.
pub(super) struct Crowd<'a> {
    limits: BodyLimits,
    places: &'a mut CrowdPlaces,
    local_unique_id: i64,
    local_vehicle: Option<i64>,
    players: usize,
    mobs: usize,
}

impl<'a> Crowd<'a> {
    /// Starts a frame, remembering which bodies the last one drew.
    pub fn new(
        limits: BodyLimits,
        places: &'a mut CrowdPlaces,
        world: &client_world::WorldAuthority,
    ) -> Self {
        std::mem::swap(&mut places.previous, &mut places.current);
        places.current.clear();
        if limits.players.is_none() && limits.mobs.is_none() {
            places.previous.clear();
        }
        places.previous.sort_unstable();
        let local_unique_id = world.local_player_unique_id();
        Self {
            limits,
            places,
            local_unique_id,
            local_vehicle: world.ridden_unique_id(local_unique_id),
            players: 0,
            mobs: 0,
        }
    }

    /// An [`admission_order`] in which counted newcomers stand back behind the bodies drawn last
    /// frame.
    pub fn order(
        &self,
        actor: &client_world::ActorSnapshot,
        lifetime: actor_animation::ActorLifetimeId,
        (remote, distance, runtime_id): (bool, u32, u64),
    ) -> (bool, u32, u64) {
        if self.limits.count(actor).is_none()
            || self.places.previous.binary_search(&lifetime).is_ok()
        {
            return (remote, distance, runtime_id);
        }
        let blocks = f32::from_bits(distance).sqrt() + PLACE_MARGIN_BLOCKS;
        (remote, (blocks * blocks).to_bits(), runtime_id)
    }

    /// Decides for the next body in order. `required` bodies always draw, as do the local player,
    /// its vehicle and its riders. Invisible actors that wear and hold nothing do not count.
    pub fn place(
        &self,
        stream: &WorldStream,
        actor: &client_world::ActorSnapshot,
        required: bool,
        partial_tick: f32,
        view: Option<ActorCullView>,
    ) -> Place {
        let player = is_player(actor);
        let count = self.limits.count(actor);
        let distance = self.limits.player_distance.filter(|_| player);
        if (count.is_none() && distance.is_none())
            || required
            || actor.unique_id == self.local_unique_id
            || self.local_vehicle == Some(actor.unique_id)
            || stream.authority().ridden_unique_id(actor.unique_id) == Some(self.local_unique_id)
        {
            return Place::Free;
        }
        // The same point `ActorCullView::contains_distance` and the animation view measure to.
        if let (Some(limit), Some(view), Some(feet)) = (
            distance,
            view,
            actor.interpolated_position(partial_tick.clamp(0.0, 1.0)),
        ) && (Vec3::from_array(feet.into_inner()) + Vec3::Y)
            .distance_squared(view.camera_position)
            > limit * limit
        {
            return Place::LeftOut;
        }
        let Some(count) = count else {
            return Place::Free;
        };
        if actor.is_invisible() && !has_items(stream, actor.runtime_id) {
            return Place::Free;
        }
        let taken = if player { self.players } else { self.mobs };
        if taken < usize::from(count) {
            Place::Counted { player }
        } else {
            Place::LeftOut
        }
    }

    /// Records that the body given `place` may be visible.
    pub fn take(&mut self, place: Place, lifetime: actor_animation::ActorLifetimeId) {
        if let Place::Counted { player } = place {
            if player {
                self.players += 1;
            } else {
                self.mobs += 1;
            }
            self.places.current.push(lifetime);
        }
    }
}

fn is_player(actor: &client_world::ActorSnapshot) -> bool {
    matches!(actor.kind, protocol::ActorKind::Player { .. })
}

/// Whether an actor wears or holds anything, which draws even on an invisible one.
fn has_items(stream: &WorldStream, runtime_id: u64) -> bool {
    use protocol::ActorHandedness::{Left, Right};
    let world = stream.authority();
    [Right, Left].into_iter().any(|hand| {
        world
            .actor_equipment_in_hand(runtime_id, hand)
            .is_some_and(|held| !held.item.identity.is_empty())
    }) || world.actor_armor(runtime_id).is_some_and(|armor| {
        armor
            .pieces()
            .iter()
            .any(|piece| !piece.item.identity.is_empty())
    })
}

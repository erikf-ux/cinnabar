//! Particles of blocks being mined and broken.

use super::super::tiles::BlockTile;
use super::*;
use particles::{block_break_request, block_crack_request, face_toward};

const MAX_CRACKING_BLOCKS: usize = 8;

/// Emits destruction particles using an already-resolved block tile.
fn spawn_block_break(system: &mut ParticleSystem, block: [i32; 3], found: BlockTile) {
    system.spawn_terrain(&block_break_request(
        BLOCK_BREAK_EFFECT,
        block,
        found.tile,
        found.tint,
    ));
}

/// Records a break echo only after its texture has been resolved for rendering.
///
/// A local break can be predicted before the server's `LevelEventPacket` arrives. If its
/// texture is unavailable, the local particle spawn is skipped and the packet must remain
/// eligible to provide the authoritative effect.
pub(super) fn route_block_break(
    system: &mut ParticleSystem,
    routing: &Routing<'_, '_>,
    echoes: &mut client_audio::audio::EchoLedger,
    origin: client_audio::audio::EchoOrigin,
    runtime_id: i32,
    block: [i32; 3],
    now: f64,
) {
    let found = block_tile(
        system,
        routing.stream,
        routing.mode,
        runtime_id as u32,
        block,
    );
    if !admit_break_echo(echoes, origin, block, now, found.is_some()) {
        return;
    }
    // The echo is recorded even when nothing is drawn, so turning the particles back on cannot
    // show the server's copy of a break the player already made.
    if !routing.break_particles {
        return;
    }
    spawn_block_break(
        system,
        block,
        found.expect("renderable break echo has a resolved block tile"),
    );
}

/// Pairs only destruction effects that have a renderable texture with their server echo.
pub(super) fn admit_break_echo(
    echoes: &mut client_audio::audio::EchoLedger,
    origin: client_audio::audio::EchoOrigin,
    block: [i32; 3],
    now: f64,
    renderable: bool,
) -> bool {
    renderable
        && echoes.admit(
            origin,
            "break",
            client_audio::audio::EchoSubject::Cell(block),
            client_audio::audio::BLOCK_ECHO_SECONDS,
            now,
        )
}

/// Emits a local mining crack using the block currently in the world.
fn spawn_crack(system: &mut ParticleSystem, routing: &Routing<'_, '_>, block: [i32; 3], face: u8) {
    let Some(runtime_id) = routing.world.block_runtime_id(block) else {
        return;
    };
    spawn_block_crack(system, routing, block, runtime_id, face);
}

/// Emits a crack for the supplied block identity, even if the world cell has since changed.
pub(super) fn spawn_block_crack(
    system: &mut ParticleSystem,
    routing: &Routing<'_, '_>,
    block: [i32; 3],
    runtime_id: u32,
    face: u8,
) {
    if !routing.break_particles {
        return;
    }
    if let Some(found) = block_tile(system, routing.stream, routing.mode, runtime_id, block) {
        system.spawn_terrain(&block_crack_request(
            BLOCK_BREAK_EFFECT,
            block,
            face,
            found.tile,
            found.tint,
        ));
    }
}

/// Hit pieces on the local player's target and on the nearest server-reported cracks.
pub(super) fn spawn_mining_cracks(
    system: &mut ParticleSystem,
    routing: &Routing<'_, '_>,
    local_target: Option<([i32; 3], u8)>,
    camera: [f32; 3],
) {
    if !routing.break_particles {
        return;
    }
    if let Some((block, face)) = local_target {
        spawn_crack(system, routing, block, face);
    }
    let snapshot = routing.stream.block_crack_snapshot();
    let mut blocks: Vec<[i32; 3]> = snapshot
        .entries
        .iter()
        .map(|crack| crack.position)
        .filter(|block| local_target.is_none_or(|(local, _)| local != *block))
        .collect();
    let distance = |block: &[i32; 3]| -> f32 {
        (0..3)
            .map(|i| (block[i] as f32 + 0.5 - camera[i]).powi(2))
            .sum()
    };
    blocks.sort_by(|a, b| distance(a).total_cmp(&distance(b)));
    for block in blocks.into_iter().take(MAX_CRACKING_BLOCKS) {
        spawn_crack(system, routing, block, face_toward(block, camera));
    }
}

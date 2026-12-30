use bevy::prelude::*;
use client_state::ClientFrameSet;
use render_scene::WorldFullbright;
use session_world::{ClientWorld, FatalError};

pub(super) fn configure(app: &mut App) {
    app.init_resource::<ModGamma>();
    app.add_systems(
        Update,
        publish
            .after(ClientFrameSet::NetworkSend)
            .before(ClientFrameSet::UiPreparation),
    );
}

/// The highest brightness the loaded mods set, in percent; none keeps the player's setting.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct ModGamma(pub(crate) Option<f32>);

fn publish(
    runtime: Option<Res<super::ModRuntime>>,
    world: Option<Res<ClientWorld>>,
    fatal_error: Option<Res<FatalError>>,
    mut lighting: ResMut<WorldFullbright>,
    mut gamma: ResMut<ModGamma>,
) {
    let playing = world
        .as_deref()
        .is_some_and(|world| world.session.is_some())
        && fatal_error.as_deref().is_none_or(|fatal| fatal.0.is_none());
    let hosts = runtime
        .as_deref()
        .filter(|runtime| playing && !runtime.suspended)
        .map(|runtime| &runtime.hosts);
    let hosts = || {
        hosts
            .into_iter()
            .flat_map(|hosts| (0..hosts.host_count()).map(|index| hosts.host(index)))
    };
    lighting.set_if_neq(WorldFullbright(hosts().any(mod_host::ModHost::fullbright)));
    gamma.set_if_neq(ModGamma(
        hosts()
            .filter_map(mod_host::ModHost::gamma)
            .reduce(f32::max),
    ));
}

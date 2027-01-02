use super::*;
use crate::ModGrants;
use wit::Host as _;

fn state(performance: bool) -> State {
    State::new(
        ModGrants {
            performance,
            ..Default::default()
        },
        String::new(),
        Default::default(),
    )
}

fn options() -> Options {
    Options {
        omit: Omissions::CLOUDS,
        keep: Helpers::OCCLUSION_CULLING,
        render_distance: Some(8),
        resolution: None,
        entity_distance: None,
        players: Some(0),
        player_distance: None,
        mobs: None,
        dropped_items: None,
        block_entity_distance: None,
        name_tag_distance: None,
        particle_share: None,
        particles: None,
        particle_distance: None,
        background_frame_rate: None,
    }
}

/// Options publish on commit, a failed callback keeps the last ones and none ends them.
#[test]
fn options_commit_with_their_callback() {
    let mut state = state(true);
    state.performance.begin_callback();
    state.set_options(Some(options())).unwrap().unwrap();
    assert!(state.performance.committed.is_none());
    state.performance.commit();
    assert_eq!(
        state.performance.committed.as_ref().unwrap().players,
        Some(0)
    );
    state.performance.begin_callback();
    state.set_options(None).unwrap().unwrap();
    state.performance.begin_callback();
    state.performance.commit();
    assert!(state.performance.committed.is_some());
    state.set_options(None).unwrap().unwrap();
    state.performance.commit();
    assert!(state.performance.committed.is_none());
}

/// The grant, the bounds and the budget are checked before anything is staged.
#[test]
fn options_require_the_grant_and_values_within_bounds() {
    assert!(state(false).set_options(None).unwrap().is_err());
    let mut state = state(true);
    for wrong in [
        Options {
            render_distance: Some(4),
            ..options()
        },
        Options {
            particle_share: Some(101),
            ..options()
        },
        Options {
            background_frame_rate: Some(19),
            ..options()
        },
    ] {
        assert!(state.set_options(Some(wrong)).unwrap().is_err());
    }
    assert!(state.performance.pending.is_none());
    for _ in 3..mod_api::MAX_IMPORT_WRITES {
        state.set_options(None).unwrap().unwrap();
    }
    assert!(state.set_options(None).is_err());
}

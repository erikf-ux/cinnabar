use super::*;
use crate::test_support::{bundle_session, inventory_session};
use player_state::PlayerState;

const BUNDLE: InventoryTarget = InventoryTarget::Player(0);
const FREE: InventoryTarget = InventoryTarget::Player(5);

/// A mod's press moves a bundle as an ordinary item: a sort must not fill or empty it.
#[test]
fn a_mod_press_never_touches_a_bundles_contents() {
    let mut player = PlayerState::new(1);
    let mut ui = bundle_session(&mut player, &[3]);
    ui.mod_press_slot(&mut player, BUNDLE, ModSlotPress::Primary)
        .unwrap();
    let ledger = player.inventory.ledger();
    assert_eq!(ledger.cursor_stack().unwrap().count, 1);
    assert!(ledger.target_stack(BUNDLE).is_none());
    ui.mod_press_slot(&mut player, FREE, ModSlotPress::Primary)
        .unwrap();
    // Half of a single bundle is the bundle, not an item out of it.
    ui.mod_press_slot(&mut player, FREE, ModSlotPress::Secondary)
        .unwrap();
    let ledger = player.inventory.ledger();
    assert!(ledger.cursor_stack().is_some() && ledger.target_stack(FREE).is_none());
}

/// Nothing is pressed in a closed screen, in slots the screen lacks, or on nothing.
#[test]
fn a_mod_press_needs_an_open_screen_with_that_slot() {
    let mut player = PlayerState::new(1);
    let mut ui = inventory_session(&mut player);
    assert!(
        ui.mod_press_slot(&mut player, BUNDLE, ModSlotPress::Primary)
            .is_err()
    );
    let mut ui = bundle_session(&mut player, &[]);
    for target in [
        InventoryTarget::Storage(0),
        InventoryTarget::Offhand,
        InventoryTarget::Craft(28),
    ] {
        assert!(
            ui.mod_press_slot(&mut player, target, ModSlotPress::Primary)
                .is_err()
        );
    }
    assert_eq!(
        ui.mod_press_slot(&mut player, FREE, ModSlotPress::Secondary),
        Err(InventoryGestureError::EmptyGesture)
    );
}

/// While the player spreads a stack by dragging, the inventory is theirs.
#[test]
fn a_mod_press_waits_for_the_players_own_drag() {
    use crate::ui_runtime::inventory_drag::PointerFrame;
    let mut player = PlayerState::new(1);
    let mut ui = bundle_session(&mut player, &[]);
    let press = PointerFrame {
        primary_pressed: true,
        primary_released: false,
        secondary_pressed: false,
        secondary_released: false,
        shift: false,
        quick_move: false,
        holding: true,
        hit: Some(InventoryCellHit::Player(9)),
        hit_stack: None,
        now_millis: 0,
    };
    ui.screen_state_mut().pointer.step(press);
    assert!(
        ui.mod_press_slot(&mut player, BUNDLE, ModSlotPress::Primary)
            .is_err()
    );
    ui.screen_state_mut().pointer.reset();
    ui.mod_press_slot(&mut player, BUNDLE, ModSlotPress::Primary)
        .unwrap();
}

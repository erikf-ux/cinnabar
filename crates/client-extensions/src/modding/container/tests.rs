use super::*;
use client_ui::test_support::inventory_session;
use protocol::{ContainerIdentity, InventoryContentEvent, InventoryEvent, ItemRegistryEvent};
use sha2::{Digest, Sha256};

fn stack(identifier: &str, count: u16, damage: Option<u32>) -> NetworkItemStack {
    let registry = protocol::vanilla_item_registry();
    let entry = registry
        .iter()
        .find(|entry| entry.identifier.as_ref() == identifier)
        .unwrap();
    let mut stack = NetworkItemStack {
        network_id: entry.network_id,
        count,
        ..NetworkItemStack::empty()
    };
    if let Some(damage) = damage {
        let mut extra = vec![0xff, 0xff, 1, 10, 0, 0, 3, 6, 0];
        extra.extend_from_slice(b"Damage");
        extra.extend_from_slice(&damage.to_le_bytes());
        // End of the compound, then two empty restriction lists.
        extra.extend([0; 9]);
        stack.nbt_digest = Sha256::digest(&extra).into();
        stack.extra_data = extra.into();
    }
    stack
}

/// Stacks share a number exactly when they merge, and closing the screen ends the read.
#[test]
fn a_snapshot_numbers_items_by_what_merges_and_ends_with_the_screen() {
    let mut player = player_state::PlayerState::new(1);
    let mut ui = inventory_session(&mut player);
    let ledger = player.inventory.ledger_mut();
    ledger.apply_registry(&ItemRegistryEvent {
        entries: protocol::vanilla_item_registry().into(),
    });
    let mut kinds = ItemKinds::default();
    assert_eq!(snapshot(&mut kinds, &player, &ui), None);
    ui.toggle_inventory(&mut player, None);
    let unknown = snapshot(&mut kinds, &player, &ui).unwrap();
    assert_eq!(unknown.cells.len(), PLAYER_INVENTORY_SLOT_COUNT);
    assert!(unknown.cells.iter().all(|cell| !cell.known));

    let mut slots = vec![NetworkItemStack::empty(); PLAYER_INVENTORY_SLOT_COUNT];
    slots[0] = stack("minecraft:stone", 5, None);
    slots[9] = stack("minecraft:stone", 64, None);
    slots[10] = stack("minecraft:diamond_sword", 1, None);
    slots[11] = stack("minecraft:diamond_sword", 1, Some(7));
    slots[12] = stack("minecraft:diamond_sword", 1, Some(7));
    slots[13] = NetworkItemStack {
        network_id: i32::MAX,
        count: 1,
        ..NetworkItemStack::empty()
    };
    player
        .inventory
        .ledger_mut()
        .apply(&InventoryEvent::Content(InventoryContentEvent {
            container: ContainerIdentity::window(0),
            slots: slots.into(),
            storage_item: NetworkItemStack::empty(),
        }));
    let screen = snapshot(&mut kinds, &player, &ui).unwrap();
    let kind = |slot: usize| screen.cells[slot].stack.as_ref().unwrap().kind;
    assert_eq!(kind(0), kind(9));
    assert_ne!(kind(10), kind(11));
    assert_eq!(kind(11), kind(12));
    assert_eq!(screen.cells[0].stack.as_ref().unwrap().max_count, Some(64));
    assert_eq!(screen.cells[10].stack.as_ref().unwrap().max_count, Some(1));
    assert!(screen.cells[1].known && screen.cells[1].stack.is_none());
    // An item the session never described is there, but not readable.
    assert!(!screen.cells[13].known && screen.cells[13].stack.is_none());
    assert_eq!(screen, snapshot(&mut kinds, &player, &ui).unwrap());
    ui.close_inventory(&mut player);
    assert_eq!(snapshot(&mut kinds, &player, &ui), None);
}

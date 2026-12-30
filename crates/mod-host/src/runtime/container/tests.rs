use super::*;
use crate::{InventoryRequest, ModGrants};
use wit::Host;

fn state(inventory: bool) -> State {
    let grants = ModGrants {
        inventory,
        ..ModGrants::default()
    };
    State::new(grants, String::new(), super::super::Declared::default())
}

fn screen() -> Arc<ContainerSnapshot> {
    let stack = ContainerStack {
        identifier: "minecraft:stone".into(),
        aux: 0,
        count: 5,
        max_count: Some(64),
        kind: 3,
    };
    Arc::new(ContainerSnapshot {
        cells: vec![
            ContainerCell {
                slot: ContainerSlot::Player(0),
                known: true,
                stack: Some(stack),
            },
            ContainerCell {
                slot: ContainerSlot::Storage(1),
                known: false,
                stack: None,
            },
        ],
        held: None,
        settled: true,
    })
}

/// Reads and presses need the grant, an open screen and a slot that screen shows.
#[test]
fn slots_are_readable_and_pressable_only_in_an_open_granted_screen() {
    let mut denied = state(false);
    denied.events.container.screen = Some(screen());
    assert!(denied.read_container().unwrap().is_err());
    let slot = wit::ContainerSlot::Player(0);
    assert!(
        Host::press_slot(&mut denied, slot, wit::SlotPress::Primary)
            .unwrap()
            .is_err()
    );

    let mut granted = state(true);
    assert!(granted.read_container().unwrap().unwrap().is_none());
    assert!(granted.read_container_pointer().unwrap().unwrap().is_none());
    assert!(
        Host::press_slot(&mut granted, slot, wit::SlotPress::Primary)
            .unwrap()
            .is_err()
    );

    granted.events.container.screen = Some(screen());
    granted.events.container.pointer = Some(ContainerPointer {
        slot: Some(ContainerSlot::Storage(1)),
        wheel: -1.0,
        ..ContainerPointer::default()
    });
    let read = granted.read_container().unwrap().unwrap().unwrap();
    assert_eq!(read.cells.len(), 2);
    assert_eq!(read.cells[0].stack.as_ref().unwrap().kind, 3);
    assert!(!read.cells[1].known);
    let pointer = granted.read_container_pointer().unwrap().unwrap().unwrap();
    assert!(matches!(pointer.slot, Some(wit::ContainerSlot::Storage(1))));
    let absent = wit::ContainerSlot::Storage(2);
    assert!(
        Host::press_slot(&mut granted, absent, wit::SlotPress::Primary)
            .unwrap()
            .is_err()
    );
    Host::press_slot(&mut granted, slot, wit::SlotPress::QuickMove)
        .unwrap()
        .unwrap();
    granted.inventory.commit();
    assert_eq!(
        granted.inventory.committed(),
        [InventoryRequest::PressSlot {
            slot: ContainerSlot::Player(0),
            press: SlotPress::QuickMove
        }]
    );
}

/// A closed screen also withdraws the pointer.
#[test]
fn a_cleared_screen_reads_as_none() {
    let mut state = state(true);
    state.events.container.imported = true;
    state.events.container.screen = Some(screen());
    state.events.container.pointer = Some(ContainerPointer::default());
    state.events.container.clear();
    assert!(state.read_container().unwrap().unwrap().is_none());
    assert!(state.read_container_pointer().unwrap().unwrap().is_none());
    assert!(state.events.container.imported);
}

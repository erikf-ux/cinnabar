//! Clicks with a held stack onto a matching one: what fits merges and a full stack trades places,
//! as vanilla's place-all does. The hotbar keys share the rule.

use super::*;

/// The counts in the clicked cell and the cursor, zero when empty.
fn counts(cell: Option<&NetworkItemStack>, cursor: Option<&NetworkItemStack>) -> (u16, u16) {
    let count = |stack: Option<&NetworkItemStack>| stack.map_or(0, |stack| stack.count);
    (count(cell), count(cursor))
}

/// Accepts `request`, restating hotbar slot 0 and the cursor as `(count, stack id)`.
fn accepted_cells(request: i32, slot: (u8, i32), cursor: (u8, i32)) -> InventoryEvent {
    let InventoryEvent::Response(mut answer) = accepted_response(request) else {
        unreachable!("a response fixture");
    };
    let cells = Arc::make_mut(&mut Arc::make_mut(&mut answer.responses)[0].containers);
    for (cell, (count, id)) in cells.iter_mut().zip([slot, cursor]) {
        let restated = &mut Arc::make_mut(&mut cell.slots)[0];
        (restated.count, restated.item_stack_id) = (count, id);
    }
    InventoryEvent::Response(answer)
}

#[test]
fn clicking_a_full_matching_stack_trades_it_for_the_held_one() {
    for held in [1, 20, 64] {
        let (target, cursor) = (stack(6, 60, 64), stack(6, 33, held));
        for accepted in [false, true] {
            let mut ledger = player_ledger(Some(apple_registry()), target.clone(), cursor.clone());
            let request = ledger.begin_click(0).unwrap();
            assert!(matches!(
                ledger.newest_action(),
                Some(StackRequestAction::Swap { source, destination })
                    if source.stack_network_id == 33 && destination.stack_network_id == 60
            ));
            assert_eq!(
                counts(ledger.displayed_stack(0), ledger.cursor_stack()),
                (held, 64)
            );
            assert!(ledger.mark_transport_enqueued(10));
            if accepted {
                ledger.apply(&accepted_cells(request, (held as u8, 33), (64, 60)));
                assert_eq!(ledger.displayed_stack(0), Some(&cursor));
                assert_eq!(ledger.cursor_stack(), Some(&target));
            } else {
                ledger.apply(&response(request, StackResponseStatus::Rejected));
                assert_eq!(ledger.displayed_stack(0), Some(&target));
                assert_eq!(ledger.cursor_stack(), Some(&cursor));
            }
            assert_eq!(ledger.pending_request_id(), None);
        }
    }
}

#[test]
fn clicking_a_chest_stack_again_after_topping_it_up_takes_it() {
    let mut ledger = storage_ledger(27);
    for expected in [(64, 29), (29, 64), (64, 29)] {
        ledger.begin_storage_click(2).unwrap();
        assert_eq!(
            counts(ledger.storage_stack(2), ledger.cursor_stack()),
            expected
        );
    }
}

/// A server may answer a split with one ID for both halves. They are still the same item in two
/// cells, and each request names the cells.
#[test]
fn halves_that_share_a_server_id_merge_again() {
    let split = || {
        let mut ledger = player_ledger(
            Some(apple_registry()),
            stack(6, 60, 32),
            NetworkItemStack::default(),
        );
        let request = ledger.begin_take_count(0, 16).unwrap();
        assert!(ledger.mark_transport_enqueued(10));
        ledger.apply(&accepted_cells(request, (16, 77), (16, 77)));
        assert_eq!(ledger.displayed_stack(0), Some(&stack(6, 77, 16)));
        assert_eq!(ledger.cursor_stack(), Some(&stack(6, 77, 16)));
        ledger
    };

    let mut click = split();
    let request = click.begin_click(0).unwrap();
    assert_eq!(
        counts(click.displayed_stack(0), click.cursor_stack()),
        (32, 0)
    );
    assert!(click.mark_transport_enqueued(20));
    click.apply(&accepted_cells(request, (32, 77), (0, 0)));
    assert_eq!(click.displayed_stack(0), Some(&stack(6, 77, 32)));
    assert!(click.cursor_stack().is_none());

    let mut one = split();
    one.begin_place_count(0, 1).unwrap();
    assert_eq!(counts(one.displayed_stack(0), one.cursor_stack()), (17, 15));

    let mut gather = split();
    gather.begin_gather().unwrap();
    assert_eq!(
        counts(gather.displayed_stack(0), gather.cursor_stack()),
        (0, 32)
    );
}

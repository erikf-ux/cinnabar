use super::*;
use crate::{
    job::main_inventory,
    model::Press,
    testing::{ByName, Random, contents, empty, stack},
};

/// Clicks until `target` is reached; panics when that takes unreasonably long.
fn run(view: &mut View, target: impl Fn(&View) -> Target) -> usize {
    let before = contents(view);
    for clicks in 0..400 {
        let goal = target(view);
        let Some(slot) = next_click(view, &goal).expect("a click helps") else {
            assert!(view.held.is_none());
            for (slot, want) in &goal {
                let content = view.stack(*slot).map(|stack| (stack.kind, stack.count));
                assert_eq!(content, *want, "{slot:?}");
            }
            assert_eq!(contents(view), before);
            return clicks;
        };
        view.press(slot, Press::Primary);
        assert_eq!(contents(view), before);
    }
    panic!("no end in sight: {view:?}");
}

#[test]
fn sorting_fills_stacks_up_and_leaves_the_hotbar_alone() {
    let mut view = empty(0);
    view.slots
        .insert(Slot::Player(0), Some(stack("dirt", 1, 5, 64)));
    view.slots
        .insert(Slot::Player(12), Some(stack("stone", 2, 40, 64)));
    view.slots
        .insert(Slot::Player(20), Some(stack("dirt", 1, 60, 64)));
    view.slots
        .insert(Slot::Player(35), Some(stack("stone", 2, 40, 64)));
    run(&mut view, |view| sorted(view, &main_inventory(), &ByName));
    assert_eq!(view.stack(Slot::Player(0)).unwrap().count, 5);
    assert_eq!(view.stack(Slot::Player(9)), Some(&stack("dirt", 1, 60, 64)));
    assert_eq!(
        view.stack(Slot::Player(10)),
        Some(&stack("stone", 2, 64, 64))
    );
    assert_eq!(
        view.stack(Slot::Player(11)),
        Some(&stack("stone", 2, 16, 64))
    );
}

/// Any inventory, even a full one, gets sorted without losing or inventing an item.
#[test]
fn random_inventories_and_chests_always_end_sorted() {
    let mut random = Random(0x9e37_79b9_7f4a_7c15);
    let mut most = 0;
    for round in 0..3000 {
        let mut view = empty(54);
        random.scatter(&mut view, [30, 70, 100][round % 3]);
        let area = if round % 2 == 0 {
            main_inventory()
        } else {
            crate::job::storage(&view)
        };
        let slots = area.len();
        let clicks = run(&mut view, |view| sorted(view, &area, &ByName));
        most = most.max(clicks * 100 / slots);
        assert_eq!(run(&mut view, |view| sorted(view, &area, &ByName)), 0);
    }
    // About two clicks a slot at worst keeps sorting quick.
    assert!(most <= 250, "{most} clicks per 100 slots");
}

/// A layout saved from one inventory is rebuilt from any mess of the same items.
#[test]
fn random_presets_put_every_saved_item_back() {
    let mut random = Random(77);
    for round in 0..3000 {
        let mut saved = empty(0);
        random.scatter(&mut saved, 60);
        let layout = Preset::of("x".into(), &saved);
        let mut view = empty(0);
        random.scatter(&mut view, [40, 100][round % 2]);
        run(&mut view, |view| preset(view, &layout, &ByName));
        for index in 0..crate::model::PLAYER_SLOTS {
            let Some(key) = layout.item(index) else {
                continue;
            };
            let slot = Slot::Player(index);
            if view.stack(slot).is_some_and(|stack| stack.key == *key) {
                continue;
            }
            // Only items the inventory lacks may be missing: none lies in an unplanned slot.
            let spare = view.slots.iter().any(|(other, stack)| {
                let Slot::Player(other) = other else {
                    return false;
                };
                stack.as_ref().is_some_and(|stack| stack.key == *key)
                    && layout.item(*other) != Some(key)
            });
            assert!(!spare, "{key:?} belongs in {slot:?}");
        }
    }
}

#[test]
fn a_preset_takes_better_gear_of_the_same_sort_and_keeps_free_hotbar_slots_free() {
    let mut saved = empty(0);
    saved
        .slots
        .insert(Slot::Player(0), Some(stack("iron_sword", 1, 1, 1)));
    saved
        .slots
        .insert(Slot::Player(1), Some(stack("bread", 2, 10, 64)));
    let layout = Preset::of("x".into(), &saved);
    let mut view = empty(0);
    view.slots
        .insert(Slot::Player(30), Some(stack("diamond_sword", 4, 1, 1)));
    view.slots
        .insert(Slot::Player(31), Some(stack("stone_sword", 5, 1, 1)));
    view.slots
        .insert(Slot::Player(5), Some(stack("bread", 2, 3, 64)));
    view.slots
        .insert(Slot::Player(7), Some(stack("stone", 6, 64, 64)));
    run(&mut view, |view| preset(view, &layout, &ByName));
    let name = |slot| {
        view.stack(Slot::Player(slot))
            .map(|stack| stack.key.identifier.as_str())
    };
    assert_eq!(name(0), Some("minecraft:diamond_sword"));
    assert_eq!(name(1), Some("minecraft:bread"));
    assert_eq!(name(9), Some("minecraft:stone"));
    assert_eq!(name(10), Some("minecraft:stone_sword"));
    assert!((2..9).all(|slot| name(slot).is_none()));
}

/// An item whose stack size the game has not settled stays where it is.
#[test]
fn unknown_stack_sizes_and_slots_are_never_touched() {
    let mut view = empty(0);
    let odd = Stack {
        max: None,
        ..stack("odd", 9, 3, 1)
    };
    view.slots.insert(Slot::Player(9), Some(odd.clone()));
    view.slots.remove(&Slot::Player(10));
    view.slots
        .insert(Slot::Player(30), Some(stack("dirt", 1, 1, 64)));
    run(&mut view, |view| sorted(view, &main_inventory(), &ByName));
    assert_eq!(view.stack(Slot::Player(9)), Some(&odd));
    assert_eq!(view.stack(Slot::Player(11)).unwrap().kind, 1);
}

#[test]
fn gear_is_compared_by_its_sort_and_material() {
    assert_eq!(gear("minecraft:netherite_axe"), Some(("axe", 8)));
    assert_eq!(gear("minecraft:iron_pickaxe"), Some(("pickaxe", 6)));
    assert_eq!(gear("minecraft:diamond_block"), None);
    assert_eq!(gear("minecraft:stone"), None);
}

//! Which stack belongs where, and the next click that brings the screen closer to it. Both are
//! worked out from the screen as it is, so a change in between is simply taken in.

use crate::model::{Key, Slot, Stack, View};
use crate::presets::Preset;
use std::{cmp::Reverse, collections::BTreeMap};

/// The content one slot should end up with.
type Want = Option<(u32, u16)>;
pub type Target = BTreeMap<Slot, Want>;

/// How sorted stacks follow each other.
pub trait Order {
    /// Stacks go from the smallest rank to the largest.
    fn rank(&self, key: &Key, total: u32) -> (u32, String);
}

/// One item's stacks once they are filled up.
struct Pile {
    key: Key,
    kind: u32,
    /// Full stacks first, then the rest.
    counts: Vec<u16>,
    rank: (u32, String),
}

/// The slots of `area` the helper may touch: known, and with an item whose stack size is known.
fn movable(view: &View, area: &[Slot]) -> Vec<Slot> {
    area.iter()
        .copied()
        .filter(|slot| match view.slots.get(slot) {
            Some(Some(stack)) => stack.max.is_some_and(|max| stack.count <= max),
            Some(None) => true,
            None => false,
        })
        .collect()
}

/// Everything in `slots` and in the hand, filled up into full stacks, in sorted order.
fn piles(view: &View, slots: &[Slot], order: &dyn Order) -> Vec<Pile> {
    let mut totals: BTreeMap<u32, (&Stack, u32)> = BTreeMap::new();
    let stacks = slots
        .iter()
        .filter_map(|slot| view.stack(*slot))
        .chain(&view.held);
    for stack in stacks {
        totals.entry(stack.kind).or_insert((stack, 0)).1 += u32::from(stack.count);
    }
    let mut piles: Vec<Pile> = totals
        .into_iter()
        .map(|(kind, (stack, total))| {
            let max = u32::from(stack.max.unwrap_or(stack.count).max(1));
            let mut counts = vec![max as u16; (total / max) as usize];
            if total % max > 0 {
                counts.push((total % max) as u16);
            }
            Pile {
                key: stack.key.clone(),
                kind,
                counts,
                rank: order.rank(&stack.key, total),
            }
        })
        .collect();
    piles.sort_by(|a, b| (&a.rank, &a.key, a.kind).cmp(&(&b.rank, &b.key, b.kind)));
    piles
}

/// `area` sorted from its first slot on.
pub fn sorted(view: &View, area: &[Slot], order: &dyn Order) -> Target {
    let slots = movable(view, area);
    let stacks: Vec<_> = piles(view, &slots, order)
        .iter()
        .flat_map(|pile| pile.counts.iter().map(|count| (pile.kind, *count)))
        .collect();
    fill(&slots, stacks)
}

fn fill(slots: &[Slot], stacks: Vec<(u32, u16)>) -> Target {
    let mut stacks = stacks.into_iter();
    slots.iter().map(|slot| (*slot, stacks.next())).collect()
}

/// The player's inventory laid out as `preset` says. A slot whose exact item is missing takes
/// another tool or armor piece of the same sort, best first. What the preset does not place is
/// sorted into the slots it leaves free, the main inventory before the hotbar.
pub fn preset(view: &View, preset: &Preset, order: &dyn Order) -> Target {
    let area: Vec<_> = (0..crate::model::PLAYER_SLOTS).map(Slot::Player).collect();
    let slots = movable(view, &area);
    let mut piles = piles(view, &slots, order);
    let wanted: Vec<(Slot, &Key)> = slots
        .iter()
        .filter_map(|slot| {
            let Slot::Player(index) = *slot else {
                return None;
            };
            Some((*slot, preset.item(index)?))
        })
        .collect();
    let mut target: Target = slots.iter().map(|slot| (*slot, None)).collect();
    for (slot, key) in &wanted {
        let pile = piles
            .iter_mut()
            .filter(|pile| pile.key == *(*key) && !pile.counts.is_empty())
            .min_by_key(|pile| (Reverse(pile.counts[0]), pile.kind));
        if let Some(pile) = pile {
            target.insert(*slot, Some((pile.kind, pile.counts.remove(0))));
        }
    }
    for (slot, key) in &wanted {
        let Some(family) = gear(&key.identifier).filter(|_| target[slot].is_none()) else {
            continue;
        };
        let pile = piles
            .iter_mut()
            .filter(|pile| {
                !pile.counts.is_empty()
                    && gear(&pile.key.identifier).is_some_and(|other| other.0 == family.0)
            })
            .min_by_key(|pile| {
                let tier = gear(&pile.key.identifier).map_or(0, |gear| gear.1);
                (Reverse(tier), pile.kind)
            });
        if let Some(pile) = pile {
            target.insert(*slot, Some((pile.kind, pile.counts.remove(0))));
        }
    }
    let rest: Vec<_> = piles
        .iter()
        .flat_map(|pile| pile.counts.iter().map(|count| (pile.kind, *count)))
        .collect();
    let hotbar =
        |slot: Slot| matches!(slot, Slot::Player(index) if index < crate::model::HOTBAR_SLOTS);
    let mut free: Vec<_> = slots
        .iter()
        .copied()
        .filter(|slot| target[slot].is_none())
        .collect();
    free.sort_by_key(|slot| {
        let missing = wanted.iter().any(|(wanted, _)| wanted == slot);
        (missing, hotbar(*slot), *slot)
    });
    target.extend(fill(&free, rest));
    target
}

/// A tool's or armor piece's sort and how good its material is.
fn gear(identifier: &str) -> Option<(&str, u8)> {
    const SORTS: [&str; 10] = [
        "sword",
        "pickaxe",
        "axe",
        "shovel",
        "hoe",
        "spear",
        "helmet",
        "chestplate",
        "leggings",
        "boots",
    ];
    const MATERIALS: [&str; 9] = [
        "wooden",
        "leather",
        "golden",
        "stone",
        "copper",
        "chainmail",
        "iron",
        "diamond",
        "netherite",
    ];
    let name = identifier.strip_prefix("minecraft:")?;
    let (material, sort) = name.rsplit_once('_')?;
    let tier = MATERIALS.iter().position(|known| *known == material)?;
    SORTS.contains(&sort).then_some((sort, tier as u8))
}

/// No click brings the screen closer to its target.
#[derive(Debug)]
pub struct Stuck;

/// The slot to click next with the primary button, `None` once `target` is reached.
///
/// First every item is filled up into full stacks, then each stack goes to its place, swapping
/// with what lies there.
pub fn next_click(view: &View, target: &Target) -> Result<Option<Slot>, Stuck> {
    let there = |slot: &Slot| view.stack(*slot);
    let content = |slot: &Slot| there(slot).map(|stack| (stack.kind, stack.count));
    let partial = |stack: &Stack| stack.max.is_some_and(|max| stack.count < max);
    let partials = |kind: u32| {
        target.keys().copied().filter(move |slot| {
            there(slot).is_some_and(|stack| stack.kind == kind && partial(stack))
        })
    };
    let homes = |kind: u32, slot: &Slot| target[slot].is_some_and(|want| want.0 == kind);

    let Some(held) = &view.held else {
        // Fill up: pick the stack that is in the wrong place and small.
        let mut kinds: BTreeMap<u32, u32> = BTreeMap::new();
        for slot in target.keys() {
            if let Some(stack) = there(slot).filter(|stack| partial(stack)) {
                *kinds.entry(stack.kind).or_default() += 1;
            }
        }
        if let Some((kind, _)) = kinds.into_iter().find(|(_, count)| *count > 1) {
            return Ok(partials(kind).min_by_key(|slot| {
                (
                    homes(kind, slot),
                    there(slot).map_or(0, |stack| stack.count),
                    *slot,
                )
            }));
        }
        // Then move: a full stack never waits for a partial one of the same item.
        return Ok(target
            .iter()
            .filter(|(slot, want)| content(slot).is_some() && content(slot) != **want)
            .map(|(slot, _)| *slot)
            .min_by_key(|slot| (there(slot).is_some_and(partial), *slot)));
    };
    if partial(held)
        && let Some(slot) = partials(held.kind).max_by_key(|slot| {
            (
                homes(held.kind, slot),
                there(slot).map_or(0, |stack| stack.count),
                Reverse(*slot),
            )
        })
    {
        return Ok(Some(slot));
    }
    let hand = (held.kind, held.count);
    let other_item = |slot: &Slot| there(slot).is_none_or(|stack| stack.kind != held.kind);
    let open = |slot: &&Slot| content(slot) != target[*slot] && other_item(slot);
    let exact = target
        .keys()
        .filter(|slot| target[*slot] == Some(hand))
        .find(open);
    let mergeable = || {
        target
            .keys()
            .find(|slot| there(slot).is_some_and(|stack| stack.kind == held.kind && partial(stack)))
    };
    let same_item = || {
        target
            .keys()
            .filter(|slot| homes(held.kind, slot))
            .find(open)
    };
    let empty = || target.keys().find(|slot| there(slot).is_none());
    exact
        .or_else(mergeable)
        .or_else(same_item)
        .or_else(empty)
        .map(|slot| Some(*slot))
        .ok_or(Stuck)
}

#[cfg(test)]
mod tests;

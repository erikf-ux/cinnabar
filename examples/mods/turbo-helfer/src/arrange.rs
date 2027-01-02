//! Which stack belongs where, and the next click that brings the screen closer to it. Both are
//! worked out from the screen as it is, so a change in between is simply taken in.

use crate::model::{Key, Slot, Stack, View};
use crate::presets::Preset;
use crate::sorts::{Sort, sort, usage};
use std::{
    cmp::Reverse,
    collections::{BTreeMap, BTreeSet},
};

/// The content one slot should end up with.
type Want = Option<(u32, u16)>;
pub type Target = BTreeMap<Slot, Want>;

/// All a target depends on: the slots that take part and how many of each item there are. Moving
/// stacks about changes neither, so one target serves a whole job.
#[derive(Debug, PartialEq, Eq)]
pub struct Basis {
    slots: Vec<Slot>,
    totals: BTreeMap<u32, u32>,
}

impl Basis {
    pub fn of(view: &View, area: &[Slot]) -> Self {
        let slots = movable(view, area);
        let mut totals = BTreeMap::new();
        let stacks = slots.iter().filter_map(|slot| view.stack(*slot));
        for stack in stacks.chain(&view.held) {
            *totals.entry(stack.kind).or_default() += u32::from(stack.count);
        }
        Self { slots, totals }
    }
}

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

/// The player's inventory laid out as `preset` says, by what each item is rather than by the
/// exact one: any wool fills a wool slot, and the best sword goes where a sword was. A slot with
/// nothing of its sort takes something of the same use. What the preset does not place is sorted
/// into the slots it leaves free, the main inventory before the hotbar.
pub fn preset(view: &View, preset: &Preset, order: &dyn Order) -> Target {
    let slots = movable(view, &player_slots());
    let mut piles = piles(view, &slots, order);
    let sorts: Vec<Sort> = piles
        .iter()
        .map(|pile| sort(&pile.key.identifier))
        .collect();
    let mut wanted: BTreeMap<String, Vec<Wanted>> = BTreeMap::new();
    for slot in &slots {
        if let Slot::Player(index) = *slot
            && let Some(key) = preset.item(index)
        {
            let Sort { name, tier } = sort(&key.identifier);
            wanted.entry(name).or_default().push((*slot, key, tier));
        }
    }
    let mut target: Target = slots.iter().map(|slot| (*slot, None)).collect();
    let mut missing = Vec::new();
    for (name, slots) in &mut wanted {
        let of_sort = |index: usize| sorts[index].name == *name;
        if !(0..piles.len()).any(of_sort) {
            missing.push((usage(name), slots.clone()));
            continue;
        }
        // The slot that held the best keeps getting the best.
        slots.sort_by_key(|(slot, _, tier)| (Reverse(*tier), *slot));
        let mut stacks = take(&mut piles, slots, |index| {
            of_sort(index).then_some(sorts[index].tier)
        });
        if slots[0].2.is_none() {
            // Among equals the saved item goes back to its own slot.
            slots.retain(|(slot, key, _)| {
                let own = stacks.iter().position(|(own, _)| own == *key);
                if let Some(own) = own {
                    target.insert(*slot, Some(stacks.remove(own).1));
                }
                own.is_none()
            });
        }
        for ((slot, ..), (_, stack)) in slots.iter().zip(stacks) {
            target.insert(*slot, Some(stack));
        }
    }
    for (use_, slots) in missing {
        let stacks = take(&mut piles, &slots, |index| {
            (use_.is_some() && usage(&sorts[index].name) == use_).then_some(None)
        });
        for ((slot, ..), (_, stack)) in slots.iter().zip(stacks) {
            target.insert(*slot, Some(stack));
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
        let missing = matches!(*slot, Slot::Player(index) if preset.item(index).is_some());
        (missing, hotbar(*slot), *slot)
    });
    target.extend(fill(&free, rest));
    target
}

/// Every slot a preset lays out.
pub fn player_slots() -> Vec<Slot> {
    (0..crate::model::PLAYER_SLOTS).map(Slot::Player).collect()
}

/// A slot of a preset: the item saved in it and how good that was.
type Wanted<'a> = (Slot, &'a Key, Option<u8>);

/// Takes a stack for every slot in `slots` out of `piles`: of those `quality` accepts the best,
/// then the largest, then one the preset knows.
fn take(
    piles: &mut [Pile],
    slots: &[Wanted],
    quality: impl Fn(usize) -> Option<Option<u8>>,
) -> Vec<(Key, (u32, u16))> {
    let known: BTreeSet<&Key> = slots.iter().map(|(_, key, _)| *key).collect();
    let mut stacks = Vec::new();
    for (index, pile) in piles.iter().enumerate() {
        if let Some(tier) = quality(index) {
            let known = known.contains(&pile.key);
            let counts = pile.counts.iter();
            stacks.extend(counts.map(|count| {
                let rank = (Reverse(tier), Reverse(*count), !known, pile.kind);
                (rank, index)
            }));
        }
    }
    stacks.sort_unstable();
    stacks.truncate(slots.len());
    // A pile's largest stacks come first in both lists.
    stacks
        .into_iter()
        .map(|(_, index)| {
            let pile = &mut piles[index];
            (pile.key.clone(), (pile.kind, pile.counts.remove(0)))
        })
        .collect()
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

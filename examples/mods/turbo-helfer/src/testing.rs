//! A pretend inventory for the tests: the clicks act on it as the game's would.

use crate::arrange::Order;
use crate::model::{Key, Slot, Stack, View};

pub fn stack(name: &str, kind: u32, count: u16, max: u16) -> Stack {
    Stack {
        kind,
        key: Key {
            identifier: format!("minecraft:{name}"),
            aux: 0,
        },
        count,
        max: Some(max),
    }
}

/// An empty inventory, with `storage` chest slots.
pub fn empty(storage: u16) -> View {
    let slots = (0..crate::model::PLAYER_SLOTS)
        .map(Slot::Player)
        .chain((0..storage).map(Slot::Storage))
        .map(|slot| (slot, None))
        .collect();
    View {
        slots,
        held: None,
        settled: true,
    }
}

pub struct ByName;

impl Order for ByName {
    fn rank(&self, key: &Key, _: u32) -> (u32, String) {
        (0, key.identifier.clone())
    }
}

/// How many of each kind a view holds, the hand included.
pub fn contents(view: &View) -> std::collections::BTreeMap<u32, u32> {
    let mut counts = std::collections::BTreeMap::new();
    for stack in view.slots.values().flatten().chain(&view.held) {
        *counts.entry(stack.kind).or_default() += u32::from(stack.count);
    }
    counts
}

/// A small repeatable random source.
pub struct Random(pub u64);

impl Random {
    pub fn below(&mut self, end: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % end
    }

    /// Items spread over all slots of `view`: a few kinds, most stackable, `fill` percent full.
    pub fn scatter(&mut self, view: &mut View, fill: u64) {
        const ITEMS: [(&str, u16); 8] = [
            ("stone", 64),
            ("dirt", 64),
            ("ender_pearl", 16),
            ("diamond_sword", 1),
            ("iron_sword", 1),
            ("torch", 64),
            ("bread", 64),
            ("diamond_pickaxe", 1),
        ];
        for cell in view.slots.values_mut() {
            if self.below(100) < fill {
                let kind = self.below(ITEMS.len() as u64) as usize;
                let (name, max) = ITEMS[kind];
                let count = if self.below(3) == 0 {
                    max
                } else {
                    self.below(u64::from(max)) as u16 + 1
                };
                *cell = Some(stack(name, kind as u32, count, max));
            }
        }
    }
}

//! The open screen as the helper thinks about it, and what a primary click does to it.

use std::collections::BTreeMap;

/// Player inventory slots, hotbar first.
pub const PLAYER_SLOTS: u8 = 36;
pub const HOTBAR_SLOTS: u8 = 9;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Slot {
    Player(u8),
    Storage(u16),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    Primary,
    Secondary,
    QuickMove,
}

/// An item by registry identifier and aux value; enchantments are not part of it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Key {
    pub identifier: String,
    pub aux: u16,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stack {
    /// Equal for stacks that merge.
    pub kind: u32,
    pub key: Key,
    pub count: u16,
    /// `None` while the game has not settled how far the item stacks.
    pub max: Option<u16>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct View {
    /// Every slot whose content is known.
    pub slots: BTreeMap<Slot, Option<Stack>>,
    pub held: Option<Stack>,
    pub settled: bool,
}

impl View {
    pub fn stack(&self, slot: Slot) -> Option<&Stack> {
        self.slots.get(&slot)?.as_ref()
    }

    pub fn has_storage(&self) -> bool {
        self.slots
            .keys()
            .any(|slot| matches!(slot, Slot::Storage(_)))
    }

    /// The slots an item goes to from `slot`: the other side of the screen, or without a chest
    /// the hotbar for the main inventory and the other way round.
    pub fn other_side(&self, slot: Slot) -> Vec<Slot> {
        let storage = self.has_storage();
        let side = |slot: Slot| match slot {
            Slot::Storage(_) => 0,
            Slot::Player(_) if storage => 1,
            Slot::Player(index) if index < HOTBAR_SLOTS => 2,
            Slot::Player(_) => 3,
        };
        let here = side(slot);
        self.slots
            .keys()
            .copied()
            .filter(|other| side(*other) != here)
            .collect()
    }

    /// Applies a click the way the game's inventory does, to plan the click after it.
    pub fn press(&mut self, slot: Slot, press: Press) {
        let Some(cell) = self.slots.get_mut(&slot) else {
            return;
        };
        match press {
            Press::Primary => match (cell.as_mut(), self.held.as_mut()) {
                (Some(there), Some(held)) if there.kind == held.kind => {
                    let room = there.max.unwrap_or(there.count).saturating_sub(there.count);
                    let moved = room.min(held.count);
                    there.count += moved;
                    held.count -= moved;
                    if held.count == 0 {
                        self.held = None;
                    }
                }
                _ => std::mem::swap(cell, &mut self.held),
            },
            Press::Secondary => match (cell.as_mut(), self.held.as_mut()) {
                (there, Some(held)) => {
                    match there {
                        None => {
                            *cell = Some(Stack {
                                count: 1,
                                ..held.clone()
                            });
                        }
                        Some(there) if there.kind == held.kind => {
                            if there.count >= there.max.unwrap_or(there.count) {
                                return;
                            }
                            there.count += 1;
                        }
                        Some(_) => return,
                    }
                    held.count -= 1;
                    if held.count == 0 {
                        self.held = None;
                    }
                }
                (Some(there), None) => {
                    let half = there.count.div_ceil(2);
                    self.held = Some(Stack {
                        count: half,
                        ..there.clone()
                    });
                    there.count -= half;
                    if there.count == 0 {
                        *cell = None;
                    }
                }
                (None, None) => {}
            },
            // Where a quick move ends up is the game's to say.
            Press::QuickMove => {}
        }
    }
}

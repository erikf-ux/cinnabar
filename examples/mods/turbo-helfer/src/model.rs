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

    /// The slots a straight swipe crosses after `from`, up to and with `to`: a fast mouse skips
    /// some between two frames. Chests and the inventory form one grid of nine columns; in any
    /// other screen only `to` counts.
    pub fn swept(&self, from: Slot, to: Slot) -> Vec<Slot> {
        const COLUMNS: i32 = 9;
        let storage = self.slots.keys().rev().find_map(|slot| match slot {
            Slot::Storage(last) => Some(i32::from(*last) + 1),
            Slot::Player(_) => None,
        });
        let rows = storage.unwrap_or(0) / COLUMNS;
        if storage.is_some_and(|count| count < 27 || count % COLUMNS != 0) {
            return vec![to];
        }
        let place = |slot: Slot| match slot {
            Slot::Storage(index) => (i32::from(index) % COLUMNS, i32::from(index) / COLUMNS),
            Slot::Player(index) if index < HOTBAR_SLOTS => (i32::from(index), rows + 3),
            Slot::Player(index) => {
                let index = i32::from(index);
                (index % COLUMNS, rows + index / COLUMNS - 1)
            }
        };
        let slot = |(column, row): (i32, i32)| match row - rows {
            below if below < 0 => Slot::Storage((row * COLUMNS + column) as u16),
            3 => Slot::Player(column as u8),
            below => Slot::Player(((below + 1) * COLUMNS + column) as u8),
        };
        let ((x, y), (to_x, to_y)) = (place(from), place(to));
        let steps = (to_x - x).abs().max((to_y - y).abs());
        // Halves round away from the start, the same way in both directions.
        let part = |way: i32, step: i32| (way * step * 2 + way.signum() * steps) / (steps * 2);
        (1..=steps)
            .map(|step| slot((x + part(to_x - x, step), y + part(to_y - y, step))))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_swipe_crosses_every_slot_on_its_way() {
        let player = (0..PLAYER_SLOTS).map(|slot| (Slot::Player(slot), None));
        let mut view = View {
            slots: player.collect(),
            ..View::default()
        };
        let players = |slots: &[u8]| {
            slots
                .iter()
                .map(|slot| Slot::Player(*slot))
                .collect::<Vec<_>>()
        };
        let swept = |view: &View, from, to| view.swept(Slot::Player(from), Slot::Player(to));
        assert_eq!(swept(&view, 9, 13), players(&[10, 11, 12, 13]));
        assert_eq!(swept(&view, 13, 10), players(&[12, 11, 10]));
        assert_eq!(swept(&view, 9, 0), players(&[18, 27, 0]));
        assert_eq!(swept(&view, 9, 29), players(&[19, 29]));
        assert_eq!(swept(&view, 9, 9), players(&[]));
        view.slots
            .extend((0..27).map(|slot| (Slot::Storage(slot), None)));
        assert_eq!(
            view.swept(Slot::Storage(17), Slot::Player(17)),
            [Slot::Storage(26), Slot::Player(17)]
        );
        // A hopper's five slots lie elsewhere.
        view.slots.retain(|slot, _| *slot < Slot::Storage(5));
        assert_eq!(
            view.swept(Slot::Storage(0), Slot::Storage(4)),
            [Slot::Storage(4)]
        );
    }
}

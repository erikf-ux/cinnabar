//! Projects the open container screen for a mod's `inventory` reads.

use client_ui::ui_runtime::UiRuntime;
use inventory::{
    PlayerInventorySlot,
    inventory_ledger::{PLAYER_INVENTORY_SLOT_COUNT, PlayerInventoryLedger},
};
use mod_host::{ContainerCell, ContainerSlot, ContainerSnapshot, ContainerStack};
use protocol::{NetworkItemStack, WindowKind};
use std::{collections::BTreeMap, sync::Arc};

/// Numbers the items of one open screen by what makes stacks merge, count aside.
#[derive(Default)]
pub struct ItemKinds {
    /// Identifier, metadata and user data digest of every stack numbered so far.
    exact: BTreeMap<(Arc<str>, u32, [u8; 32]), u32>,
    /// One stack per number, for user data that is equal without being the same bytes.
    stacks: Vec<(Arc<str>, NetworkItemStack)>,
}

impl ItemKinds {
    /// The number of `stack`, whose registry identifier is `identifier`.
    fn of(&mut self, identifier: &Arc<str>, stack: &NetworkItemStack) -> u32 {
        let key = (Arc::clone(identifier), stack.metadata, stack.nbt_digest);
        if let Some(kind) = self.exact.get(&key) {
            return *kind;
        }
        let equal = self.stacks.iter().position(|(known, other)| {
            known == identifier
                && other.metadata == stack.metadata
                && protocol::item_user_data_equal(&other.extra_data, &stack.extra_data)
                    == Some(true)
        });
        let kind = equal.unwrap_or_else(|| {
            self.stacks.push((Arc::clone(identifier), stack.clone()));
            self.stacks.len() - 1
        });
        let kind = u32::try_from(kind).unwrap_or(u32::MAX);
        self.exact.insert(key, kind);
        kind
    }
}

/// The open container screen's slots, or `None` while none is open, which also restarts the
/// numbering. Only plain storage lists its own cells: a station's have other meanings.
pub fn snapshot(
    kinds: &mut ItemKinds,
    player: &player_state::PlayerState,
    ui: &UiRuntime,
) -> Option<ContainerSnapshot> {
    if !ui.inventory_open() {
        *kinds = ItemKinds::default();
        return None;
    }
    let ledger = player.inventory.ledger();
    let mut cells = Vec::with_capacity(PLAYER_INVENTORY_SLOT_COUNT);
    for slot in 0..PLAYER_INVENTORY_SLOT_COUNT as u8 {
        let content = match ledger.slot_state(slot)? {
            PlayerInventorySlot::Unknown => None,
            PlayerInventorySlot::Empty => Some(None),
            PlayerInventorySlot::Present(stack) => Some(Some(stack)),
        };
        cells.push(cell(kinds, ledger, ContainerSlot::Player(slot), content));
    }
    if ledger.window_kind() == Some(WindowKind::Storage) && !ledger.window_closing() {
        let count = u16::try_from(ledger.storage_slot_count().unwrap_or(0)).unwrap_or(0);
        for slot in 0..count {
            let content = Some(ledger.storage_stack(slot));
            cells.push(cell(kinds, ledger, ContainerSlot::Storage(slot), content));
        }
    }
    let held = ledger.cursor_stack();
    let projected = held.map(|held| stack(kinds, ledger, held));
    Some(ContainerSnapshot {
        cells,
        // A held stack this session cannot describe must not read as an empty pointer.
        held: match projected {
            Some(None) => return None,
            held => held.flatten(),
        },
        settled: ledger.pending_request_count() == 0 && !ledger.resync_required(),
    })
}

/// Describes one slot; `content` is `None` while the server has not described it.
fn cell(
    kinds: &mut ItemKinds,
    ledger: &PlayerInventoryLedger,
    slot: ContainerSlot,
    content: Option<Option<&NetworkItemStack>>,
) -> ContainerCell {
    let occupied = content.flatten();
    let stack = occupied.and_then(|occupied| stack(kinds, ledger, occupied));
    ContainerCell {
        slot,
        known: content.is_some() && stack.is_some() == occupied.is_some(),
        stack,
    }
}

fn stack(
    kinds: &mut ItemKinds,
    ledger: &PlayerInventoryLedger,
    stack: &NetworkItemStack,
) -> Option<ContainerStack> {
    let identifier = &ledger.negotiated_item_entry(stack.network_id)?.identifier;
    if identifier.is_empty() || identifier.len() > mod_api::MAX_ITEM_IDENTIFIER_BYTES {
        return None;
    }
    Some(ContainerStack {
        identifier: Arc::clone(identifier),
        aux: u16::try_from(stack.metadata).ok()?,
        count: stack.count,
        max_count: ledger.stack_capacity(stack.network_id),
        kind: kinds.of(identifier, stack),
    })
}

#[cfg(test)]
mod tests;

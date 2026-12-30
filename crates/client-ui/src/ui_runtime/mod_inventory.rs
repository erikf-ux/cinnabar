//! A player mod's vanilla inventory requests, made as the creative catalog and the recipe book
//! make them: the same ledger requests, which the server checks.

use inventory::inventory_ledger::{
    CellGesture, CreativeDestination, InventoryGestureError, InventoryTarget, PlayerInventorySlot,
};

use super::{UiRuntime, inventory_drag::PointerAction};
use protocol::WindowKind;
use ui_screens::container_actions::InventoryCellHit;

type Outcome = Result<i32, InventoryGestureError>;

/// How a mod presses one inventory slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModSlotPress {
    /// Takes, places, merges or exchanges a whole stack.
    Primary,
    /// Takes half a stack or places one item.
    Secondary,
    /// Moves the stack to the other side of the screen.
    QuickMove,
}

impl UiRuntime {
    /// Presses a player or plain storage slot of the open container screen for a mod. Unlike
    /// the player's own click it never touches a bundle's contents. A gesture the player is in
    /// the middle of keeps the inventory to itself.
    pub fn mod_press_slot(
        &mut self,
        player_runtime: &mut player_state::PlayerState,
        target: InventoryTarget,
        press: ModSlotPress,
    ) -> Outcome {
        let ledger = player_runtime.inventory.ledger();
        let hit = match target {
            InventoryTarget::Player(slot) => InventoryCellHit::Player(slot),
            InventoryTarget::Storage(slot)
                if ledger.window_kind() == Some(WindowKind::Storage)
                    && !ledger.window_closing() =>
            {
                InventoryCellHit::Storage(slot)
            }
            _ => return Err(InventoryGestureError::InvalidRequest),
        };
        if !self.inventory_open() || self.screen_state().holds_gesture() {
            return Err(InventoryGestureError::InvalidRequest);
        }
        let gesture = match press {
            ModSlotPress::QuickMove => {
                let moved =
                    self.try_pointer_action(player_runtime, PointerAction::QuickMove(hit))?;
                self.screen_state_mut().pointer.reset();
                return Ok(moved);
            }
            ModSlotPress::Primary => CellGesture::Click,
            ModSlotPress::Secondary => match (ledger.cursor_stack(), ledger.target_stack(target)) {
                (Some(_), _) => CellGesture::PlaceCount(1),
                (None, Some(stack)) => CellGesture::TakeCount(stack.count.div_ceil(2)),
                (None, None) => return Err(InventoryGestureError::EmptyGesture),
            },
        };
        let request = self
            .inventory_ledger_mut(player_runtime)
            .begin_target_gesture(target, gesture)?;
        // The player's next press must not pair up with one made before the contents moved.
        self.screen_state_mut().pointer.reset();
        Ok(request)
    }

    /// Exchanges a player inventory cell and offhand through the authoritative ledger.
    pub fn mod_swap_offhand(
        &mut self,
        player_runtime: &mut player_state::PlayerState,
        slot: u8,
    ) -> Outcome {
        player_runtime
            .inventory
            .ledger_mut()
            .begin_windowless_offhand_swap(slot)
    }

    /// Takes `count` of the creative item `identifier` with `aux` into the first free inventory
    /// slot, else the empty cursor. Refused outside Creative and for an item the creative
    /// content lacks; a held stack is never replaced.
    pub fn mod_creative_take(
        &mut self,
        player_runtime: &mut player_state::PlayerState,
        identifier: &str,
        aux: u16,
        count: u8,
    ) -> Outcome {
        if player_runtime.facts.player_game_mode() != Some(protocol::PlayerGameMode::Creative) {
            return Err(InventoryGestureError::InvalidRequest);
        }
        let ledger = player_runtime.inventory.ledger();
        if ledger.cursor_stack().is_some() {
            return Err(InventoryGestureError::InvalidRequest);
        }
        let registry = self
            .inventory_ledger(player_runtime)
            .negotiated_item_registry()
            .ok_or(InventoryGestureError::InvalidRequest)?;
        let id = self
            .inventory_ledger(player_runtime)
            .creative_catalog()
            .and_then(|catalog| {
                catalog.items.iter().find(|item| {
                    item.stack.metadata == u32::from(aux)
                        && registry
                            .get(&item.stack.network_id)
                            .is_some_and(|entry| *entry.identifier == *identifier)
                })
            })
            .map(|item| item.creative_network_id)
            .ok_or(InventoryGestureError::InvalidRequest)?;
        let destination = (0..protocol::PLAYER_INVENTORY_SLOTS)
            .find(|slot| {
                ledger
                    .target_stack(InventoryTarget::Player(*slot))
                    .is_none()
                    && matches!(ledger.slot_state(*slot), Some(PlayerInventorySlot::Empty))
            })
            .map_or(CreativeDestination::Cursor, CreativeDestination::Player);
        self.inventory_ledger_mut(player_runtime)
            .begin_creative_take(id, destination, Some(count))
    }

    /// Crafts crafting recipe `network_id` once from inventory ingredients into the inventory,
    /// as a secondary recipe book click does.
    pub fn mod_fill_recipe(
        &mut self,
        player_runtime: &mut player_state::PlayerState,
        network_id: u32,
    ) -> Outcome {
        let recipe = self
            .screen_catalog(player_runtime)
            .and_then(|catalog| {
                catalog
                    .crafting_recipes()
                    .find(|recipe| recipe.network_id() == network_id)
                    .cloned()
            })
            .ok_or(InventoryGestureError::InvalidRequest)?;
        player_runtime.inventory.begin_book_craft(&recipe, false)
    }
}

#[cfg(test)]
mod tests;

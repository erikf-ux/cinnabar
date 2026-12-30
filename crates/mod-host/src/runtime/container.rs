//! The open container screen a mod reads through `inventory`: its slots, the stack the pointer
//! holds and the pointer itself. The client supplies one snapshot per frame; a callback keeps
//! the one it started with.

use super::{
    Instance, State,
    cinnabar::{extension::inventory as wit, session::items::ItemKey},
};
use anyhow::Result;
use std::sync::Arc;

/// A slot a mod can read and press.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ContainerSlot {
    /// A player inventory cell, hotbar first.
    Player(u8),
    /// A cell of an open plain storage container.
    Storage(u16),
}

/// How a mod presses a slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlotPress {
    Primary,
    Secondary,
    QuickMove,
}

/// One stack as presented to the player.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContainerStack {
    pub identifier: Arc<str>,
    pub aux: u16,
    pub count: u16,
    pub max_count: Option<u16>,
    /// Equal for stacks that hold the same item while the screen stays open.
    pub kind: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContainerCell {
    pub slot: ContainerSlot,
    pub known: bool,
    pub stack: Option<ContainerStack>,
}

/// The open container screen's contents, player cells first.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ContainerSnapshot {
    pub cells: Vec<ContainerCell>,
    pub held: Option<ContainerStack>,
    pub settled: bool,
}

/// The mouse over the open container screen.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ContainerPointer {
    pub slot: Option<ContainerSlot>,
    pub primary_held: bool,
    pub secondary_held: bool,
    pub shift: bool,
    pub ctrl: bool,
    /// Notches this frame; positive scrolls up.
    pub wheel: f32,
}

/// What the reads return in the running callback.
#[derive(Clone, Default)]
pub(super) struct Observation {
    /// Whether the component can read or press slots at all.
    pub(super) imported: bool,
    screen: Option<Arc<ContainerSnapshot>>,
    pointer: Option<ContainerPointer>,
}

impl Observation {
    /// Forgets the screen but not what the component imports.
    pub(super) fn clear(&mut self) {
        self.screen = None;
        self.pointer = None;
    }
}

impl From<ContainerSlot> for wit::ContainerSlot {
    fn from(slot: ContainerSlot) -> Self {
        match slot {
            ContainerSlot::Player(slot) => Self::Player(slot),
            ContainerSlot::Storage(slot) => Self::Storage(slot),
        }
    }
}

impl From<wit::ContainerSlot> for ContainerSlot {
    fn from(slot: wit::ContainerSlot) -> Self {
        match slot {
            wit::ContainerSlot::Player(slot) => Self::Player(slot),
            wit::ContainerSlot::Storage(slot) => Self::Storage(slot),
        }
    }
}

impl From<wit::SlotPress> for SlotPress {
    fn from(press: wit::SlotPress) -> Self {
        match press {
            wit::SlotPress::Primary => Self::Primary,
            wit::SlotPress::Secondary => Self::Secondary,
            wit::SlotPress::QuickMove => Self::QuickMove,
        }
    }
}

impl From<&ContainerStack> for wit::ContainerStack {
    fn from(stack: &ContainerStack) -> Self {
        Self {
            key: ItemKey {
                identifier: stack.identifier.to_string(),
                aux: stack.aux,
            },
            count: stack.count,
            max_count: stack.max_count,
            kind: stack.kind,
        }
    }
}

impl From<&ContainerSnapshot> for wit::Container {
    fn from(screen: &ContainerSnapshot) -> Self {
        Self {
            cells: screen
                .cells
                .iter()
                .map(|cell| wit::ContainerCell {
                    slot: cell.slot.into(),
                    known: cell.known,
                    stack: cell.stack.as_ref().map(Into::into),
                })
                .collect(),
            held: screen.held.as_ref().map(Into::into),
            settled: screen.settled,
        }
    }
}

impl State {
    /// The observed screen, only for a guest that may use it in the current world.
    fn observed_container(&mut self) -> Result<Result<Option<Arc<ContainerSnapshot>>, String>> {
        self.charge()?;
        if !self.grants.inventory {
            return Ok(Err("inventory permission denied".into()));
        }
        Ok(Ok(self.events.container.screen.clone()))
    }

    pub(super) fn read_container(&mut self) -> Result<Result<Option<wit::Container>, String>> {
        Ok(self
            .observed_container()?
            .map(|screen| screen.as_deref().map(Into::into)))
    }

    pub(super) fn read_container_pointer(
        &mut self,
    ) -> Result<Result<Option<wit::ContainerPointer>, String>> {
        Ok(self.observed_container()?.map(|screen| {
            let pointer = screen.and(self.events.container.pointer)?;
            Some(wit::ContainerPointer {
                slot: pointer.slot.map(Into::into),
                primary_held: pointer.primary_held,
                secondary_held: pointer.secondary_held,
                shift: pointer.shift,
                ctrl: pointer.ctrl,
                wheel: pointer.wheel,
            })
        }))
    }

    /// Why `slot` cannot be pressed in the observed screen.
    pub(super) fn check_container_slot(&self, slot: ContainerSlot) -> Result<(), String> {
        let Some(screen) = &self.events.container.screen else {
            return Err("no container screen is open".into());
        };
        if !screen.cells.iter().any(|cell| cell.slot == slot) {
            return Err("the open container screen has no such slot".into());
        }
        Ok(())
    }
}

impl Instance {
    /// Whether the admitted component can consume container snapshots.
    pub(crate) fn reads_container(&self) -> bool {
        let state = self.store.data();
        state.grants.inventory && state.events.container.imported && state.world_output_available()
    }

    /// Replaces the live snapshot without changing an in-flight frame.
    pub(crate) fn set_container(
        &mut self,
        screen: Option<Arc<ContainerSnapshot>>,
        pointer: Option<ContainerPointer>,
    ) {
        let container = &mut self.store.data_mut().events.container;
        container.screen = screen;
        container.pointer = pointer;
    }
}

#[cfg(test)]
mod tests;

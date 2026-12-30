//! The open container screen and the mouse over it, as a mod's `inventory` interface reads them.

use super::ModHosts;
use bevy::{
    ecs::{message::MessageReader, system::SystemParam},
    input::{
        ButtonState,
        mouse::{MouseButtonInput, MouseScrollUnit, MouseWheel},
    },
    prelude::*,
};
use client_extensions::modding::container::{ItemKinds, snapshot};
use client_ui::ui_runtime::{UiRuntime, presentation::UiPresentationRuntime};
use mod_host::{ContainerPointer, ContainerSlot, KeyModifiers};
use std::sync::Arc;
use ui_screens::container_actions::InventoryCellHit;

/// Pixels a trackpad scrolls per wheel notch, as mod screens count them.
const PIXELS_PER_NOTCH: f32 = 16.0;

/// The mouse messages of this frame and the buttons they leave held. The container screen
/// clears the shared button state once it routed a frame, so holds are followed here.
#[derive(SystemParam)]
pub(super) struct Input<'w, 's> {
    buttons: MessageReader<'w, 's, MouseButtonInput>,
    wheel: MessageReader<'w, 's, MouseWheel>,
    held: Local<'s, Held>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Held {
    primary: bool,
    secondary: bool,
}

impl Input<'_, '_> {
    /// Follows this frame's messages; without focus nothing stays held. Returns the wheel.
    fn update(&mut self, focused: bool) -> (Held, f32) {
        for event in self.buttons.read() {
            let down = event.state == ButtonState::Pressed;
            match event.button {
                MouseButton::Left => self.held.primary = down,
                MouseButton::Right => self.held.secondary = down,
                _ => {}
            }
        }
        let wheel = self
            .wheel
            .read()
            .map(|event| match event.unit {
                MouseScrollUnit::Line => event.y,
                MouseScrollUnit::Pixel => event.y / PIXELS_PER_NOTCH,
            })
            .sum();
        if !focused {
            *self.held = Held::default();
            return (Held::default(), 0.0);
        }
        (*self.held, wheel)
    }
}

/// Gives every mod that reads the container screen this frame's slots and pointer.
pub(super) fn observe(
    hosts: &mut ModHosts,
    kinds: &mut ItemKinds,
    player: &player_state::PlayerState,
    ui: &UiRuntime,
    presentation: &UiPresentationRuntime,
    input: &mut Input,
    modifiers: KeyModifiers,
    focused: bool,
) {
    let (held, wheel) = input.update(focused);
    let mut screen = None;
    for host in hosts.iter_mut() {
        if !host.reads_container() {
            continue;
        }
        let screen = screen
            .get_or_insert_with(|| snapshot(kinds, player, ui).map(Arc::new))
            .clone();
        // A mod's own view hides the slots, though the screen under it stays open.
        let pointer = (screen.is_some() && focused && !presentation.mod_ui().mod_view_shown())
            .then(|| ContainerPointer {
                slot: ui.screen_state().hover.and_then(slot),
                primary_held: held.primary,
                secondary_held: held.secondary,
                shift: modifiers.shift,
                ctrl: modifiers.ctrl,
                wheel,
            });
        host.set_container(screen, pointer);
    }
}

fn slot(hit: InventoryCellHit) -> Option<ContainerSlot> {
    match hit {
        InventoryCellHit::Player(slot) => Some(ContainerSlot::Player(slot)),
        InventoryCellHit::Storage(slot) => Some(ContainerSlot::Storage(slot)),
        _ => None,
    }
}

#[cfg(test)]
mod tests;

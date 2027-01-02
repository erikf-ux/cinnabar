//! Turbo-Helfer: leaves out of the picture what costs frames, sorts the inventory and chests,
//! rebuilds saved layouts with one click, moves items with the wheel and by dragging, zooms,
//! lights up the dark and draws containers as glass. A menu switches each of them.
//!
//! Every change to the inventory is a click the game checks like the player's own. What to
//! click is worked out in [`arrange`] and [`job`]; [`helper`] connects them to the game.

pub mod arrange;
pub mod boost;
pub mod buttons;
pub mod chat;
pub mod glass;
mod helper;
pub mod job;
pub mod menu;
pub mod model;
pub mod presets;
pub mod sorts;
#[cfg(test)]
mod testing;
pub mod zoom;

use buttons::Button;
use helper::{Helper, declared, helper, set};
use mod_api::{
    PlayerMod,
    player_mod::{
        ScreenLayout, Stack as HoveredStack,
        cinnabar::{
            extension::{inventory, panel, settings as file},
            server_experience::ui::Value,
        },
    },
};
use presets::Settings;

struct TurboHelfer;

impl PlayerMod for TurboHelfer {
    fn init() {
        helper(|helper| {
            helper.settings =
                file::load().map_or_else(|_| Settings::default(), |json| Settings::parse(&json));
            helper.offer();
            helper.boost();
            // The drawing is long; it goes over once, where there is time.
            let _ = panel::set_content(&menu::content(&helper.settings, helper.shown("")));
            set("#status", Value::Text(String::new()));
            set("#status_visible", Value::Boolean(false));
            helper.draw();
        });
    }

    fn frame() {
        helper(Helper::frame);
    }

    fn screen_changed(layout: Option<ScreenLayout>) {
        helper(|helper| helper.screen_changed(layout));
    }

    fn action(id: String, row: Option<u32>) {
        if id != declared::actions::BUTTON {
            return;
        }
        helper(|helper| {
            let button = row.and_then(|row| helper.rows.get(row as usize).copied());
            if let Some(button) = button {
                helper.click(button);
            }
        });
    }

    fn text_changed(control: String, text: String) {
        if control == declared::actions::NAME {
            helper(|helper| helper.rename(&text));
        }
    }

    /// Sorts whichever side the pointer is on.
    fn key(id: String, _hovered: Option<HoveredStack>, _row: Option<(String, u32)>) {
        if id != declared::keys::SORT {
            return;
        }
        let over_storage = inventory::read_container_pointer()
            .ok()
            .flatten()
            .and_then(|pointer| pointer.slot)
            .is_some_and(|slot| matches!(slot, inventory::ContainerSlot::Storage(_)));
        helper(|helper| {
            helper.click(if over_storage {
                Button::SortStorage
            } else {
                Button::Sort
            });
        });
    }
}

mod_api::export_player_mod!(TurboHelfer);

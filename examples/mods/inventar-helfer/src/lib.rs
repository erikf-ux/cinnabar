//! Inventar-Helfer: sorts the inventory and chests, rebuilds saved layouts with one click,
//! moves items with the wheel and by dragging, zooms and lights up the dark. A menu switches
//! each of them.
//!
//! Every change to the inventory is a click the game checks like the player's own. What to
//! click is worked out in [`arrange`] and [`job`]; this file connects them to the game.

pub mod arrange;
pub mod buttons;
pub mod job;
pub mod menu;
pub mod model;
pub mod presets;
pub mod sorts;
#[cfg(test)]
mod testing;
pub mod zoom;

use buttons::{Button, Page, Row, Tone};
use job::{Job, Progress, Work};
use menu::{Bind, Outcome};
use mod_api::{
    PlayerMod,
    player_mod::{
        ScreenLayout, Stack as HoveredStack,
        cinnabar::{
            extension::{
                budget, camera, environment, input, inventory, panel, screen, server_policy,
                settings as file, touch,
            },
            server_experience::ui::Value,
            session::items,
        },
    },
};
use model::{Key, Press, Slot, Stack, View};
use presets::{MAX_PRESETS, MAX_SPEED, Preset, Settings, SortBy};
use std::{cell::RefCell, collections::BTreeMap};
use zoom::Zoom;

mod declared {
    experience_sdk::include_declarations!();
}

/// Seconds a message stays below the buttons.
const MESSAGE_SECONDS: f64 = 4.0;
/// Items one turn of the wheel moves at most.
const MAX_WHEEL_ITEMS: f32 = 8.0;
/// The column's widest and narrowest useful width, and what it keeps from the inventory.
const WIDE: f64 = 92.0;
const NARROW: f64 = 40.0;
const MARGIN: f64 = 4.0;

/// Frames the mouse may be between two slots of one swipe.
const GAP_FRAMES: u32 = 3;

/// What a frame keeps back while it asks for names: over half of its allowance.
const LEARN_FUEL: u64 = 600_000;

/// The touch buttons, by the names their places are saved under.
const MENU_BUTTON: &str = "inventar_helfer-menu";
const ZOOM_BUTTON: &str = "inventar_helfer-zoom";

/// Sorts by the game's own names and creative categories.
#[derive(Default)]
struct Names {
    sort_by: SortBy,
    known: RefCell<BTreeMap<Key, (u32, String, String)>>,
}

impl Names {
    /// The creative tab, the group in it and the name shown for `key`.
    fn of(&self, key: &Key) -> (u32, String, String) {
        if let Some(known) = self.known.borrow().get(key) {
            return known.clone();
        }
        let item = items::lookup(&items::ItemKey {
            identifier: key.identifier.clone(),
            aux: key.aux,
        });
        let facts = match item {
            Ok(Some(item)) => (
                match item.category {
                    Some(items::Category::Equipment) => 0,
                    Some(items::Category::Construction) => 1,
                    Some(items::Category::Nature) => 2,
                    Some(items::Category::Items) => 3,
                    Some(items::Category::CommandOnly) | None => 4,
                },
                item.group.unwrap_or_default(),
                item.name.to_lowercase(),
            ),
            _ => (4, String::new(), key.identifier.clone()),
        };
        self.known.borrow_mut().insert(key.clone(), facts.clone());
        facts
    }
}

impl Names {
    /// Asks for the names of everything in `view`, as many as this frame has time for. Whether
    /// all are known.
    fn learn(&self, view: &View) -> bool {
        view.slots.values().flatten().all(|stack| {
            let time = budget::remaining_fuel() > LEARN_FUEL;
            if time {
                self.of(&stack.key);
            }
            time
        })
    }
}

impl arrange::Order for Names {
    fn rank(&self, key: &Key, total: u32) -> (u32, String) {
        let (category, group, name) = self.of(key);
        match self.sort_by {
            SortBy::Category => (category, format!("{group}\n{name}")),
            SortBy::Name => (0, name),
            SortBy::Count => (u32::MAX - total, name),
        }
    }
}

#[derive(Default)]
struct Helper {
    settings: Settings,
    names: Names,
    /// Whether a container screen is up, and whether it was drawn with a chest.
    open: bool,
    storage: bool,
    /// The width the buttons have beside it.
    width: f64,
    page: Page,
    rows: Vec<Button>,
    /// A button or key waiting for the next frame, which has the time to answer it.
    asked: Option<Button>,
    job: Option<Job>,
    /// When a slowed-down job may click again.
    next_click: f64,
    /// The slot a Shift drag last came over, and for how many frames it is off every slot.
    dragged: Option<Slot>,
    off_slots: u32,
    dragging: bool,
    wheel: f32,
    message_until: Option<f64>,
    zoom: Zoom,
    /// Zoom kept on by its touch button.
    zoom_tapped: bool,
    /// Whether the brightness this mod set is up.
    lit: bool,
    /// The key the open menu waits for.
    capture: Option<Bind>,
    /// The menu changed settings that are not in the file yet.
    unsaved: bool,
    policy: u64,
    zoom_denied: bool,
    light_denied: bool,
    /// The player left the brightness permission off.
    light_refused: bool,
}

thread_local! {
    static HELPER: RefCell<Helper> = RefCell::default();
}

fn helper(act: impl FnOnce(&mut Helper)) {
    HELPER.with_borrow_mut(act);
}

fn slot(slot: inventory::ContainerSlot) -> Slot {
    match slot {
        inventory::ContainerSlot::Player(slot) => Slot::Player(slot),
        inventory::ContainerSlot::Storage(slot) => Slot::Storage(slot),
    }
}

fn stack(stack: inventory::ContainerStack) -> Stack {
    Stack {
        kind: stack.kind,
        key: Key {
            identifier: stack.key.identifier,
            aux: stack.key.aux,
        },
        count: stack.count,
        max: stack.max_count,
    }
}

fn read_view() -> Option<View> {
    let screen = inventory::read_container().ok()??;
    Some(View {
        slots: screen
            .cells
            .into_iter()
            .filter(|cell| cell.known)
            .map(|cell| (slot(cell.slot), cell.stack.map(stack)))
            .collect(),
        held: screen.held.map(stack),
        settled: screen.settled,
    })
}

fn press(at: Slot, how: Press) -> bool {
    let at = match at {
        Slot::Player(slot) => inventory::ContainerSlot::Player(slot),
        Slot::Storage(slot) => inventory::ContainerSlot::Storage(slot),
    };
    let how = match how {
        Press::Primary => inventory::SlotPress::Primary,
        Press::Secondary => inventory::SlotPress::Secondary,
        Press::QuickMove => inventory::SlotPress::QuickMove,
    };
    inventory::press_slot(at, how).is_ok()
}

fn set(name: &str, value: Value) {
    let _ = screen::set_value(name, &value);
}

impl Helper {
    fn frame(&mut self) {
        self.controls_frame();
        if self
            .message_until
            .is_some_and(|end| screen::elapsed_seconds() > end)
        {
            self.message_until = None;
            set("#status_visible", Value::Boolean(false));
        }
        if self.open {
            self.inventory_frame();
        }
    }

    /// Keys, the menu, zoom and brightness.
    fn controls_frame(&mut self) {
        self.read_policy();
        let keys = &self.settings;
        let selection = input::Selection {
            // Choosing a key has to see them all.
            keys_pressed: self
                .capture
                .is_none()
                .then(|| vec![keys.key_light.clone(), keys.key_menu.clone()]),
            keys_held: Some(vec![keys.key_zoom.clone()]),
            keys_admitted: Some(Vec::new()),
            events: true,
        };
        let Ok(controls) = input::read_selected_controls(&selection) else {
            return;
        };
        let taps = touch::read_presses().unwrap_or_default();
        let tapped = |id: &str| taps.iter().any(|tap| tap == id);
        let playing = controls.focused && controls.gameplay;
        let pressed = |key: &str| controls.keys_pressed.iter().any(|pressed| pressed == key);
        // A slider being dragged changes every frame; the file waits until it rests.
        if self.unsaved && controls.events.is_empty() {
            self.unsaved = false;
            self.save();
        }
        if controls.panel_open {
            self.menu_frame(&controls);
        } else {
            self.capture = None;
            if playing && (pressed(&self.settings.key_menu) || tapped(MENU_BUTTON)) {
                self.show_menu();
                let _ = panel::open();
            } else if playing && pressed(&self.settings.key_light) {
                self.settings.light = !self.settings.light;
                self.save();
            }
        }
        if tapped(ZOOM_BUTTON) {
            self.zoom_tapped = !self.zoom_tapped;
        }
        self.light();
        if !playing || self.zoom_denied || !self.settings.zoom {
            self.zoom.reset();
            return;
        }
        let held = !controls.keys_held.is_empty();
        let zoomed = held || self.zoom_tapped;
        if !zoomed && self.zoom.is_idle() {
            return;
        }
        let notches = if held {
            input::read_scroll().map_or(0.0, |scroll| scroll.line_y + scroll.pixel_y / 16.0)
        } else {
            0.0
        };
        let level = self.settings.zoom_level;
        if let Some(scale) = self.zoom.frame(zoomed, level, notches, controls.seconds) {
            let _ = camera::set_view_scale(scale, scale);
        }
    }

    /// Follows what the server forbids; the player's own switches stay as they are.
    fn read_policy(&mut self) {
        let revision = server_policy::revision();
        if revision == self.policy {
            return;
        }
        self.policy = revision;
        let policy = server_policy::read();
        let denied = |name: &str| {
            let feature = format!("cinnabar:{name}");
            policy.disabled_modules.iter().any(|id| id == name)
                || policy.disabled_features.contains(&feature)
        };
        self.zoom_denied = denied("zoom");
        self.light_denied = denied("fullbright") || denied("gamma");
    }

    /// Shows the chosen brightness, or gives the game's own back once.
    fn light(&mut self) {
        let wanted = self.settings.light && !self.light_denied;
        if wanted {
            // Set every frame: another dimension starts without it.
            self.lit = environment::set_gamma(Some(self.settings.gamma)).is_ok();
            self.light_refused = !self.lit;
        } else if self.lit {
            let _ = environment::set_gamma(None);
            self.lit = false;
        }
    }

    /// Answers the open menu's clicks and the key it waits for.
    fn menu_frame(&mut self, controls: &input::Controls) {
        let mut changed = false;
        if let Some(bind) = self.capture
            && let Some(key) = controls
                .keys_pressed
                .iter()
                .find(|key| !key.starts_with("Mouse"))
        {
            menu::rebind(&mut self.settings, bind, key);
            self.capture = None;
            changed = true;
        } else if controls.keys_pressed.contains(&self.settings.key_menu)
            && !input::read_native_editing().unwrap_or(false)
        {
            let _ = panel::close();
            return;
        }
        for event in &controls.events {
            match menu::change(&mut self.settings, &event.id, event.value) {
                Outcome::Changed => {
                    self.capture = None;
                    changed = true;
                }
                Outcome::Capture(bind) => {
                    self.capture = Some(bind);
                    self.show_menu();
                }
                Outcome::Nothing => {}
            }
        }
        if changed {
            self.unsaved = true;
            self.offer();
            self.show_menu();
        }
    }

    fn show_menu(&mut self) {
        let note = if self.capture.is_some() {
            "Neue Taste drücken, Esc bricht ab"
        } else if self.light_denied {
            "Dieser Server erlaubt kein Fullbright"
        } else if self.zoom_denied {
            "Dieser Server erlaubt keinen Zoom"
        } else if self.light_refused {
            "Fullbright braucht sein Recht: Settings, Mods"
        } else {
            "Esc schließt das Menü"
        };
        let _ = panel::update_content(&menu::update(&self.settings, self.capture, note));
    }

    /// Puts up the buttons and claims that belong to the switched-on features.
    fn offer(&mut self) {
        let overlay = self
            .settings
            .buttons
            .then_some(declared::templates::OVERLAY);
        let _ = screen::set_overlay(overlay);
        // The wheel must not also change the hotbar slot while zooming.
        let zoom = self.settings.zoom;
        let claim = zoom.then(|| self.settings.key_zoom.clone());
        let _ = input::reserve_scroll(&Vec::from_iter(claim));
        self.zoom_tapped &= zoom;
        let button = |id: &str, label: &str, y| touch::Button {
            id: id.to_owned(),
            label: label.to_owned(),
            anchor: touch::Anchor::Left,
            offset: touch::Point { x: 4.0, y },
            size: touch::Point { x: 40.0, y: 20.0 },
        };
        let mut buttons = vec![button(MENU_BUTTON, "Menü", -40.0)];
        if zoom {
            buttons.push(button(ZOOM_BUTTON, "Zoom", -16.0));
        }
        let _ = touch::set_buttons(&buttons);
    }

    fn inventory_frame(&mut self) {
        let pointer = inventory::read_container_pointer().ok().flatten();
        // Where a Shift drag came from and got to in this frame.
        let mut swipe = None;
        if let Some(pointer) = &pointer {
            let at = pointer.slot.map(slot);
            if pointer.primary_held && pointer.shift {
                // The game already moved the slot the drag began on.
                if self.settings.drag && self.dragging && at.is_some() && at != self.dragged {
                    swipe = at.map(|to| (self.dragged, to));
                }
                self.dragging = true;
                self.off_slots = if at.is_some() { 0 } else { self.off_slots + 1 };
                // Past the gap between two slots the drag went around, not across.
                let near = self.dragged.filter(|_| self.off_slots <= GAP_FRAMES);
                self.dragged = at.or(near);
            } else {
                self.dragging = false;
                self.dragged = None;
            }
            if self.settings.wheel && at.is_some() && !pointer.ctrl {
                self.wheel = (self.wheel + pointer.wheel).clamp(-MAX_WHEEL_ITEMS, MAX_WHEEL_ITEMS);
            } else {
                self.wheel = 0.0;
            }
        }
        let turned = self.wheel.abs() >= 1.0 && self.job.is_none();
        if self.asked.is_none() && self.job.is_none() && swipe.is_none() && !turned {
            return;
        }
        let Some(view) = read_view() else {
            self.stop();
            return;
        };
        if let Some(button) = self.asked.take() {
            self.start(button, &view);
        }
        if let Some((from, to)) = swipe {
            let crossed = from.map_or_else(|| vec![to], |from| view.swept(from, to));
            let full = crossed
                .into_iter()
                .filter(|slot| view.stack(*slot).is_some());
            match self.job.as_mut().map(|job| &mut job.work) {
                Some(Work::Swipe(slots)) => slots.extend(full),
                Some(_) => {}
                None if view.held.is_none() => {
                    self.job = Some(Job::new(Work::Swipe(full.collect())));
                }
                None => {}
            }
        }
        if self.job.is_none()
            && self.wheel.abs() >= 1.0
            && let Some(at) = pointer.and_then(|pointer| pointer.slot).map(slot)
        {
            let amount = self.wheel.abs() as u16;
            let pull = self.wheel > 0.0;
            self.wheel = 0.0;
            self.job = job::single_items(&view, at, pull, amount).map(Job::new);
        }
        self.work(&view);
    }

    /// One frame of the running job.
    fn work(&mut self, view: &View) {
        let Some(job) = &mut self.job else {
            return;
        };
        if !job.is_planned() && !self.names.learn(view) {
            return;
        }
        // Wheel and swipe are as fast as the hand; only what a button starts keeps a pace.
        let speed = self.settings.speed;
        let paced = speed < MAX_SPEED && !matches!(job.work, Work::Script(_) | Work::Swipe(_));
        let now = screen::elapsed_seconds();
        let due = !paced || now >= self.next_click;
        let start = budget::remaining_fuel();
        // A second click has to fit into what the first left of the frame's allowance.
        let may = |made| match made {
            0 => due,
            _ => !paced && budget::remaining_fuel() > (start - budget::remaining_fuel()) * 2,
        };
        let next_click = &mut self.next_click;
        let progress = job.step(view, &self.names, &may, &mut |slot, how| {
            *next_click = now + 1.0 / f64::from(speed);
            press(slot, how)
        });
        match progress {
            Progress::Working => {}
            Progress::Done => self.job = None,
            Progress::GaveUp => {
                self.job = job::put_down(view)
                    .filter(|_| !matches!(job.work, Work::Script(_)))
                    .map(Job::new);
                self.say("Nicht fertig geworden");
            }
        }
    }

    fn stop(&mut self) {
        self.job = None;
        self.asked = None;
        self.wheel = 0.0;
    }

    /// Answers a button with the screen at hand.
    fn start(&mut self, button: Button, view: &View) {
        let work = match button {
            Button::Sort => Some(Work::Sort(job::main_inventory())),
            Button::SortStorage => Some(Work::Sort(job::storage(view))),
            Button::PutAll => Some(job::send(view, &job::main_inventory(), false)),
            Button::PutMatching => Some(job::send(view, &job::main_inventory(), true)),
            Button::TakeAll => Some(job::send(view, &job::storage(view), false)),
            Button::Apply(index) => self.settings.presets.get(index).cloned().map(Work::Arrange),
            Button::Save => {
                self.save_layout(None, view);
                None
            }
            Button::Overwrite(index) => {
                self.save_layout(Some(index), view);
                None
            }
            Button::SortBy | Button::Edit | Button::Pick(_) | Button::Delete(_) | Button::Back => {
                None
            }
        };
        let Some(work) = work else {
            return;
        };
        if view.held.is_some() {
            self.say("Erst die Hand leeren");
            return;
        }
        self.names.sort_by = self.settings.sort_by;
        self.job = Some(Job::new(work));
    }

    /// Stores the current inventory as preset `index`, or as a new one.
    fn save_layout(&mut self, index: Option<usize>, view: &View) {
        let name = match index {
            Some(index) => match self.settings.presets.get(index) {
                Some(preset) => preset.name.clone(),
                None => return,
            },
            None => self.settings.free_name(),
        };
        let preset = Preset::of(name, view);
        if preset.is_empty() {
            self.say("Inventar ist leer");
            return;
        }
        match index {
            Some(index) => self.settings.presets[index] = preset,
            None if self.settings.presets.len() < MAX_PRESETS => {
                self.settings.presets.push(preset);
            }
            None => return,
        }
        self.save();
        self.say("Gespeichert");
        self.page = Page::Main;
        self.draw();
    }

    fn save(&mut self) {
        if file::save(&self.settings.json()).is_err() {
            self.say("Speichern nicht erlaubt");
        }
    }

    /// A click on a button: menus answer at once, the rest in the next frame.
    fn click(&mut self, button: Button) {
        match button {
            Button::SortBy => {
                self.settings.sort_by = self.settings.sort_by.next();
                self.save();
            }
            Button::Edit => self.page = Page::Presets,
            Button::Pick(index) => {
                if let Some(preset) = self.settings.presets.get(index) {
                    self.page = Page::Preset(index);
                    let _ = screen::set_text(declared::actions::NAME, &preset.name);
                }
            }
            Button::Delete(index) => {
                if index < self.settings.presets.len() {
                    self.settings.presets.remove(index);
                    self.save();
                }
                self.page = Page::Main;
            }
            Button::Back => self.page = Page::Main,
            _ => {
                // A second click while work is under way stops it.
                if self.job.take().is_none() {
                    self.asked = Some(button);
                }
                return;
            }
        }
        self.draw();
    }

    fn rename(&mut self, text: &str) {
        let Page::Preset(index) = self.page else {
            return;
        };
        if let (Some(name), Some(preset)) = (
            presets::clean_name(text),
            self.settings.presets.get_mut(index),
        ) {
            preset.name = name;
            self.save();
        }
    }

    fn say(&mut self, message: &str) {
        self.message_until = Some(screen::elapsed_seconds() + MESSAGE_SECONDS);
        set("#status", Value::Text(message.to_owned()));
        set("#status_visible", Value::Boolean(true));
    }

    /// Follows the screen: where the column fits and which buttons it needs.
    fn screen_changed(&mut self, layout: Option<ScreenLayout>) {
        let Some(layout) = layout else {
            self.open = false;
            self.stop();
            self.page = Page::Main;
            self.dragging = false;
            return;
        };
        self.open = true;
        self.storage = layout.screen.starts_with("chest.")
            || read_view().is_some_and(|view| view.has_storage());
        let (left, width) = column(&layout);
        self.width = width;
        set("#column_left", Value::Number(left));
        set("#column_width", Value::Number(width));
        self.draw();
    }

    fn draw(&mut self) {
        let rows = buttons::rows(self.page, &self.settings, self.storage, self.width);
        self.rows = rows.iter().map(|row| row.button).collect();
        let json: Vec<_> = rows.iter().map(row_json).collect();
        let json = serde_json::to_vec(&json).unwrap_or_default();
        let _ = screen::set_collection("buttons", &json);
        set(
            "#name_visible",
            Value::Boolean(matches!(self.page, Page::Preset(_))),
        );
    }
}

fn row_json(row: &Row) -> serde_json::Value {
    let tone = |tone| serde_json::json!({"type": "bool", "value": row.tone == tone});
    serde_json::json!({
        "#label": {"type": "text", "value": row.label},
        "#action": tone(Tone::Action),
        "#preset": tone(Tone::Preset),
        "#quiet": tone(Tone::Quiet),
        "#danger": tone(Tone::Danger),
    })
}

/// Where the buttons go: right of the inventory, or left of it when only there is room.
fn column(layout: &ScreenLayout) -> (f64, f64) {
    let gui = &layout.gui;
    let right = gui.x + gui.width + MARGIN;
    // Status effects and open tabs keep their place beside the inventory.
    let reach = |from: f64, to: f64| {
        layout
            .exclusions
            .iter()
            .filter(|area| area.y + area.height > layout.size.height * 0.2)
            .filter(|area| area.x < to && area.x + area.width > from)
            .map(|area| area.width + MARGIN)
            .fold(to - from, |room, taken| room - taken)
    };
    let room_right = reach(right, layout.size.width - 2.0);
    let room_left = reach(2.0, gui.x - MARGIN);
    if room_right >= NARROW || room_right >= room_left {
        let width = room_right.clamp(NARROW, WIDE);
        (
            layout.size.width - 2.0 - width - (room_right - width).max(0.0),
            width,
        )
    } else {
        let width = room_left.clamp(NARROW, WIDE);
        ((gui.x - MARGIN - width).max(0.0), width)
    }
}

struct InventarHelfer;

impl PlayerMod for InventarHelfer {
    fn init() {
        helper(|helper| {
            helper.settings =
                file::load().map_or_else(|_| Settings::default(), |json| Settings::parse(&json));
            helper.offer();
            // The drawing is long; it goes over once, where there is time.
            let _ = panel::set_content(&menu::content(&helper.settings));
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

mod_api::export_player_mod!(InventarHelfer);

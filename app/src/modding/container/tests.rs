use super::*;
use client_ui::test_support::inventory_session;
use mod_host::{InventoryRequest, ModEvent, ModGrants, ModHost, SourceKind};
use mod_ui::PanelUiOwner;
use protocol::{ContainerIdentity, ContainerOpenEvent, InventoryContentEvent, InventoryEvent};
use protocol::{ItemRegistryEvent, NetworkItemStack};
use server_experience::screen::{GuiSize, Rect, ScreenLayout, Value};
use std::collections::BTreeMap;

/// A packed Turbo-Helfer; its tests skip without one.
const HELPER_ENV: &str = "CINNABAR_TEST_INVENTORY_HELPER";

fn item(identifier: &str, count: u16, id: i32) -> NetworkItemStack {
    let registry = protocol::vanilla_item_registry();
    let entry = registry
        .iter()
        .find(|entry| entry.identifier.as_ref() == identifier)
        .unwrap();
    NetworkItemStack {
        network_id: entry.network_id,
        count,
        stack_network_id: id,
        ..NetworkItemStack::empty()
    }
}

/// An open chest over a full, unsorted inventory.
fn chest() -> (player_state::PlayerState, UiRuntime) {
    const ITEMS: [(&str, u16); 6] = [
        ("minecraft:stone", 23),
        ("minecraft:diamond_sword", 1),
        ("minecraft:dirt", 64),
        ("minecraft:ender_pearl", 5),
        ("minecraft:bread", 40),
        ("minecraft:iron_pickaxe", 1),
    ];
    let mut player = player_state::PlayerState::new(1);
    let mut ui = inventory_session(&mut player);
    let ledger = player.inventory.ledger_mut();
    ledger.apply_registry(&ItemRegistryEvent {
        entries: protocol::vanilla_item_registry(),
    });
    let slots = |count: usize, first: i32| -> std::sync::Arc<[NetworkItemStack]> {
        (0..count)
            .map(|slot| {
                let (name, count) = ITEMS[slot * 7 % 11 % ITEMS.len()];
                item(name, count, first + slot as i32)
            })
            .collect()
    };
    let window = ContainerIdentity::window(7);
    for (sequence, event) in [
        InventoryEvent::Content(InventoryContentEvent {
            container: ContainerIdentity::window(0),
            slots: slots(36, 1),
            storage_item: NetworkItemStack::empty(),
        }),
        InventoryEvent::Open(ContainerOpenEvent {
            container: window,
            window_type: protocol::WINDOW_TYPE_CONTAINER,
            position: [0, 64, 0],
            runtime_entity_id: -1,
        }),
        InventoryEvent::Content(InventoryContentEvent {
            container: ContainerIdentity {
                slot_type: Some(protocol::CONTAINER_NAME_LEVEL_ENTITY),
                ..window
            },
            slots: slots(27, 100),
            storage_item: NetworkItemStack::empty(),
        }),
    ]
    .into_iter()
    .enumerate()
    {
        ui.enqueue_inventory_event(&mut player, 1, sequence as u64 + 1, event)
            .unwrap();
    }
    ui.drain_pending_inventory(&mut player);
    assert!(ui.inventory_open());
    (player, ui)
}

fn contents(screen: &mod_host::ContainerSnapshot) -> BTreeMap<u32, u32> {
    let mut counts = BTreeMap::new();
    let stacks = screen.cells.iter().filter_map(|cell| cell.stack.as_ref());
    for stack in stacks.chain(&screen.held) {
        *counts.entry(stack.kind).or_default() += u32::from(stack.count);
    }
    counts
}

/// The packed helper over the real inventory ledger, one frame at a time.
struct Game {
    host: ModHost,
    player: player_state::PlayerState,
    ui: UiRuntime,
    kinds: ItemKinds,
    /// Where the component's settings lie.
    dir: std::path::PathBuf,
}

impl Game {
    fn new() -> Option<Self> {
        // Settings go beside the component, so it needs a folder of its own.
        Self::load(tempfile::tempdir().unwrap().keep())
    }

    /// The game started again over the same settings.
    fn restarted(self) -> Self {
        let dir = self.dir.clone();
        drop(self);
        Self::load(dir).unwrap()
    }

    fn load(dir: std::path::PathBuf) -> Option<Self> {
        let path = std::env::var_os(HELPER_ENV)?;
        let bytes = std::fs::read(&path).unwrap();
        assert_eq!(SourceKind::of(&bytes), SourceKind::Component);
        mod_host::validate_source(&bytes).unwrap();
        let declared = mod_host::declarations_snapshot(&bytes).unwrap();
        let grants: ModGrants = declared.requested.unwrap().unwrap();
        let mut host =
            ModHost::load_snapshot_with_grants(&dir.join("helper.wasm"), &bytes, grants).unwrap();
        assert!(
            host.package()
                .is_some_and(|package| package.id == "turbo_helfer")
        );
        let (player, ui) = chest();
        let screen = ScreenLayout {
            screen: "chest.small_chest_screen".into(),
            size: GuiSize {
                width: 480.0,
                height: 270.0,
                scale: 3.0,
            },
            gui: Rect {
                x: 152.0,
                y: 50.0,
                width: 176.0,
                height: 170.0,
            },
            exclusions: Vec::new(),
            view: None,
        };
        let mut kinds = ItemKinds::default();
        host.set_container(snapshot(&mut kinds, &player, &ui).map(Arc::new), None);
        host.dispatch(vec![ModEvent::ScreenChanged(Some(screen))])
            .unwrap();
        Some(Self {
            host,
            player,
            ui,
            kinds,
            dir,
        })
    }

    /// One frame without a container: `pressed` keys and menu `events` go in, the brightness
    /// the helper asks for comes out.
    fn play(&mut self, pressed: &[&str], events: Vec<mod_host::ControlEvent>) -> Option<f32> {
        let open = self.host.panel_open();
        let controls = mod_host::ControlFrame {
            seconds: 1.0 / 60.0,
            focused: true,
            gameplay: !open,
            panel_open: open,
            keys_pressed: pressed.iter().map(|key| (*key).to_owned()).collect(),
            events,
            ..mod_host::empty_controls()
        };
        self.host
            .frame_with_controls(false, None, controls)
            .unwrap();
        assert!(self.host.is_active());
        // Far from the limit, so nothing the menu does ever costs the mod a frame.
        assert!(self.host.last_fuel_used() < mod_host::FRAME_FUEL / 2);
        self.host.gamma()
    }

    /// Lets the menu rest until what it changed is saved and applied.
    fn settle(&mut self) {
        for _ in 0..30 {
            self.play(&[], Vec::new());
        }
    }

    fn view(&mut self) -> mod_host::ContainerSnapshot {
        snapshot(&mut self.kinds, &self.player, &self.ui).unwrap()
    }

    fn labels(&self) -> Vec<String> {
        self.host.screens().data.collections["buttons"]
            .iter()
            .map(|row| match &row["#label"] {
                Value::Text(label) => label.clone(),
                other => panic!("{other:?}"),
            })
            .collect()
    }

    fn click(&mut self, label: &str) {
        let index = self.labels().iter().position(|known| known == label);
        let index = index.unwrap_or_else(|| panic!("{label} in {:?}", self.labels()));
        self.host
            .dispatch(vec![ModEvent::Action {
                id: "turbo_helfer.button".into(),
                index: Some(index as u32),
            }])
            .unwrap();
    }

    /// Runs `frames` frames and returns how many presses they made.
    fn frames(&mut self, frames: usize, pointer: Option<ContainerPointer>) -> usize {
        let mut presses = 0;
        for _ in 0..frames {
            let screen = Arc::new(self.view());
            self.host.set_container(Some(screen), pointer);
            self.host.frame(false).unwrap();
            assert!(self.host.is_active());
            // Well below the limit: past it the helper would hang on the same frame for good.
            assert!(self.host.last_fuel_used() < mod_host::FRAME_FUEL / 4 * 3);
            for request in self.host.take_inventory_requests() {
                let InventoryRequest::PressSlot { slot, press } = request else {
                    panic!("{request:?}");
                };
                let result = super::super::inventory::press_slot(
                    slot,
                    press,
                    &mut self.player,
                    &mut self.ui,
                );
                // Only a quick move may find no room; every other press is planned to work.
                assert!(
                    result.is_ok() || press == mod_host::SlotPress::QuickMove,
                    "{slot:?} {press:?} {result:?}"
                );
                presses += 1;
            }
        }
        presses
    }

    fn names(&mut self, from: usize, to: usize) -> Vec<Option<(String, u16)>> {
        self.view().cells[from..to]
            .iter()
            .map(|cell| {
                cell.stack
                    .as_ref()
                    .map(|stack| (stack.identifier.to_string(), stack.count))
            })
            .collect()
    }
}

/// Every button works on the real ledger without losing an item, waiting for no answer.
#[test]
fn the_packed_helper_sorts_saves_and_rebuilds_a_real_inventory() {
    let Some(mut game) = Game::new() else {
        eprintln!("skipping: set {HELPER_ENV} to a packed Turbo-Helfer");
        return;
    };
    let before = contents(&game.view());
    let hotbar = game.names(0, 9);
    assert_eq!(game.frames(5, None), 0);

    game.click("Kiste sortieren");
    assert!(game.frames(120, None) > 5);
    game.click("Sortieren");
    assert!(game.frames(120, None) > 5);
    assert_eq!(contents(&game.view()), before);
    assert_eq!(game.names(0, 9), hotbar);
    assert!(game.view().held.is_none());
    for (from, to) in [(9, 36), (36, 63)] {
        let sorted = game.names(from, to);
        // Every item lies in one run of full stacks and at most one rest, before the gap.
        let filled = sorted.iter().take_while(|slot| slot.is_some()).count();
        assert!(sorted[filled..].iter().all(Option::is_none), "{sorted:?}");
        let mut runs: Vec<&str> = Vec::new();
        for (name, _) in sorted.iter().flatten() {
            if runs.last() != Some(&name.as_str()) {
                assert!(!runs.contains(&name.as_str()), "{sorted:?}");
                runs.push(name);
            }
        }
    }
    game.click("Kiste sortieren");
    assert_eq!(game.frames(10, None), 0);

    // Save this layout, stir the inventory, and get it back.
    game.click("+ Preset");
    game.frames(2, None);
    assert!(game.labels().contains(&"Preset 1".into()));
    let saved = game.names(0, 36);
    let presses = [(9, 0), (20, 3), (12, 8), (30, 25)];
    for (from, to) in presses {
        for slot in [from, to, from] {
            // Two empty slots in a row press nothing.
            let _ = super::super::inventory::press_slot(
                ContainerSlot::Player(slot),
                mod_host::SlotPress::Primary,
                &mut game.player,
                &mut game.ui,
            );
        }
    }
    let view = game.view();
    if view.held.is_some() {
        let empty = view
            .cells
            .iter()
            .find(|cell| cell.stack.is_none())
            .unwrap()
            .slot;
        super::super::inventory::press_slot(
            empty,
            mod_host::SlotPress::Primary,
            &mut game.player,
            &mut game.ui,
        )
        .unwrap();
    }
    assert_ne!(game.names(0, 36), saved);
    game.click("Preset 1");
    assert!(game.frames(120, None) > 3);
    let name = |slot: &Option<(String, u16)>| slot.as_ref().map(|(name, _)| name.clone());
    let rebuilt = game.names(0, 36);
    // Stacks are filled up on the way, so a saved slot may end up without its rest.
    for (now, then) in rebuilt.iter().map(name).zip(saved.iter().map(name)) {
        assert!(now.is_none() || now == then, "{now:?} {then:?}");
    }
    assert!(rebuilt.iter().flatten().count() + 4 >= saved.iter().flatten().count());
    assert_eq!(contents(&game.view()), before);

    // Everything out of the chest that fits, by quick moves.
    game.click("Passendes rein");
    game.frames(200, None);
    assert_eq!(contents(&game.view()), before);
    assert!(game.view().held.is_none());
}

/// The buttons lie beside the inventory, inside the window, and a press reaches them.
#[test]
fn the_packed_helper_draws_its_buttons_beside_the_inventory() {
    let Some(mut game) = Game::new() else {
        return;
    };
    game.click("+ Preset");
    game.frames(2, None);
    let size = [1280, 800];
    let mut presentation = client_ui::test_support::undrawn_container();
    for picture in ["wide", "narrow", "edit"] {
        let mut draw = |game: &Game| {
            super::super::screens::publish(&game.host, &mut presentation);
            let scale = ui::DpiScale::new(1.0).unwrap();
            let image = presentation
                .build(&game.player, &game.ui, 0, size, scale)
                .unwrap();
            let layout = presentation.mod_ui().mod_screen_layout().cloned().unwrap();
            (image, layout)
        };
        let mut layout = draw(&game).1;
        if picture == "narrow" {
            layout.gui.width = layout.size.width - layout.gui.x - 50.0;
        }
        game.host
            .dispatch(vec![ModEvent::ScreenChanged(Some(layout.clone()))])
            .unwrap();
        if picture == "edit" {
            game.click("Bearbeiten");
            game.click("Preset 1");
            game.host
                .dispatch(vec![ModEvent::TextChanged {
                    control: "turbo_helfer.name".into(),
                    text: "PvP".into(),
                }])
                .unwrap();
        } else {
            let long = game.labels().contains(&"Kiste sortieren".into());
            assert_eq!(long, picture == "wide");
        }
        // The edit box takes the preset's name once it was laid out.
        draw(&game);
        let (image, _) = draw(&game);
        client_ui::test_support::write_snapshot(&image, picture);
        let overlay = presentation.mod_ui().mod_screens_overlay_frame().unwrap();
        let buttons: Vec<_> = overlay
            .hits
            .iter()
            .filter(|hit| hit.pressed.as_deref() == Some("turbo_helfer.button"))
            .collect();
        assert_eq!(buttons.len(), game.labels().len());
        for button in buttons {
            let rect = button.rect;
            assert!(
                rect.x >= layout.gui.x + layout.gui.width,
                "{rect:?} {layout:?}"
            );
            assert!(rect.x + rect.w <= layout.size.width && rect.y >= 0.0);
            assert!(rect.y + rect.h <= layout.size.height);
        }
    }
    game.click("Zurück");
    assert!(game.labels().contains(&"PvP".into()));
    game.click("Bearbeiten");
    game.click("PvP");
    game.click("Löschen");
    assert!(!game.labels().contains(&"PvP".into()));
}

/// The wheel takes single items across; a Shift drag sends whole stacks.
#[test]
fn the_packed_helper_follows_the_mouse() {
    let Some(mut game) = Game::new() else {
        return;
    };
    game.click("Kiste sortieren");
    game.frames(120, None);
    let before = contents(&game.view());
    let find = |game: &mut Game, name: &str| {
        let view = game.view();
        let cell = view.cells.iter().find(|cell| {
            matches!(cell.slot, ContainerSlot::Player(_))
                && cell
                    .stack
                    .as_ref()
                    .is_some_and(|stack| &*stack.identifier == name)
        });
        cell.unwrap().slot
    };
    let count = |game: &mut Game, slot: ContainerSlot| {
        let view = game.view();
        let cell = view.cells.iter().find(|cell| cell.slot == slot).unwrap();
        cell.stack.as_ref().map_or(0, |stack| stack.count)
    };
    let pearls = find(&mut game, "minecraft:ender_pearl");
    let had = count(&mut game, pearls);
    let over = |slot, wheel| {
        Some(ContainerPointer {
            slot: Some(slot),
            wheel,
            ..ContainerPointer::default()
        })
    };
    assert_eq!(game.frames(1, over(pearls, -1.0)), 1);
    game.frames(10, over(pearls, 0.0));
    assert_eq!(count(&mut game, pearls), had - 1);
    game.frames(1, over(pearls, 1.0));
    game.frames(10, over(pearls, 0.0));
    assert_eq!(count(&mut game, pearls), had);
    assert!(game.view().held.is_none());

    let drag = |slot| {
        Some(ContainerPointer {
            slot: Some(slot),
            primary_held: true,
            shift: true,
            ..ContainerPointer::default()
        })
    };
    // The game itself moves the first slot, so the helper leaves it.
    let first = ContainerSlot::Player(0);
    assert_eq!(game.frames(3, drag(first)), 0);
    let left = count(&mut game, pearls);
    game.frames(3, drag(pearls));
    assert!(count(&mut game, pearls) < left);
    game.frames(10, over(pearls, 0.0));
    assert_eq!(contents(&game.view()), before);
}

/// Puts exactly `items` into the player's inventory, as a server sets up a round.
fn hand_out(game: &mut Game, sequence: u64, items: &[(usize, &str, u16)]) {
    let mut slots = vec![NetworkItemStack::empty(); 36];
    for (slot, name, count) in items {
        slots[*slot] = item(name, *count, 500 + *slot as i32);
    }
    let event = InventoryEvent::Content(InventoryContentEvent {
        container: ContainerIdentity::window(0),
        slots: slots.into(),
        storage_item: NetworkItemStack::empty(),
    });
    game.ui
        .enqueue_inventory_event(&mut game.player, 1, sequence, event)
        .unwrap();
    game.ui.drain_pending_inventory(&mut game.player);
}

/// A BedWars layout saved in red works for the blue team's items, at a slow pace as well.
#[test]
fn the_packed_helper_lays_out_another_teams_wool_and_the_best_sword() {
    let Some(mut game) = Game::new() else {
        return;
    };
    let saved = [
        (0, "minecraft:wooden_sword", 1),
        (1, "minecraft:red_wool", 16),
        (2, "minecraft:shears", 1),
        (3, "minecraft:wooden_pickaxe", 1),
    ];
    hand_out(&mut game, 10, &saved);
    game.click("+ Preset");
    game.frames(2, None);
    let round = [
        (0, "minecraft:blue_wool", 16),
        (1, "minecraft:wooden_sword", 1),
        (4, "minecraft:blue_wool", 40),
        (5, "minecraft:iron_sword", 1),
        (6, "minecraft:iron_pickaxe", 1),
        (7, "minecraft:shears", 1),
        (8, "minecraft:end_stone", 12),
    ];
    for (sequence, slow) in [(11, false), (12, true)] {
        hand_out(&mut game, sequence, &round);
        if slow {
            game.play(&["KeyM"], Vec::new());
            // A quarter of the way along the pace slider: about eleven clicks a second.
            let mut menu = Menu::new();
            menu.click(&mut game, "page_3", 0.5);
            menu.click(&mut game, "speed", 0.25);
            game.play(&["KeyM"], Vec::new());
        }
        game.click("Preset 1");
        let start = std::time::Instant::now();
        let mut clicks = 0;
        while start.elapsed().as_secs_f32() < if slow { 3.0 } else { 0.5 } {
            clicks += game.frames(1, None);
        }
        let took = game.names(0, 4);
        let names: Vec<_> = took
            .iter()
            .flatten()
            .map(|(name, count)| (&**name, *count))
            .collect();
        assert_eq!(
            names,
            [
                ("minecraft:iron_sword", 1),
                ("minecraft:blue_wool", 56),
                ("minecraft:shears", 1),
                ("minecraft:iron_pickaxe", 1),
            ],
            "after {clicks} clicks"
        );
    }
}

/// A fast Shift drag shows the helper only a few of the slots it crosses. All of them go into
/// the chest, and the pace set for sorting does not hold it up.
#[test]
fn the_packed_helper_swipes_whole_rows_into_the_chest() {
    let Some(mut game) = Game::new() else {
        return;
    };
    // Filling its stacks up leaves the chest room for a row.
    game.click("Kiste sortieren");
    game.frames(200, None);
    game.play(&["KeyM"], Vec::new());
    let mut menu = Menu::new();
    menu.click(&mut game, "page_3", 0.5);
    menu.click(&mut game, "speed", 0.0);
    game.play(&["KeyM"], Vec::new());
    // Different ones: a second stack of an item waits until the server has answered the first.
    let registry = protocol::vanilla_item_registry();
    let row: Vec<_> = registry
        .iter()
        .map(|entry| &*entry.identifier)
        .filter(|name| name.ends_with("_wool"))
        .zip(9..15)
        .map(|(name, slot)| (slot, name, 1))
        .collect();
    hand_out(&mut game, 10, &row);
    let drag = |slot: Option<u8>| {
        Some(ContainerPointer {
            slot: slot.map(ContainerSlot::Player),
            primary_held: true,
            shift: true,
            ..ContainerPointer::default()
        })
    };
    let mut presses = 0;
    for at in [Some(9), Some(12), None, Some(14)] {
        presses += game.frames(1, drag(at));
    }
    presses += game.frames(30, drag(Some(14)));
    // The game moved the slot the drag began on by itself.
    assert_eq!(presses, 5);
    let left = game.names(9, 15);
    assert!(
        left[0].is_some() && left[1..].iter().all(Option::is_none),
        "{left:?}"
    );
}

/// The most different items there can be stay within what a frame allows.
#[test]
fn the_packed_helper_copes_with_a_packed_inventory() {
    let Some(mut game) = Game::new() else {
        return;
    };
    let registry = protocol::vanilla_item_registry();
    let names: Vec<_> = registry
        .iter()
        .map(|entry| entry.identifier.to_string())
        .filter(|name| name.ends_with("_wool") || name.ends_with("_terracotta"))
        .take(35)
        .collect();
    let items = |turn: usize| -> Vec<(usize, &str, u16)> {
        let slot = |index: usize| (index * 13 + turn) % 35;
        names
            .iter()
            .enumerate()
            .map(|(index, name)| (slot(index), &**name, 7))
            .collect()
    };
    hand_out(&mut game, 10, &items(0));
    game.click("+ Preset");
    game.frames(2, None);
    hand_out(&mut game, 11, &items(5));
    // A double chest with something else in every slot.
    let chest = registry.iter().filter(|entry| {
        let name = &*entry.identifier;
        name.ends_with("_planks") || name.ends_with("_stairs") || name.ends_with("_slab")
    });
    let slots: Vec<_> = chest
        .take(54)
        .enumerate()
        .map(|(slot, entry)| item(&entry.identifier, 3, 700 + slot as i32))
        .collect();
    assert_eq!(slots.len(), 54);
    let event = InventoryEvent::Content(InventoryContentEvent {
        container: ContainerIdentity {
            slot_type: Some(protocol::CONTAINER_NAME_LEVEL_ENTITY),
            ..ContainerIdentity::window(7)
        },
        slots: slots.into(),
        storage_item: NetworkItemStack::empty(),
    });
    game.ui
        .enqueue_inventory_event(&mut game.player, 1, 12, event)
        .unwrap();
    game.ui.drain_pending_inventory(&mut game.player);
    assert_eq!(game.view().cells.len(), 36 + 54);
    for button in ["Preset 1", "Sortieren", "Kiste sortieren", "Preset 1"] {
        game.click(button);
        game.frames(400, None);
        assert_eq!(game.frames(5, None), 0, "{button}");
        assert!(game.view().held.is_none());
    }
}

/// Zoom shows only while the key is held in gameplay.
#[test]
fn the_packed_helper_zooms_only_in_gameplay() {
    let Some(mut game) = Game::new() else {
        return;
    };
    let mut frame = |held: bool, gameplay: bool| {
        let mut controls = mod_host::empty_controls();
        controls.seconds = 1.0 / 60.0;
        controls.focused = true;
        controls.gameplay = gameplay;
        if held {
            controls.keys_held.push("KeyC".into());
        }
        let snapshot = gameplay.then(|| mod_host::GameplaySnapshot {
            session: 1,
            dimension: 0,
            eye: mod_host::GameplayVector3 {
                x: 0.0,
                y: 65.0,
                z: 0.0,
            },
            yaw: 0.0,
            pitch: 0.0,
            attack_held: false,
            frame_seconds: 1.0 / 60.0,
        });
        game.host
            .frame_with_controls(false, snapshot, controls)
            .unwrap();
        game.host.camera_view_scale()
    };
    assert_eq!(frame(false, true), None);
    let mut shown = [1.0; 2];
    for _ in 0..60 {
        shown = frame(true, true).unwrap();
    }
    assert_eq!(shown, [0.25, 0.25]);
    assert_eq!(frame(true, false), None);
}

/// The helper's menu as the game draws it.
struct Menu {
    player: player_state::PlayerState,
    ui: UiRuntime,
    presentation: client_ui::ui_runtime::presentation::UiPresentationRuntime,
}

impl Menu {
    const SIZE: [u32; 2] = [1280, 800];

    fn new() -> Self {
        let mut player = player_state::PlayerState::new(1);
        let ui = inventory_session(&mut player);
        Self {
            player,
            ui,
            presentation: client_ui::test_support::undrawn_container(),
        }
    }

    /// Draws the panel and returns where each action is pressed, in window points.
    fn draw(&mut self, game: &Game, picture: Option<&str>) -> BTreeMap<String, [f32; 4]> {
        let mod_ui = self.presentation.mod_ui_mut();
        mod_ui
            .set_mod_panel(PanelUiOwner::Environment(0), game.host.panel())
            .unwrap();
        mod_ui.set_mod_panel_open(true);
        let scale = ui::DpiScale::new(1.0).unwrap();
        let image = self
            .presentation
            .build(&self.player, &self.ui, 0, Self::SIZE, scale)
            .unwrap();
        if let Some(picture) = picture {
            client_ui::test_support::write_snapshot(&image, picture);
        }
        let state = self.presentation.mod_ui().mod_panel_state().unwrap();
        let frame = state.frame.unwrap();
        let place = |hit: &json_ui::HitRegion| {
            let rect = &hit.rect;
            let [x, y, w, h] = [rect.x, rect.y, rect.w, rect.h].map(|v| v as f32 * frame.scale);
            [x + frame.origin[0], y + frame.origin[1], w, h]
        };
        let hits = frame.hits.iter();
        hits.filter_map(|hit| Some((hit.pressed.as_deref()?.to_owned(), place(hit))))
            .collect()
    }

    /// Clicks `share` of the way along the control `id` and returns the brightness after it.
    fn click(&mut self, game: &mut Game, id: &str, share: f32) -> Option<f32> {
        let panel = game.host.panel().unwrap();
        let control = panel.controls.iter().position(|control| control.id() == id);
        let control = control.unwrap();
        let [x, y, w, h] = self.draw(game, None)[&format!("mod.control:{control}")];
        let at = [x + w * share, y + h / 2.0];
        let mod_ui = self.presentation.mod_ui_mut();
        let events = mod_ui.mod_panel_events(at, true, true);
        mod_ui.mod_panel_events(at, false, false);
        let events = events
            .into_iter()
            .map(|event| mod_host::ControlEvent {
                id: event.id,
                value: event.value,
            })
            .collect();
        game.play(&[], events)
    }
}

/// The menu opens on its key, its switches, sliders and keys work under the mouse, and what
/// they change is still there after a restart.
#[test]
fn the_packed_helper_opens_its_menu_and_lights_up_the_dark() {
    let Some(mut game) = Game::new() else {
        return;
    };
    // A full set of presets is the most the menu ever has to save.
    for _ in 0..6 {
        game.click("+ Preset");
        game.frames(1, None);
    }
    assert_eq!(game.play(&[], Vec::new()), None);
    assert_eq!(game.play(&["KeyG"], Vec::new()), Some(1500.0));
    assert_eq!(game.play(&["KeyG"], Vec::new()), None);
    game.play(&["KeyM"], Vec::new());
    assert!(game.host.panel_open());

    let mut menu = Menu::new();
    let places = menu.draw(&game, Some("menu"));
    assert!(places.contains_key("mod.close"));
    menu.click(&mut game, "page_5", 0.5);
    menu.draw(&game, Some("menu-view"));
    assert_eq!(menu.click(&mut game, "light", 0.5), Some(1500.0));
    let half = menu.click(&mut game, "gamma", 0.5).unwrap();
    assert!((700.0..=800.0).contains(&half), "{half}");
    // The inventory buttons go and come back with their switch.
    assert!(game.host.screens().overlay.is_some());
    menu.click(&mut game, "page_3", 0.5);
    menu.draw(&game, Some("menu-inventory"));
    menu.click(&mut game, "buttons", 0.5);
    assert!(game.host.screens().overlay.is_none());
    menu.click(&mut game, "buttons", 0.5);
    // Fullbright moves to L; the menu waits for the key and takes no other action from it.
    menu.click(&mut game, "page_5", 0.5);
    menu.click(&mut game, "key_light", 0.5);
    assert!(game.host.panel().unwrap().capture_key);
    game.play(&["KeyL"], Vec::new());
    assert!(!game.host.panel().unwrap().capture_key);
    menu.draw(&game, Some("menu-changed"));
    game.play(&["KeyM"], Vec::new());
    assert!(!game.host.panel_open());

    // Closing the menu saves what was still waiting.
    game.play(&[], Vec::new());
    let mut again = game.restarted();
    assert!(again.labels().contains(&"Preset 6".into()));
    assert_eq!(again.play(&[], Vec::new()), Some(half));
    assert_eq!(again.play(&["KeyG"], Vec::new()), Some(half));
    assert_eq!(again.play(&["KeyL"], Vec::new()), None);
}

/// Every page shows its own controls inside the window, and what they choose reaches the game:
/// at once for a click, once it rests for a slider, and again after a restart.
#[test]
fn the_packed_helper_runs_the_game_at_the_chosen_performance() {
    use mod_host::performance::{Helpers, Omissions};
    let Some(mut game) = Game::new() else {
        return;
    };
    // The first start keeps the game's own picture and render distance.
    let options = *game.host.performance().unwrap();
    assert_eq!(options.omit, Omissions::empty());
    assert_eq!(options.keep, Helpers::OCCLUSION_CULLING);
    assert_eq!(options.render_distance, None);

    game.play(&["KeyM"], Vec::new());
    let mut menu = Menu::new();
    let mut seen = 0;
    for page in 0..5 {
        menu.click(&mut game, &format!("page_{page}"), 0.5);
        let places = menu.draw(&game, Some(&format!("menu-page-{page}")));
        seen += places
            .keys()
            .filter_map(|key| key.strip_prefix("mod.control:")?.parse::<usize>().ok())
            .filter(|control| *control >= 5)
            .count();
        for [x, y, w, h] in places.values() {
            assert!(*x >= 0.0 && *y >= 0.0 && x + w <= 1280.0 && y + h <= 800.0);
        }
    }
    assert_eq!(seen, game.host.panel().unwrap().controls.len() - 5);

    menu.click(&mut game, "page_0", 0.5);
    menu.click(&mut game, "profile", 0.5);
    game.settle();
    let options = *game.host.performance().unwrap();
    assert!(
        options
            .omit
            .contains(Omissions::CLOUDS | Omissions::ACTOR_SHADOWS)
    );
    assert_eq!((options.players, options.render_distance), (Some(50), None));
    // A slider that still moves asks the server for nothing yet.
    menu.click(&mut game, "view", 0.5);
    for _ in 0..10 {
        game.play(&[], Vec::new());
    }
    assert_eq!(game.host.performance().unwrap().render_distance, None);
    game.settle();
    assert_eq!(game.host.performance().unwrap().render_distance, Some(34));
    menu.click(&mut game, "page_1", 0.5);
    menu.click(&mut game, "clouds", 0.5);
    game.settle();
    assert!(
        !game
            .host
            .performance()
            .unwrap()
            .omit
            .contains(Omissions::CLOUDS)
    );
    let chosen = *game.host.performance().unwrap();

    let mut again = game.restarted();
    assert_eq!(again.host.performance(), Some(&chosen));
    again.play(&["KeyM"], Vec::new());
    let mut menu = Menu::new();
    menu.click(&mut again, "boost", 0.5);
    again.settle();
    assert!(again.host.performance().is_none());
}

/// The glass look reaches the game on the first start, follows its switches and survives a
/// restart.
#[test]
fn the_packed_helper_draws_containers_as_glass() {
    let Some(mut game) = Game::new() else {
        return;
    };
    let glass = game.host.screens().glass.unwrap();
    assert!(!glass.is_dark() && glass.radius == 10.0 && glass.blur == 10.0);
    assert_eq!(game.host.screens().menu_glass, Some(glass));
    game.play(&["KeyM"], Vec::new());
    let mut menu = Menu::new();
    menu.click(&mut game, "page_3", 0.5);
    menu.click(&mut game, "glass_dark", 0.5);
    menu.click(&mut game, "glass_round", 0.5);
    let chosen = game.host.screens().glass.unwrap();
    assert!(chosen.is_dark() && chosen.radius == 8.0);
    game.settle();
    let mut again = game.restarted();
    assert_eq!(again.host.screens().glass, Some(chosen));
    again.play(&["KeyM"], Vec::new());
    let mut menu = Menu::new();
    menu.click(&mut again, "page_3", 0.5);
    menu.click(&mut again, "glass", 0.5);
    assert!(again.host.screens().glass.is_none());
    assert_eq!(again.host.screens().menu_glass, Some(chosen));
    menu.click(&mut again, "glass_menus", 0.5);
    assert!(again.host.screens().menu_glass.is_none());
}

/// The chat's history and look reach the client, follow the menu and survive a restart.
#[test]
fn the_packed_helper_extends_the_chat() {
    use ui::chat_log::{ChatClock, ChatCombine};
    let Some(mut game) = Game::new() else {
        return;
    };
    super::super::screens::publish_chat(Some(&game.host), &mut game.ui);
    let log = game.ui.chat().log().shown().unwrap();
    assert_eq!((log.rows, log.keep), (1_000, true));
    assert_eq!(log.clock, ChatClock::Seconds);
    assert_eq!(log.combine, ChatCombine::Consecutive);
    assert!(game.host.screens().chat.unwrap().glass.unwrap().is_dark());
    for _ in 0..3 {
        game.ui.push_local_chat_line("Hallo".into(), 0);
    }
    let rows = game.ui.chat().log().rows();
    assert_eq!((rows.len(), rows[0].repeats), (1, 3));
    assert!(rows[0].time.is_some_and(|time| time < 86_400));
    game.play(&["KeyM"], Vec::new());
    let mut menu = Menu::new();
    menu.click(&mut game, "page_4", 0.5);
    menu.click(&mut game, "chat_combine", 0.5);
    menu.click(&mut game, "chat_seconds", 0.5);
    let chosen = game.host.screens().chat.unwrap();
    assert_eq!(chosen.log.combine, ChatCombine::Off);
    assert_eq!(chosen.log.clock, ChatClock::Minutes);
    game.settle();
    let mut again = game.restarted();
    assert_eq!(again.host.screens().chat, Some(chosen));
    super::super::screens::publish_chat(None, &mut again.ui);
    assert!(again.ui.chat().log().shown().is_none());
}

/// Whatever frame the menu is in, it stays within what a frame allows.
#[test]
fn the_packed_helper_keeps_its_menu_cheap() {
    let Some(mut game) = Game::new() else {
        return;
    };
    for _ in 0..6 {
        game.click("+ Preset");
        game.frames(1, None);
    }
    game.play(&["KeyM"], Vec::new());
    let mut menu = Menu::new();
    for step in 0..40 {
        menu.click(&mut game, "view", step as f32 / 40.0);
    }
    for _ in 0..180 {
        game.play(&[], Vec::new());
    }
    assert!(game.host.panel_open());
}

/// The slowest pace makes two clicks a second and still finishes the same work.
#[test]
fn the_packed_helper_sorts_at_the_pace_set_in_its_menu() {
    let Some(mut game) = Game::new() else {
        return;
    };
    game.play(&["KeyM"], Vec::new());
    let mut menu = Menu::new();
    menu.click(&mut game, "page_3", 0.5);
    menu.click(&mut game, "speed", 0.0);
    game.play(&["KeyM"], Vec::new());
    game.click("Kiste sortieren");
    let start = std::time::Instant::now();
    let mut clicks = 0;
    while start.elapsed().as_secs_f32() < 1.6 {
        clicks += game.frames(1, None);
    }
    assert!((3..=4).contains(&clicks), "{clicks}");
}

/// Button edges outlive the shared button state; losing focus releases them.
#[test]
fn held_buttons_follow_messages_and_focus() {
    #[derive(Resource, Default)]
    struct Seen(Held);
    #[derive(Resource)]
    struct Focused(bool);
    let mut app = App::new();
    app.add_message::<MouseButtonInput>()
        .add_message::<MouseWheel>()
        .init_resource::<Seen>()
        .insert_resource(Focused(true))
        .add_systems(
            Update,
            |mut input: Input, focused: Res<Focused>, mut seen: ResMut<Seen>| {
                let (held, _) = input.update(focused.0);
                *seen = Seen(held);
            },
        );
    let press = |app: &mut App, state| {
        app.world_mut().write_message(MouseButtonInput {
            button: MouseButton::Left,
            state,
            window: Entity::PLACEHOLDER,
        });
        app.update();
        app.world().resource::<Seen>().0
    };
    assert!(press(&mut app, ButtonState::Pressed).primary);
    app.update();
    assert!(app.world().resource::<Seen>().0.primary);
    assert!(!press(&mut app, ButtonState::Released).primary);
    press(&mut app, ButtonState::Pressed);
    app.world_mut().resource_mut::<Focused>().0 = false;
    app.update();
    app.world_mut().resource_mut::<Focused>().0 = true;
    app.update();
    assert_eq!(app.world().resource::<Seen>().0, Held::default());
}

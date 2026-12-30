//! The menu that opens in the game: every feature with its switch, slider or key.

use crate::presets::{MAX_GAMMA, MAX_SPEED, MAX_ZOOM, MIN_SPEED, MIN_ZOOM, Settings};
use serde_json::{Value, json};

/// The keys a player can change here, by the control that shows them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bind {
    Light,
    Zoom,
    Menu,
}

/// What a click in the menu asks for beyond the settings it already changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Changed,
    /// The next key pressed becomes this one.
    Capture(Bind),
    Nothing,
}

/// Shown in the title, so a player sees which file is running; `mod.toml` has the same.
const VERSION: &str = "1.2.0";

const WIDTH: f64 = 236.0;
const ROW: f64 = 18.0;
const EDGE: f64 = 10.0;
/// Where a slider's track starts and how long it is.
const TRACK: [f64; 2] = [88.0, 96.0];

const BACK: [f64; 4] = [0.075, 0.083, 0.11, 0.97];
const RAISED: [f64; 4] = [0.17, 0.185, 0.235, 1.0];
const LINE: [f64; 4] = [0.27, 0.29, 0.36, 1.0];
/// Lamplight: what is on glows.
const LIT: [f64; 4] = [0.98, 0.76, 0.30, 1.0];
const KNOB: [f64; 4] = [0.95, 0.96, 0.98, 1.0];
const TEXT: [f64; 3] = [0.93, 0.94, 0.97];
const FAINT: [f64; 3] = [0.62, 0.65, 0.73];

/// A control of the menu: how it is drawn and which setting it holds.
#[derive(Clone, Copy)]
enum Item {
    Switch(&'static str, &'static str, fn(&mut Settings) -> &mut bool),
    Slider(
        &'static str,
        &'static str,
        fn(&mut Settings) -> &mut f32,
        [f32; 3],
        &'static str,
    ),
    Order,
    Key(&'static str, &'static str, Bind),
    Gap,
}

const ITEMS: [Item; 15] = [
    Item::Switch("light", "Fullbright", |s| &mut s.light),
    Item::Slider(
        "gamma",
        "Helligkeit",
        |s| &mut s.gamma,
        [0.0, MAX_GAMMA, 25.0],
        " %",
    ),
    Item::Gap,
    Item::Switch("zoom", "Zoom", |s| &mut s.zoom),
    Item::Slider(
        "level",
        "Zoomstärke",
        |s| &mut s.zoom_level,
        [MIN_ZOOM, MAX_ZOOM, 0.5],
        "x",
    ),
    Item::Gap,
    Item::Switch("buttons", "Knöpfe am Inventar", |s| &mut s.buttons),
    Item::Switch("wheel", "Mausrad bewegt Items", |s| &mut s.wheel),
    Item::Switch("drag", "Umschalt und ziehen", |s| &mut s.drag),
    Item::Order,
    Item::Slider(
        "speed",
        "Sortiertempo",
        |s| &mut s.speed,
        [MIN_SPEED, MAX_SPEED, 1.0],
        " /s",
    ),
    Item::Gap,
    Item::Key("key_light", "Taste Fullbright", Bind::Light),
    Item::Key("key_zoom", "Taste Zoom", Bind::Zoom),
    Item::Key("key_menu", "Taste Menü", Bind::Menu),
];

/// The menu's whole height, with its title and the line under it.
fn height() -> f64 {
    ITEMS.iter().map(rows).sum::<f64>() + 26.0 + 20.0
}

fn rows(item: &Item) -> f64 {
    if matches!(item, Item::Gap) { 7.0 } else { ROW }
}

fn at(mut value: Value, [x, y]: [f64; 2], size: [f64; 2]) -> Value {
    value["anchor_from"] = "top_left".into();
    value["anchor_to"] = "top_left".into();
    value["offset"] = json!([x, y]);
    value["size"] = json!(size);
    value
}

fn shape(color: [f64; 4], radius: f64) -> Value {
    json!({"type": "custom", "renderer": "cinnabar_rounded_rectangle",
        "size": ["100%", "100%"], "color": color, "radius": radius})
}

fn label(text: &str, color: [f64; 3], anchor: &str) -> Value {
    let mut label = json!({"type": "label", "text": text, "color": color,
        "anchor_from": anchor, "anchor_to": anchor, "layer": 3});
    if text.starts_with('#') {
        label["bindings"] = json!([{"binding_name": text}]);
    }
    label
}

fn button(action: &str, controls: Value) -> Value {
    json!({"type": "button", "controls": controls, "button_mappings": [{
        "from_button_id": "button.menu_select", "to_button_id": action,
        "mapping_type": "pressed"}]})
}

fn bound(mut value: Value, name: &str, target: &str) -> Value {
    value["bindings"] = json!([{"binding_name": name, "binding_name_override": target}]);
    value
}

/// A box in the row that shows a value; clicking it runs `action`.
fn chip(index: usize, action: &str, width: f64, top: f64) -> Value {
    let mut chip = at(
        button(
            action,
            json!([
                {"edge": shape(LINE, 4.0)},
                {"fill": at(shape(RAISED, 3.0), [1.0, 1.0], [width - 2.0, 11.0])},
                {"value": label(&format!("#chip_{index}"), TEXT, "center")}
            ]),
        ),
        [WIDTH - EDGE - width, top + 2.5],
        [width, 13.0],
    );
    chip["layer"] = 2.into();
    chip
}

/// The menu's drawing. Values come through bindings, so it never changes while the game runs.
fn document() -> String {
    let mut controls = vec![
        json!({"back": shape(BACK, 8.0)}),
        json!({"title": at(label(&format!("Inventar-Helfer {VERSION}"), TEXT, "top_left"), [EDGE, 9.0], [150.0, 10.0])}),
        json!({"close": at(button("mod.close", json!([
            {"face": shape(RAISED, 4.0)}, {"x": label("x", TEXT, "center")}])),
            [WIDTH - EDGE - 14.0, 6.0], [14.0, 14.0])}),
    ];
    let mut top = 26.0;
    let mut index = 0;
    for item in &ITEMS {
        let name = format!("row_{index}");
        match item {
            Item::Gap => {
                controls.push(json!({format!("line_{}", top as u32):
                    at(shape(LINE, 0.0), [EDGE, top + 3.0], [WIDTH - 2.0 * EDGE, 1.0])}));
                top += rows(item);
                continue;
            }
            Item::Switch(_, text, _) => {
                let track = [WIDTH - EDGE - 24.0, 3.0];
                let on = format!("#row_{index}_toggle_enabled");
                let off = format!("#row_{index}_toggle_disabled");
                let knob = |x: f64| at(shape(KNOB, 4.5), [x, 1.5], [9.0, 9.0]);
                let side = |color, x, name: &str| {
                    bound(
                        at(
                            json!({"type": "panel", "controls": [
                                {"track": shape(color, 6.0)}, {"knob": knob(x)}]}),
                            track,
                            [24.0, 12.0],
                        ),
                        name,
                        "#visible",
                    )
                };
                controls.push(
                    json!({name: at(button(&format!("mod.control:{index}"), json!([
                    {"text": at(label(text, TEXT, "top_left"), [EDGE, 5.0], [170.0, 10.0])},
                    {"on": side(LIT, 13.5, &on)},
                    {"off": side(LINE, 1.5, &off)}
                ])), [0.0, top], [WIDTH, ROW])}),
                );
            }
            Item::Slider(_, text, ..) => {
                let fill = format!("#row_{index}_fill");
                let mut lit = bound(shape(LIT, 2.0), &fill, "#size_binding_x");
                lit["anchor_from"] = "left_middle".into();
                lit["anchor_to"] = "left_middle".into();
                controls.push(json!({format!("text_{index}"):
                    at(label(text, FAINT, "top_left"), [EDGE, top + 5.0], [76.0, 10.0])}));
                controls.push(
                    json!({name: at(button(&format!("mod.control:{index}"), json!([
                    {"rail": at(json!({"type": "panel", "controls": [
                        {"back": shape(LINE, 2.0)}, {"lit": lit}]}),
                        [0.0, 7.0], [TRACK[1], 4.0])}
                ])), [TRACK[0], top], [TRACK[1], ROW])}),
                );
                controls.push(json!({format!("chip_{index}"):
                    chip(index, &format!("mod.edit:{index}"), 38.0, top)}));
            }
            Item::Order | Item::Key(..) => {
                let text = match item {
                    Item::Key(_, text, _) => text,
                    _ => "Sortieren",
                };
                let width = if matches!(item, Item::Order) {
                    70.0
                } else {
                    56.0
                };
                controls.push(json!({format!("text_{index}"):
                    at(label(text, TEXT, "top_left"), [EDGE, top + 5.0], [150.0, 10.0])}));
                controls.push(json!({name:
                    chip(index, &format!("mod.control:{index}"), width, top)}));
            }
        }
        index += 1;
        top += rows(item);
    }
    controls.push(json!({"note":
        at(label("#note", FAINT, "top_left"), [EDGE, top + 6.0], [WIDTH - 2.0 * EDGE, 10.0])}));
    json!({"namespace": "inventar_helfer_menu", "root": {
        "type": "screen", "size": ["100%", "100%"], "controls": [{"window": {
            "type": "panel", "size": [WIDTH, height()],
            "anchor_from": "center", "anchor_to": "center", "controls": controls}}]}})
    .to_string()
}

/// A key's name as printed on the keyboard, short enough for its box.
pub fn key_name(key: &str) -> String {
    let name = match key {
        "ShiftLeft" => "Umschalt L",
        "ShiftRight" => "Umschalt R",
        "ControlLeft" => "Strg L",
        "ControlRight" => "Strg R",
        "AltLeft" => "Alt L",
        "AltRight" => "Alt R",
        "Space" => "Leertaste",
        // A German keyboard prints these two the other way round.
        "KeyY" => "Z",
        "KeyZ" => "Y",
        _ => key
            .strip_prefix("Key")
            .or_else(|| key.strip_prefix("Digit"))
            .unwrap_or(key),
    };
    name.chars().take(10).collect()
}

fn key(settings: &mut Settings, bind: Bind) -> &mut String {
    match bind {
        Bind::Light => &mut settings.key_light,
        Bind::Zoom => &mut settings.key_zoom,
        Bind::Menu => &mut settings.key_menu,
    }
}

/// The whole menu as the game takes it once; [`update`] keeps it current.
pub fn content(settings: &Settings) -> String {
    let mut settings = light_copy(settings);
    let controls: Vec<Value> = ITEMS
        .iter()
        .filter_map(|item| match *item {
            Item::Gap => None,
            Item::Switch(id, label, value) => Some(json!({"kind": "toggle", "id": id,
                "label": label, "value": *value(&mut settings)})),
            Item::Slider(id, label, value, [min, max, step], _) => {
                Some(json!({"kind": "slider", "id": id, "label": label,
                    "value": *value(&mut settings), "min": min, "max": max, "step": step}))
            }
            Item::Order => Some(json!({"kind": "button", "id": "order", "label": "Sortieren"})),
            Item::Key(id, label, _) => Some(json!({"kind": "button", "id": id, "label": label})),
        })
        .collect();
    json!({
        "surface": {"screen": "inventar_helfer_menu.root", "document": document(),
            "bindings": bindings(&mut settings, None, "")},
        "reference_size": [WIDTH + 12.0, height() + 12.0],
        "controls": controls,
        "widget_colors": {"surface": RAISED, "accent": LIT},
    })
    .to_string()
}

/// The values of `settings` for the menu the game already has. `capture` is the key being
/// chosen, `note` the line at the bottom.
pub fn update(settings: &Settings, capture: Option<Bind>, note: &str) -> String {
    let mut settings = light_copy(settings);
    let mut values = Vec::new();
    let controls = ITEMS.iter().filter(|item| !matches!(item, Item::Gap));
    for (index, item) in controls.enumerate() {
        match *item {
            Item::Switch(_, _, value) => values.push(json!([index, *value(&mut settings)])),
            Item::Slider(_, _, value, ..) => {
                values.push(json!([index, *value(&mut settings)]));
            }
            _ => {}
        }
    }
    json!({
        "control_values": values,
        "bindings": bindings(&mut settings, capture, note),
        // Escape first gives up choosing a key, then closes the menu.
        "capture_key": capture.is_some(),
    })
    .to_string()
}

/// `settings` without the presets, which the menu does not show and which cost time to copy.
fn light_copy(settings: &Settings) -> Settings {
    Settings {
        presets: Vec::new(),
        key_light: settings.key_light.clone(),
        key_zoom: settings.key_zoom.clone(),
        key_menu: settings.key_menu.clone(),
        ..*settings
    }
}

/// The texts in the menu's boxes and the line at its bottom.
fn bindings(settings: &mut Settings, capture: Option<Bind>, note: &str) -> Value {
    let mut bindings = json!({"#note": note});
    let controls = ITEMS.iter().filter(|item| !matches!(item, Item::Gap));
    for (index, item) in controls.enumerate() {
        let text = match *item {
            Item::Slider(id, _, value, [_, max, _], unit) => {
                let value = *value(settings);
                if id == "speed" && value == max {
                    "max".into()
                } else {
                    format!("{value}{unit}").replace('.', ",")
                }
            }
            Item::Order => settings.sort_by.label().into(),
            Item::Key(_, _, bind) if capture == Some(bind) => "Taste?".into(),
            Item::Key(_, _, bind) => key_name(key(settings, bind)),
            Item::Switch(..) | Item::Gap => continue,
        };
        bindings[format!("#chip_{index}")] = text.into();
    }
    bindings
}

/// Applies one click or slider move to `settings`.
pub fn change(settings: &mut Settings, id: &str, value: f32) -> Outcome {
    for item in &ITEMS {
        match *item {
            Item::Switch(known, _, field) if known == id => {
                *field(settings) = value != 0.0;
                return Outcome::Changed;
            }
            Item::Slider(known, _, field, [min, max, _], _) if known == id => {
                *field(settings) = value.clamp(min, max);
                return Outcome::Changed;
            }
            Item::Order if id == "order" => {
                settings.sort_by = settings.sort_by.next();
                return Outcome::Changed;
            }
            Item::Key(known, _, bind) if known == id => return Outcome::Capture(bind),
            _ => {}
        }
    }
    Outcome::Nothing
}

/// Gives `bind` the key `chosen`. A key another function uses changes places with it, and mouse
/// buttons and Escape stay what they are.
pub fn rebind(settings: &mut Settings, bind: Bind, chosen: &str) -> bool {
    if chosen == "Escape" || chosen.starts_with("Mouse") {
        return false;
    }
    let old = std::mem::replace(key(settings, bind), chosen.to_owned());
    for other in [Bind::Light, Bind::Zoom, Bind::Menu] {
        if other != bind && key(settings, other) == chosen {
            *key(settings, other) = old.clone();
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_control_changes_its_own_setting_within_its_range() {
        let mut settings = Settings::default();
        assert_eq!(change(&mut settings, "light", 1.0), Outcome::Changed);
        assert_eq!(change(&mut settings, "gamma", 9000.0), Outcome::Changed);
        assert_eq!(change(&mut settings, "level", 0.0), Outcome::Changed);
        assert_eq!(change(&mut settings, "wheel", 0.0), Outcome::Changed);
        assert!(settings.light && !settings.wheel && settings.drag);
        assert_eq!((settings.gamma, settings.zoom_level), (MAX_GAMMA, MIN_ZOOM));
        let order = settings.sort_by;
        change(&mut settings, "order", 1.0);
        assert_ne!(settings.sort_by, order);
        assert_eq!(
            change(&mut settings, "key_zoom", 1.0),
            Outcome::Capture(Bind::Zoom)
        );
        assert_eq!(change(&mut settings, "other", 1.0), Outcome::Nothing);
    }

    #[test]
    fn the_title_shows_the_version_of_the_package() {
        assert!(include_str!("../mod.toml").contains(&format!("version = \"{VERSION}\"")));
        assert!(document().contains(&format!("Inventar-Helfer {VERSION}")));
    }

    #[test]
    fn keys_never_collide() {
        let mut settings = Settings::default();
        let menu = settings.key_menu.clone();
        let zoom = settings.key_zoom.clone();
        assert!(rebind(&mut settings, Bind::Zoom, &menu));
        assert_eq!((settings.key_zoom, settings.key_menu), (menu, zoom));
        let mut settings = Settings::default();
        assert!(!rebind(&mut settings, Bind::Menu, "Escape"));
        assert!(!rebind(&mut settings, Bind::Menu, "MouseLeft"));
        assert_eq!(settings, Settings::default());
        assert_eq!(key_name("KeyM"), "M");
        assert_eq!(key_name("Digit4"), "4");
    }
}

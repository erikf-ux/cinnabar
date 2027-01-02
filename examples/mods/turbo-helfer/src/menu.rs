//! The menu that opens in the game: pages of switches, sliders and keys for every feature.

use crate::boost::{
    MAX_BLOCKS, MAX_DROPS, MAX_MOBS, MAX_PARTICLE_BLOCKS, MAX_PARTICLES, MAX_PLAYER_BLOCKS,
    MAX_PLAYERS, MAX_VIEW, MIN_PARTICLES, VIEW_OFF,
};
use crate::chat::{MAX_ROWS, MIN_ROWS};
use crate::glass::{MAX_BLUR, MAX_COVER, MAX_ROUND};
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
    /// Another page is asked for.
    Page(usize),
    /// The next key pressed becomes this one.
    Capture(Bind),
    Nothing,
}

/// What the menu shows besides the settings.
#[derive(Clone, Copy, Default)]
pub struct Shown<'a> {
    pub page: usize,
    /// The key being chosen.
    pub capture: Option<Bind>,
    /// The line at the bottom.
    pub note: &'a str,
    /// Frames in the last second, once measured.
    pub fps: Option<u32>,
}

/// Shown in the title, so a player sees which file is running; `mod.toml` has the same.
const VERSION: &str = "2.3.0";

const WIDTH: f64 = 300.0;
const ROW: f64 = 16.0;
const EDGE: f64 = 10.0;
/// The widest box of a value.
const CHIP: f64 = 44.0;
/// Where a slider's track starts and how long it is.
const TRACK: [f64; 2] = [140.0, 98.0];
/// Where the page buttons and the pages start, and the room for the longest page.
const TABS: f64 = 25.0;
const TOP: f64 = 46.0;
const PAGE_HEIGHT: f64 = 12.0 * ROW + GAP;
const GAP: f64 = 7.0;

const BACK: [f64; 4] = [0.075, 0.083, 0.11, 0.97];
const RAISED: [f64; 4] = [0.17, 0.185, 0.235, 1.0];
const LINE: [f64; 4] = [0.27, 0.29, 0.36, 1.0];
/// Lamplight: what is on glows.
const LIT: [f64; 4] = [0.98, 0.76, 0.30, 1.0];
const KNOB: [f64; 4] = [0.95, 0.96, 0.98, 1.0];
const TEXT: [f64; 3] = [0.93, 0.94, 0.97];
const FAINT: [f64; 3] = [0.62, 0.65, 0.73];

/// The end of a slider where a word says what happens instead of a number.
#[derive(Clone, Copy)]
enum End {
    None,
    Low(&'static str),
    High(&'static str),
}

type Number = fn(&mut Settings) -> &mut f32;
type Flag = fn(&mut Settings) -> &mut bool;

/// A control of the menu: how it is drawn and which setting it holds.
#[derive(Clone, Copy)]
enum Item {
    Switch(&'static str, &'static str, Flag),
    /// Lowest and highest value with the step, and the unit behind the number.
    Slider(
        &'static str,
        &'static str,
        Number,
        [f32; 3],
        &'static str,
        End,
    ),
    Profile,
    Order,
    Key(&'static str, &'static str, Bind),
    Gap,
}

use End::{High, Low, None as Plain};
use Item::{Gap, Key, Order, Slider, Switch};

const PAGES: [(&str, &[Item]); 6] = [
    (
        "Leistung",
        &[
            Switch("boost", "Optimierung", |s| &mut s.boost.on),
            Item::Profile,
            Gap,
            Slider(
                "view",
                "Sichtweite (Chunks)",
                |s| &mut s.boost.view,
                [VIEW_OFF, MAX_VIEW, 1.0],
                "",
                Low("Spiel"),
            ),
            Switch("far", "Ferne Landschaft grob zeigen", |s| &mut s.boost.far),
            Slider(
                "resolution",
                "Auflösung der Welt",
                |s| &mut s.boost.values.resolution,
                [50.0, 100.0, 5.0],
                " %",
                High("Spiel"),
            ),
            Switch("adaptive", "Auflösung bei Last senken", |s| {
                &mut s.boost.values.adaptive
            }),
            Slider(
                "background",
                "FPS im Hintergrund",
                |s| &mut s.boost.values.background,
                [20.0, 60.0, 5.0],
                "",
                Plain,
            ),
            Switch("sounds", "Weniger Töne im Speicher halten", |s| {
                &mut s.boost.values.sounds
            }),
        ],
    ),
    (
        "Grafik",
        &[
            Switch("smoothing", "Kantenglättung aus", |s| {
                &mut s.boost.values.no_smoothing
            }),
            Switch("blur", "Bewegungsunschärfe aus", |s| {
                &mut s.boost.values.no_blur
            }),
            Switch("soft_light", "Weiches Licht aus", |s| {
                &mut s.boost.values.no_soft_light
            }),
            Switch("leaves", "Blätter undurchsichtig", |s| {
                &mut s.boost.values.no_leaves
            }),
            Switch("clouds", "Wolken aus", |s| &mut s.boost.values.no_clouds),
            Switch("rain", "Regen und Schnee aus", |s| {
                &mut s.boost.values.no_rain
            }),
            Switch("lights", "Dynamisches Licht aus", |s| {
                &mut s.boost.values.no_lights
            }),
            Gap,
            Slider(
                "share",
                "Partikelmenge",
                |s| &mut s.boost.values.share,
                [0.0, 100.0, 5.0],
                " %",
                Plain,
            ),
            Slider(
                "particles",
                "Partikel höchstens",
                |s| &mut s.boost.values.particles,
                [MIN_PARTICLES, MAX_PARTICLES, 250.0],
                "",
                High("alle"),
            ),
            Slider(
                "particle_blocks",
                "Partikel bis",
                |s| &mut s.boost.values.particle_blocks,
                [8.0, MAX_PARTICLE_BLOCKS, 8.0],
                " m",
                High("alle"),
            ),
            Switch("breaking", "Abbau-Partikel aus", |s| {
                &mut s.boost.values.no_breaking
            }),
        ],
    ),
    (
        "Figuren",
        &[
            Switch("culling", "Verdecktes immer weglassen", |s| {
                &mut s.boost.values.culling
            }),
            Slider(
                "players",
                "Spieler höchstens",
                |s| &mut s.boost.values.players,
                [5.0, MAX_PLAYERS, 5.0],
                "",
                High("alle"),
            ),
            Slider(
                "player_blocks",
                "Spieler bis",
                |s| &mut s.boost.values.player_blocks,
                [32.0, MAX_PLAYER_BLOCKS, 8.0],
                " m",
                High("alle"),
            ),
            Slider(
                "mobs",
                "Tiere und Monster",
                |s| &mut s.boost.values.mobs,
                [0.0, MAX_MOBS, 5.0],
                "",
                High("alle"),
            ),
            Slider(
                "entity",
                "Tiere, Items bis",
                |s| &mut s.boost.values.entity,
                [50.0, 100.0, 5.0],
                " %",
                High("Spiel"),
            ),
            Slider(
                "drops",
                "Liegende Items",
                |s| &mut s.boost.values.drops,
                [8.0, MAX_DROPS, 8.0],
                "",
                High("alle"),
            ),
            Slider(
                "blocks",
                "Kisten, Schilder bis",
                |s| &mut s.boost.values.blocks,
                [8.0, MAX_BLOCKS, 8.0],
                " m",
                High("Spiel"),
            ),
            Slider(
                "tags",
                "Namensschilder bis",
                |s| &mut s.boost.values.tags,
                [8.0, MAX_BLOCKS, 8.0],
                " m",
                High("Spiel"),
            ),
            Switch("cosmetics", "Kosmetik anderer Spieler aus", |s| {
                &mut s.boost.values.no_cosmetics
            }),
            Switch("shadows", "Schatten unter Figuren aus", |s| {
                &mut s.boost.values.no_shadows
            }),
        ],
    ),
    (
        "Inventar",
        &[
            Switch("buttons", "Knöpfe am Inventar", |s| &mut s.buttons),
            Switch("wheel", "Mausrad bewegt Items", |s| &mut s.wheel),
            Switch("drag", "Umschalt und ziehen", |s| &mut s.drag),
            Order,
            Slider(
                "speed",
                "Sortiertempo",
                |s| &mut s.speed,
                [MIN_SPEED, MAX_SPEED, 1.0],
                " /s",
                High("max"),
            ),
            Gap,
            Switch("glass", "Glas-Design", |s| &mut s.glass.on),
            Switch("glass_dark", "Dunkles Glas", |s| &mut s.glass.dark),
            Switch("glass_menus", "Glas in allen Menüs", |s| {
                &mut s.glass.menus
            }),
            Slider(
                "glass_cover",
                "Glas-Deckkraft",
                |s| &mut s.glass.cover,
                [0.0, MAX_COVER, 5.0],
                " %",
                Plain,
            ),
            Slider(
                "glass_blur",
                "Glas-Unschärfe",
                |s| &mut s.glass.blur,
                [0.0, MAX_BLUR, 1.0],
                "",
                Plain,
            ),
            Slider(
                "glass_round",
                "Rundung",
                |s| &mut s.glass.round,
                [0.0, MAX_ROUND, 1.0],
                "",
                Plain,
            ),
        ],
    ),
    (
        "Chat",
        &[
            Switch("chat", "Erweiterter Chat", |s| &mut s.chat.on),
            Switch("chat_glass", "Glas-Design im Chat", |s| &mut s.chat.glass),
            Gap,
            Slider(
                "chat_rows",
                "Gespeicherte Zeilen",
                |s| &mut s.chat.rows,
                [MIN_ROWS, MAX_ROWS, 100.0],
                "",
                Plain,
            ),
            Switch("chat_keep", "Bei Serverwechsel behalten", |s| {
                &mut s.chat.keep
            }),
            Switch("chat_time", "Uhrzeit anzeigen", |s| &mut s.chat.time),
            Switch("chat_seconds", "Uhrzeit mit Sekunden", |s| {
                &mut s.chat.seconds
            }),
            Switch("chat_combine", "Gleiche Nachrichten zählen", |s| {
                &mut s.chat.combine
            }),
            Switch("chat_anywhere", "Auch ältere zusammenfassen", |s| {
                &mut s.chat.anywhere
            }),
        ],
    ),
    (
        "Ansicht",
        &[
            Switch("light", "Fullbright", |s| &mut s.light),
            Slider(
                "gamma",
                "Helligkeit",
                |s| &mut s.gamma,
                [0.0, MAX_GAMMA, 25.0],
                " %",
                Plain,
            ),
            Gap,
            Switch("zoom", "Zoom", |s| &mut s.zoom),
            Slider(
                "level",
                "Zoomstärke",
                |s| &mut s.zoom_level,
                [MIN_ZOOM, MAX_ZOOM, 0.5],
                "x",
                Plain,
            ),
            Gap,
            Key("key_light", "Taste Fullbright", Bind::Light),
            Key("key_zoom", "Taste Zoom", Bind::Zoom),
            Key("key_menu", "Taste Menü", Bind::Menu),
        ],
    ),
];

/// Every control in the order the game numbers them: the page buttons come first.
fn controls() -> impl Iterator<Item = &'static Item> {
    PAGES
        .iter()
        .flat_map(|(_, items)| *items)
        .filter(|item| !matches!(item, Gap))
}

/// The number of the first control that is not a page button.
const FIRST: usize = PAGES.len();

/// The menu's whole height, with its title and the line under it.
const HEIGHT: f64 = TOP + PAGE_HEIGHT + 20.0;

fn rows(item: &Item) -> f64 {
    if matches!(item, Gap) { GAP } else { ROW }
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

/// The menu's ground while the game's menus are glass.
fn pane() -> Value {
    json!({"type": "custom", "renderer": "cinnabar_glass", "size": ["100%", "100%"],
        "radius": 10.0, "blur": 12.0, "saturation": 1.4,
        "color": [BACK[0], BACK[1], BACK[2], 0.62],
        "border_width": 0.75, "border_color": [1.0, 1.0, 1.0, 0.3],
        "highlight_color": [1.0, 1.0, 1.0, 0.5]})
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
        [WIDTH - EDGE - width, top + 1.5],
        [width, 13.0],
    );
    chip["layer"] = 2.into();
    chip
}

/// A switch over the whole row.
fn switch(index: usize, text: &str, top: f64) -> Value {
    let track = [WIDTH - EDGE - 24.0, 2.0];
    let knob = |x: f64| at(shape(KNOB, 4.5), [x, 1.5], [9.0, 9.0]);
    let side = |color, x, state: &str| {
        bound(
            at(
                json!({"type": "panel", "controls": [
                    {"track": shape(color, 6.0)}, {"knob": knob(x)}]}),
                track,
                [24.0, 12.0],
            ),
            &format!("#row_{index}_toggle_{state}"),
            "#visible",
        )
    };
    let text = at(label(text, TEXT, "top_left"), [EDGE, 4.0], [220.0, 10.0]);
    let parts = json!([
        {"text": text},
        {"on": side(LIT, 13.5, "enabled")},
        {"off": side(LINE, 1.5, "disabled")}
    ]);
    at(
        button(&format!("mod.control:{index}"), parts),
        [0.0, top],
        [WIDTH, ROW],
    )
}

/// The rail of a slider.
fn slider(index: usize, top: f64) -> Value {
    let mut lit = bound(
        shape(LIT, 2.0),
        &format!("#row_{index}_fill"),
        "#size_binding_x",
    );
    lit["anchor_from"] = "left_middle".into();
    lit["anchor_to"] = "left_middle".into();
    let rail = json!({"type": "panel", "controls": [{"back": shape(LINE, 2.0)}, {"lit": lit}]});
    at(
        button(
            &format!("mod.control:{index}"),
            json!([{"rail": at(rail, [0.0, 6.0], [TRACK[1], 4.0])}]),
        ),
        [TRACK[0], top],
        [TRACK[1], ROW],
    )
}

/// One page's rows; its first control has the number `index`, which moves past its last.
fn page(items: &[Item], index: &mut usize) -> Value {
    let mut controls = Vec::new();
    let mut top = 0.0;
    for item in items {
        let name = format!("row_{index}");
        let mut text = |words: &str, color, width| {
            controls.push(json!({format!("text_{index}"):
                at(label(words, color, "top_left"), [EDGE, top + 4.0], [width, 10.0])}));
        };
        match item {
            Gap => {
                controls.push(json!({format!("line_{}", top as u32):
                    at(shape(LINE, 0.0), [EDGE, top + 3.0], [WIDTH - 2.0 * EDGE, 1.0])}));
                top += rows(item);
                continue;
            }
            Switch(_, words, _) => controls.push(json!({name: switch(*index, words, top)})),
            Slider(_, words, ..) => {
                text(words, FAINT, TRACK[0] - EDGE - 4.0);
                controls.push(json!({name: slider(*index, top)}));
                controls.push(json!({format!("chip_{index}"):
                    chip(*index, &format!("mod.edit:{index}"), CHIP, top)}));
            }
            Item::Profile | Order | Key(..) => {
                let (words, width) = match item {
                    Item::Profile => ("Profil", 72.0),
                    Key(_, words, _) => (*words, 62.0),
                    _ => ("Sortieren", 72.0),
                };
                text(words, TEXT, 190.0);
                controls.push(json!({name:
                    chip(*index, &format!("mod.control:{index}"), width, top)}));
            }
        }
        *index += 1;
        top += rows(item);
    }
    json!({"type": "panel", "controls": controls})
}

/// The menu's drawing. Values come through bindings, so it never changes while the game runs.
fn document() -> String {
    let title = format!("Turbo-Helfer {VERSION}");
    let mut controls = vec![
        json!({"back": bound(shape(BACK, 8.0), "#flat", "#visible")}),
        json!({"glass": bound(pane(), "#glass", "#visible")}),
        json!({"title": at(label(&title, TEXT, "top_left"), [EDGE, 8.0], [150.0, 10.0])}),
        json!({"fps": at(label("#fps", LIT_TEXT, "top_right"),
            [WIDTH - EDGE - 20.0 - 80.0, 8.0], [80.0, 10.0])}),
        json!({"close": at(button("mod.close", json!([
            {"face": shape(RAISED, 4.0)}, {"x": label("x", TEXT, "center")}])),
            [WIDTH - EDGE - 14.0, 5.0], [14.0, 14.0])}),
        json!({"under": at(shape(LINE, 0.0), [EDGE, TOP - 5.0], [WIDTH - 2.0 * EDGE, 1.0])}),
    ];
    let width = (WIDTH - 2.0 * EDGE) / PAGES.len() as f64;
    let mut index = FIRST;
    for (number, (name, items)) in PAGES.iter().enumerate() {
        let open = format!("#page_{number}");
        let lit = at(shape(LIT, 0.0), [6.0, 14.0], [width - 12.0, 2.0]);
        controls.push(json!({format!("tab_{number}"): at(
            button(&format!("mod.control:{number}"), json!([
                {"name": label(name, TEXT, "center")},
                {"lit": bound(lit, &open, "#visible")}])),
            [EDGE + width * number as f64, TABS], [width, 17.0])}));
        let page = at(page(items, &mut index), [0.0, TOP], [WIDTH, PAGE_HEIGHT]);
        controls.push(json!({format!("page_{number}"): bound(page, &open, "#visible")}));
    }
    controls.push(json!({"note":
        at(label("#note", FAINT, "top_left"), [EDGE, HEIGHT - 15.0],
            [WIDTH - 2.0 * EDGE, 10.0])}));
    json!({"namespace": "turbo_helfer_menu", "root": {
        "type": "screen", "size": ["100%", "100%"], "controls": [{"window": {
            "type": "panel", "size": [WIDTH, HEIGHT],
            "anchor_from": "center", "anchor_to": "center", "controls": controls}}]}})
    .to_string()
}

/// [`LIT`] for words.
const LIT_TEXT: [f64; 3] = [LIT[0], LIT[1], LIT[2]];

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
pub fn content(settings: &Settings, shown: Shown) -> String {
    let mut settings = light_copy(settings);
    let buttons = (0..FIRST).map(|number| {
        json!({"kind": "button", "id": format!("page_{number}"), "label": PAGES[number].0})
    });
    let rest = controls().map(|item| match *item {
        Switch(id, label, value) => json!({"kind": "toggle", "id": id, "label": label,
            "value": *value(&mut settings)}),
        Slider(id, label, value, [min, max, step], ..) => json!({"kind": "slider", "id": id,
            "label": label, "value": *value(&mut settings),
            "min": min, "max": max, "step": step}),
        Item::Profile => json!({"kind": "button", "id": "profile", "label": "Profil"}),
        Order | Gap => json!({"kind": "button", "id": "order", "label": "Sortieren"}),
        Key(id, label, _) => json!({"kind": "button", "id": id, "label": label}),
    });
    let controls: Vec<Value> = buttons.chain(rest).collect();
    json!({
        "surface": {"screen": "turbo_helfer_menu.root", "document": document(),
            "bindings": bindings(&mut settings, shown)},
        "reference_size": [WIDTH + 12.0, HEIGHT + 12.0],
        "controls": controls,
        "widget_colors": {"surface": RAISED, "accent": LIT},
    })
    .to_string()
}

/// The values of `settings` for the menu the game already has.
pub fn update(settings: &Settings, shown: Shown) -> String {
    let mut settings = light_copy(settings);
    let values: Vec<Value> = controls()
        .zip(FIRST..)
        .filter_map(|(item, index)| match *item {
            Switch(_, _, value) => Some(json!([index, *value(&mut settings)])),
            Slider(_, _, value, ..) => Some(json!([index, *value(&mut settings)])),
            _ => None,
        })
        .collect();
    json!({
        "control_values": values,
        "bindings": bindings(&mut settings, shown),
        // Escape first gives up choosing a key, then closes the menu.
        "capture_key": shown.capture.is_some(),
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

/// A slider's value as its box shows it.
fn amount(value: f32, [min, max, _]: [f32; 3], unit: &str, end: End) -> String {
    match end {
        Low(word) if value == min => word.into(),
        High(word) if value == max => word.into(),
        _ => format!("{value}{unit}").replace('.', ","),
    }
}

/// The texts in the menu's boxes, the open page and the lines around it.
fn bindings(settings: &mut Settings, shown: Shown) -> Value {
    let fps = shown.fps.map(|fps| format!("{fps} FPS"));
    let glass = settings.glass.menus;
    let mut bindings = json!({"#note": shown.note, "#fps": fps.unwrap_or_default(),
        "#glass": glass, "#flat": !glass});
    for number in 0..FIRST {
        bindings[format!("#page_{number}")] = (number == shown.page).into();
    }
    for (item, index) in controls().zip(FIRST..) {
        let text = match *item {
            Slider(_, _, value, range, unit, end) => amount(*value(settings), range, unit, end),
            Item::Profile => settings.boost.profile.label().into(),
            Order => settings.sort_by.label().into(),
            Key(_, _, bind) if shown.capture == Some(bind) => "Taste?".into(),
            Key(_, _, bind) => key_name(key(settings, bind)),
            Switch(..) | Gap => continue,
        };
        bindings[format!("#chip_{index}")] = text.into();
    }
    bindings
}

/// Applies one click or slider move to `settings`.
pub fn change(settings: &mut Settings, id: &str, value: f32) -> Outcome {
    let page = id.strip_prefix("page_").and_then(|page| page.parse().ok());
    if let Some(page) = page.filter(|page| *page < FIRST) {
        return Outcome::Page(page);
    }
    let before = settings.boost;
    let outcome = set(settings, id, value);
    // Turning it on and off, and how far to see, belong to no profile.
    if settings.boost.values != before.values && id != "profile" {
        settings.boost.edited();
    }
    outcome
}

fn set(settings: &mut Settings, id: &str, value: f32) -> Outcome {
    for item in controls() {
        match *item {
            Switch(known, _, field) if known == id => {
                *field(settings) = value != 0.0;
                return Outcome::Changed;
            }
            Slider(known, _, field, [min, max, _], ..) if known == id => {
                *field(settings) = value.clamp(min, max);
                return Outcome::Changed;
            }
            Item::Profile if id == "profile" => {
                settings.boost.next_profile();
                return Outcome::Changed;
            }
            Order if id == "order" => {
                settings.sort_by = settings.sort_by.next();
                return Outcome::Changed;
            }
            Key(known, _, bind) if known == id => return Outcome::Capture(bind),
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
    use crate::boost::Profile;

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
        assert_eq!(change(&mut settings, "page_3", 1.0), Outcome::Page(3));
        assert_eq!(change(&mut settings, "page_9", 1.0), Outcome::Nothing);
        assert_eq!(change(&mut settings, "other", 1.0), Outcome::Nothing);
    }

    /// Two controls on one field or under one name would undo each other.
    #[test]
    fn no_two_controls_share_a_name_or_a_setting() {
        let mut ids = std::collections::BTreeSet::new();
        for item in controls() {
            let (id, flip): (_, fn(&Item, &mut Settings)) = match item {
                Switch(id, ..) => (*id, |item, settings| {
                    if let Switch(_, _, field) = item {
                        *field(settings) ^= true;
                    }
                }),
                Slider(id, _, field, [min, max, _], ..) => {
                    let mut settings = Settings::default();
                    assert!((*min..=*max).contains(field(&mut settings)), "{id}");
                    (*id, |item, settings| {
                        if let Slider(_, _, field, ..) = item {
                            *field(settings) += 1.0;
                        }
                    })
                }
                _ => continue,
            };
            assert!(ids.insert(id), "{id}");
            let mut settings = Settings::default();
            flip(item, &mut settings);
            let changed = controls()
                .filter(|other| {
                    let mut plain = Settings::default();
                    match other {
                        Switch(_, _, field) => *field(&mut settings) != *field(&mut plain),
                        Slider(_, _, field, ..) => *field(&mut settings) != *field(&mut plain),
                        _ => false,
                    }
                })
                .count();
            assert_eq!(changed, 1, "{id}");
        }
    }

    #[test]
    fn changing_a_value_by_hand_leaves_the_profile_and_the_view_does_not() {
        let mut settings = Settings::default();
        change(&mut settings, "view", 12.0);
        change(&mut settings, "boost", 0.0);
        assert_eq!(settings.boost.profile, Profile::Balanced);
        change(&mut settings, "profile", 1.0);
        assert_eq!(settings.boost.profile, Profile::Fast);
        assert!(settings.boost.values.no_clouds);
        change(&mut settings, "clouds", 0.0);
        assert_eq!(settings.boost.profile, Profile::Own);
        assert!(!settings.boost.values.no_clouds && settings.boost.values.no_leaves);
        assert_eq!(settings.boost.view, 12.0);
    }

    #[test]
    fn a_slider_says_in_words_when_it_leaves_the_game_alone() {
        let view = [VIEW_OFF, MAX_VIEW, 1.0];
        assert_eq!(amount(VIEW_OFF, view, "", Low("Spiel")), "Spiel");
        assert_eq!(amount(12.0, view, "", Low("Spiel")), "12");
        assert_eq!(amount(2.5, [1.5, 10.0, 0.5], "x", Plain), "2,5x");
    }

    #[test]
    fn every_page_fits_into_the_menu() {
        for (name, items) in PAGES {
            assert!(items.iter().map(rows).sum::<f64>() <= PAGE_HEIGHT, "{name}");
        }
    }

    /// The widest letters of the game's font advance by six units; a longer name would break into
    /// a second line that the row hides.
    #[test]
    fn every_name_fits_into_its_row() {
        for item in controls() {
            let (name, room) = match item {
                Switch(_, name, _) => (*name, 220.0),
                Slider(_, name, ..) => (*name, TRACK[0] - EDGE - 4.0),
                Key(_, name, _) => (*name, 190.0),
                _ => continue,
            };
            assert!(name.chars().count() as f64 * 6.0 <= room, "{name}");
        }
    }

    #[test]
    fn the_title_shows_the_version_of_the_package() {
        assert!(include_str!("../mod.toml").contains(&format!("version = \"{VERSION}\"")));
        assert!(document().contains(&format!("Turbo-Helfer {VERSION}")));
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

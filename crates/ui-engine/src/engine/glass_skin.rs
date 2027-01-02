//! Draws container screens as glass: the panel, slot, button and scrollbar art of vanilla's
//! screens is replaced by rounded translucent shapes at the same places. Layout and hit regions
//! stay vanilla's; icons, arrows and art this module does not know draw as usual.

use std::collections::BTreeMap;

use json_ui::{Draw, DrawNode};
use serde_json::{Value, json};
use ui::{UiVisual, container_glass::ContainerGlass};

use super::{
    Canvas,
    glass::Backdrop,
    rounded::RoundedPaint,
    screen::{CustomDraw, PaintError},
};

mod switch;
use switch::{Switch, switch};

/// Width of the bright rim that stands for the lens edge of a pane, in GUI pixels.
const RIM: f32 = 1.5;
/// A slot's gap to its cell on each side, in GUI pixels, so neighbours do not touch.
const SLOT_GAP: f32 = 0.5;
/// How far vanilla's top tabs reach into the pane below them, with a gap to it, in GUI pixels.
const TAB_OVERLAP: f32 = 5.0;
/// Opacity a hover text keeps behind its words, whatever the panels' tint.
const TOOLTIP_ALPHA: u8 = 225;

/// What a vanilla texture stands for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Part {
    /// A screen's own pane.
    Panel,
    /// A darker area inside a pane: lists, text boxes, the player's picture.
    Well,
    Slot(SlotTone),
    /// The highlight of the slot under the pointer, and its outline.
    Hover,
    Outline,
    Button(ButtonState),
    Tab {
        front: bool,
        /// Above its pane rather than beside it.
        top: bool,
    },
    Handle,
    Switch(Switch),
    /// Art the glass leaves out.
    Nothing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SlotTone {
    Plain,
    Deep,
    /// An ingredient the selected recipe still needs.
    Missing,
    Selected,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ButtonState {
    Idle,
    Hover,
    Pressed,
    Warning,
}

/// The part a texture draws in vanilla's container screens; `control` is the control's name.
pub(super) fn part(texture: &str, control: &str) -> Option<Part> {
    use ButtonState::{Hover, Idle, Pressed, Warning};
    use SlotTone::{Deep, Missing, Plain, Selected};
    let name = texture.strip_prefix("textures/ui/")?;
    Some(match name {
        "dialog_background_opaque"
        | "dialog_background_opaque_overlap_bottom"
        | "background_panel" => Part::Panel,
        "recipe_back_panel"
        | "recipe_book_pane_bg"
        | "toolbar_background"
        | "player_preview_border"
        | "edit_box_indent"
        | "default_indent"
        | "header_bar"
        | "ScrollRail"
        | "ScrollGutterWithBG"
        | "ScrollBox" => Part::Well,
        "edit_box_indent_hover" => Part::Button(Idle),
        "cell_image" | "cell_image_normal" | "recipe_book_item_bg" => Part::Slot(Plain),
        "cell_image_invert" | "cell_image_darkgrey" => Part::Slot(Deep),
        "cell_image_red" => Part::Slot(Missing),
        "recipe_book_touch_cell_selected" => Part::Slot(Selected),
        "highlight_slot" => Part::Hover,
        "focus_border_white" | "square_image_border_white" => Part::Outline,
        "ScrollHandle" => Part::Handle,
        "button_borderless_light"
        | "button_borderless_dark"
        | "recipe_book_button_borderless_light"
        | "recipe_book_light_button"
        | "recipe_book_dark_button"
        | "beacon_button_default"
        | "background_with_border" => Part::Button(Idle),
        "button_borderless_lighthover"
        | "button_borderless_darkhover"
        | "recipe_book_button_borderless_lighthover"
        | "beacon_button_hover" => Part::Button(Hover),
        "button_borderless_lightpressed"
        | "button_borderless_lightpressednohover"
        | "button_borderless_darkpressed"
        | "button_borderless_darkpressednohover"
        | "recipe_book_button_borderless_lightpressed"
        | "recipe_book_button_borderless_lightpressednohover"
        | "recipe_book_dark_button_pressed"
        | "beacon_button_pressed" => Part::Button(Pressed),
        "recipe_book_red_button" => Part::Button(Warning),
        // The black square behind the player's picture hides the rounded well below it.
        "Black" if control == "player_bg" => Part::Nothing,
        // The square line and shadow over a list, which has a rounded edge of its own.
        "White" if matches!(control, "top_overlay" | "top_shadow") => Part::Nothing,
        _ if let Some(switch) = switch(name) => Part::Switch(switch),
        _ => {
            let (side, tab) = ["TabTop", "TabLeft", "TabRight"]
                .iter()
                .find_map(|side| Some((*side, name.strip_prefix(side)?)))?;
            Part::Tab {
                front: tab.starts_with("Front"),
                top: side == "TabTop",
            }
        }
    })
}

/// Whether `texture` is the picture on a tab above a pane; `key` is the control's path.
fn is_tab_icon(texture: &str, key: &str) -> bool {
    (texture.starts_with("textures/ui/icon_recipe_") || texture == "textures/ui/magnifyingGlass")
        && key.split('/').any(|part| part.contains("_tab"))
}

/// A rounded shape's renderer properties.
fn properties<const N: usize>(values: [(&str, Value); N]) -> BTreeMap<String, Value> {
    values
        .into_iter()
        .map(|(name, value)| (name.to_owned(), value))
        .collect()
}

/// A colour as renderers read it.
fn color([r, g, b, a]: [u8; 4]) -> Value {
    json!([r, g, b, a].map(|channel| f64::from(channel) / 255.0))
}

/// `dest` smaller by `by` on every side, or larger where it is negative.
fn inset([x0, y0, x1, y1]: [f32; 4], by: f32) -> [f32; 4] {
    let by = by.min((x1 - x0) * 0.25).min((y1 - y0) * 0.25);
    [x0 + by, y0 + by, x1 - by, y1 - by]
}

/// `tint` mixed towards white by `share`, covering a little more.
fn lit(tint: [u8; 4], share: f32) -> [u8; 4] {
    let mix = |channel: u8| (f32::from(channel) + (255.0 - f32::from(channel)) * share) as u8;
    let [r, g, b, a] = tint;
    [mix(r), mix(g), mix(b), mix(a).max(a)]
}

impl Canvas<'_> {
    /// Draws glass in place of the sprite of `texture`. Of an image cut into slices only the
    /// first piece draws, over the whole image. Returns whether the sprite is dealt with.
    pub(super) fn glass_sprite(
        &mut self,
        node: &DrawNode,
        drawn: &json_ui::Animated,
        texture: &str,
        opacity: f32,
    ) -> Result<bool, PaintError> {
        let Some(glass) = self.art.glass.filter(|_| drawn.transform.is_none()) else {
            return Ok(false);
        };
        let Some(part) = part(texture, &node.name) else {
            return Ok(self.light_icon(glass, node, drawn, texture, opacity)?
                || self.tab_icon(node, drawn, texture, opacity)?);
        };
        let whole = drawn.slice.unwrap_or(drawn.dest);
        let (x, y) = (whole.x - drawn.dest.x, whole.y - drawn.dest.y);
        let dest = self.snapped(&whole);
        if x.abs() < 1e-6 && y.abs() < 1e-6 && dest[2] > dest[0] && dest[3] > dest[1] {
            self.glass_part(glass, part, dest, opacity)?;
        }
        Ok(true)
    }

    /// Vanilla's dark grey close button is hard to see on dark glass; its light twin is not.
    fn light_icon(
        &mut self,
        glass: ContainerGlass,
        node: &DrawNode,
        drawn: &json_ui::Animated,
        texture: &str,
        opacity: f32,
    ) -> Result<bool, PaintError> {
        let Draw::Sprite { uv, filter, .. } = &node.draw else {
            return Ok(false);
        };
        let states = ["default", "hover", "pressed"];
        let close = texture
            .strip_prefix("textures/ui/close_button_")
            .is_some_and(|state| states.contains(&state));
        let light = format!("{texture}_light");
        if !close || !glass.is_dark() || self.textures.sprite(&light).is_none() {
            return Ok(false);
        }
        let tint = [255, 255, 255, (255.0 * opacity.clamp(0.0, 1.0)) as u8];
        let dest = self.snapped(&drawn.dest);
        match self.sprite(&light, drawn.uv.unwrap_or(*uv), tint, *filter) {
            Some(visual) => self.push(visual, dest).map(|()| true),
            None => Ok(false),
        }
    }

    /// The icon on a recipe book tab, moved to the middle of the shorter glass tab.
    fn tab_icon(
        &mut self,
        node: &DrawNode,
        drawn: &json_ui::Animated,
        texture: &str,
        opacity: f32,
    ) -> Result<bool, PaintError> {
        let Draw::Sprite {
            uv, color, filter, ..
        } = &node.draw
        else {
            return Ok(false);
        };
        if !is_tab_icon(texture, &node.key) {
            return Ok(false);
        }
        let [r, g, b, a] = drawn.color.unwrap_or(*color);
        let color = [r, g, b, (f32::from(a) * opacity.clamp(0.0, 1.0)) as u8];
        let uv = drawn.uv.unwrap_or(*uv);
        let [x0, y0, x1, y1] = self.snapped(&drawn.dest);
        let up = (TAB_OVERLAP * 0.5 * self.px).round();
        let dest = [x0, y0 - up, x1, y1 - up];
        if self.paint_native_sprite(texture, uv, color, *filter, dest, drawn.repeat)? {
            return Ok(true);
        }
        match self.sprite_with_repeat(texture, uv, color, *filter, drawn.repeat) {
            Some(visual) => self.push(visual, dest).map(|()| true),
            None => Ok(false),
        }
    }

    fn glass_part(
        &mut self,
        glass: ContainerGlass,
        part: Part,
        dest: [f32; 4],
        opacity: f32,
    ) -> Result<(), PaintError> {
        let white = |alpha: u8| [255, 255, 255, alpha];
        // Recesses darken dark glass and light glass alike, more gently on the light one.
        let shade = |alpha: u8| [0, 0, 0, if glass.is_dark() { alpha } else { alpha / 3 }];
        let small = glass.radius * 0.5;
        let mut shape = |by: f32, radius: f32, fill, edge| {
            self.glass_shape(inset(dest, by * self.px), radius, fill, edge, opacity)
        };
        match part {
            Part::Nothing => Ok(()),
            Part::Switch(switch) => self.glass_switch(glass, switch, dest, opacity),
            Part::Panel => self.glass_panel(glass, dest, opacity),
            Part::Well => shape(0.0, small, shade(70), white(36)),
            Part::Slot(tone) => {
                let (fill, edge) = match tone {
                    SlotTone::Plain => (white(40), white(78)),
                    SlotTone::Deep => (shade(60), white(40)),
                    SlotTone::Missing => ([255, 86, 86, 96], [255, 170, 170, 150]),
                    SlotTone::Selected => ([150, 180, 255, 120], [214, 226, 255, 210]),
                };
                shape(SLOT_GAP, small, fill, edge)
            }
            Part::Hover => shape(-SLOT_GAP, small, white(84), white(0)),
            Part::Outline => shape(SLOT_GAP, small, white(0), white(225)),
            Part::Button(state) => {
                let (fill, edge) = match state {
                    ButtonState::Idle => (white(38), white(70)),
                    ButtonState::Hover => (white(84), white(170)),
                    ButtonState::Pressed => (white(116), white(210)),
                    ButtonState::Warning => ([255, 86, 86, 110], [255, 170, 170, 170]),
                };
                shape(0.0, small, fill, edge)
            }
            Part::Tab { front, top } => {
                let (fill, edge) = if front {
                    (white(74), white(120))
                } else {
                    (white(22), white(44))
                };
                let mut tab = inset(dest, SLOT_GAP * self.px);
                if top {
                    tab[3] -= (TAB_OVERLAP * self.px).min((tab[3] - tab[1]) * 0.5);
                }
                self.glass_shape(tab, small, fill, edge, opacity)
            }
            Part::Handle => shape(0.0, small, white(190), white(230)),
        }
    }

    /// One pane: a soft shadow, a bright and barely blurred rim like the edge of a lens, the
    /// blurred world inside it, a tint lit from above and a fine highlight along the top.
    fn glass_panel(
        &mut self,
        glass: ContainerGlass,
        dest: [f32; 4],
        opacity: f32,
    ) -> Result<(), PaintError> {
        let (rim, inner) = if glass.is_dark() {
            (1.35, 0.95)
        } else {
            (1.5, 1.15)
        };
        let radius = glass.radius;
        let blur = f64::from(glass.blur);
        self.pane(
            dest,
            properties([
                ("radius", json!(radius)),
                ("blur", json!(blur * 0.25)),
                ("saturation", json!(1.6)),
                ("brightness", json!(rim)),
            ]),
            opacity,
        )?;
        self.pane(
            inset(dest, RIM * self.px),
            properties([
                ("radius", json!((radius - RIM).max(0.0))),
                ("blur", json!(blur)),
                ("saturation", json!(1.4)),
                ("brightness", json!(inner)),
            ]),
            opacity,
        )?;
        let fill = properties([
            ("radius", json!(radius)),
            ("#color", color(lit(glass.tint, 0.14))),
            ("#color2", color(glass.tint)),
            ("border_width", json!(0.75)),
            ("border_color", color([255, 255, 255, 84])),
            ("shadow_color", color([0, 0, 0, 90])),
            ("shadow_offset", json!([0, 3])),
            ("shadow_blur", json!(7)),
        ]);
        self.rounded_node(dest, &fill, opacity)?;
        let inner = inset(dest, 0.75 * self.px);
        let shine = RoundedPaint {
            size: [inner[2] - inner[0], inner[3] - inner[1]],
            radius: (radius - 0.75).max(0.0) * self.px,
            fill: [0; 4],
            border: 0.0,
            border_color: [0; 4],
        };
        let light = [255, 255, 255, (150.0 * opacity.clamp(0.0, 1.0)) as u8];
        match self.highlight(shine, light, 0.75 * self.px) {
            Some(mesh) => self.push(UiVisual::Mesh(mesh), inner),
            None => Ok(()),
        }
    }

    /// The glass box of a hover text. It lies over the panels, so it covers more than they do.
    pub(super) fn glass_tooltip(
        &mut self,
        glass: ContainerGlass,
        dest: [f32; 4],
        opacity: f32,
    ) -> Result<(), PaintError> {
        let fill = if glass.is_dark() {
            [glass.tint[0], glass.tint[1], glass.tint[2], TOOLTIP_ALPHA]
        } else {
            // Item names come in light colours, so their box stays dark.
            [26, 30, 42, TOOLTIP_ALPHA]
        };
        let edge = [255, 255, 255, 96];
        self.glass_shape(dest, glass.radius * 0.5, fill, edge, opacity)
    }

    /// Draws one `cinnabar_glass` pane; its own backdrop replaces what lies under it.
    fn pane(
        &mut self,
        dest: [f32; 4],
        data: BTreeMap<String, Value>,
        opacity: f32,
    ) -> Result<(), PaintError> {
        let node = CustomDraw {
            suppressed: false,
            key: "",
            renderer: ui::mod_panel::backdrop::GLASS_RENDERER,
            data: &data,
            dest,
            opacity,
        };
        self.glass(&node, Backdrop::default())
    }

    fn glass_shape(
        &mut self,
        dest: [f32; 4],
        radius: f32,
        fill: [u8; 4],
        edge: [u8; 4],
        opacity: f32,
    ) -> Result<(), PaintError> {
        let data = properties([
            ("radius", json!(radius)),
            ("#color", color(fill)),
            ("border_width", json!(0.5)),
            ("border_color", color(edge)),
        ]);
        self.rounded_node(dest, &data, opacity)
    }

    fn rounded_node(
        &mut self,
        dest: [f32; 4],
        data: &BTreeMap<String, Value>,
        opacity: f32,
    ) -> Result<(), PaintError> {
        let node = CustomDraw {
            suppressed: false,
            key: "",
            renderer: json_ui::rounded::RENDERER,
            data,
            dest,
            opacity,
        };
        self.custom(&node, &mut [])
    }
}

#[cfg(test)]
#[path = "glass_skin_tests.rs"]
mod tests;

//! Glass switches: a pill with a round knob, which carries the crafting table or furnace of the
//! recipe books' own switches.

use ui::container_glass::ContainerGlass;

use super::super::{Canvas, screen::PaintError};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in super::super) struct Switch {
    pub(super) on: bool,
    pub(super) hover: bool,
    pub(super) picture: Option<Picture>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in super::super) enum Picture {
    CraftingTable,
    Furnace,
}

/// The switch a texture name, without its folder, draws in one of its four states.
pub(super) fn switch(name: &str) -> Option<Switch> {
    let (picture, on, hover) = match name {
        "toggle_off" => (None, false, false),
        "toggle_off_hover" => (None, false, true),
        "toggle_on" => (None, true, false),
        "toggle_on_hover" => (None, true, true),
        "craft_toggle_off" => (Some(Picture::CraftingTable), false, false),
        "craft_toggle_off_hover" => (Some(Picture::CraftingTable), false, true),
        "craft_toggle_on" => (Some(Picture::CraftingTable), true, false),
        "craft_toggle_on_hover" => (Some(Picture::CraftingTable), true, true),
        "furnace_toggle_off" => (Some(Picture::Furnace), false, false),
        "furnace_toggle_off_hover" => (Some(Picture::Furnace), false, true),
        "furnace_toggle_on" => (Some(Picture::Furnace), true, false),
        "furnace_toggle_on_hover" => (Some(Picture::Furnace), true, true),
        _ => return None,
    };
    Some(Switch { on, hover, picture })
}

/// The knob of a switch over `dest`: a square as high as it, at the side of its state.
fn knob([x0, y0, x1, y1]: [f32; 4], on: bool) -> [f32; 4] {
    let side = (y1 - y0).min((x1 - x0) * 0.6);
    let middle = (y0 + y1) * 0.5;
    let left = if on { x1 - side } else { x0 };
    [left, middle - side * 0.5, left + side, middle + side * 0.5]
}

impl Canvas<'_> {
    pub(super) fn glass_switch(
        &mut self,
        glass: ContainerGlass,
        switch: Switch,
        dest: [f32; 4],
        opacity: f32,
    ) -> Result<(), PaintError> {
        let px = self.px;
        let rounded = |rect: [f32; 4]| glass.radius.min((rect[3] - rect[1]) * 0.5 / px);
        let knob = knob(dest, switch.on);
        // The track lies a little inside the knob's height.
        let rim = (knob[3] - knob[1]) * 0.14;
        let track = [dest[0], knob[1] + rim, dest[2], knob[3] - rim];
        let lit = u8::from(switch.hover) * 50;
        let (fill, edge) = if switch.on {
            ([112, 224, 140, 120 + lit], [190, 255, 206, 150 + lit])
        } else {
            ([255, 255, 255, 30 + lit], [255, 255, 255, 80 + lit])
        };
        self.glass_shape(track, rounded(track), fill, edge, opacity)?;
        let (fill, edge) = ([255, 255, 255, 150 + lit], [255, 255, 255, 205 + lit]);
        self.glass_shape(knob, rounded(knob), fill, edge, opacity)?;
        let Some(picture) = switch.picture else {
            return Ok(());
        };
        let side = knob[3] - knob[1];
        // A part of the knob's square, in sixteenths.
        let part = |[x, y, w, h]: [f32; 4]| {
            let at = |origin: f32, units: f32| origin + side * units / 16.0;
            [
                at(knob[0], x),
                at(knob[1], y),
                at(knob[0], x + w),
                at(knob[1], y + h),
            ]
        };
        let mut draw = |area, radius: f32, color: [u8; 4]| {
            let radius = radius.min(glass.radius) * side / (16.0 * px);
            self.glass_shape(part(area), radius, color, [0; 4], opacity)
        };
        match picture {
            Picture::CraftingTable => {
                draw([4.0, 4.0, 8.0, 8.0], 1.5, [110, 68, 36, 255])?;
                for (x, y) in [(5.0, 5.0), (8.5, 5.0), (5.0, 8.5), (8.5, 8.5)] {
                    draw([x, y, 2.5, 2.5], 0.5, [214, 158, 96, 255])?;
                }
                Ok(())
            }
            Picture::Furnace => {
                draw([4.0, 4.0, 8.0, 8.0], 1.5, [92, 94, 102, 255])?;
                draw([5.5, 8.0, 5.0, 3.0], 1.0, [255, 158, 60, 255])
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_state_of_a_switch_is_known() {
        let table = Some(Picture::CraftingTable);
        assert_eq!(
            switch("craft_toggle_on_hover"),
            Some(Switch {
                on: true,
                hover: true,
                picture: table
            })
        );
        assert!(!switch("furnace_toggle_off").unwrap().on);
        assert_eq!(switch("toggle_on").unwrap().picture, None);
        for other in ["craft_toggle", "toggle_on_locked", "craft_arrow"] {
            assert_eq!(switch(other), None, "{other}");
        }
    }

    /// The recipe book's switch is 29 by 17 units: on lies right, off lies left.
    #[test]
    fn the_knob_lies_at_the_side_of_its_state() {
        let dest = [10.0, 20.0, 39.0, 37.0];
        assert_eq!(knob(dest, true), [22.0, 20.0, 39.0, 37.0]);
        assert_eq!(knob(dest, false), [10.0, 20.0, 27.0, 37.0]);
    }
}

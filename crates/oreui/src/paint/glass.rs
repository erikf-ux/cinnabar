//! The glass look of the menus. Routes keep painting flat boxes; with the look on, each box
//! becomes what it stands for: a pane of blurred world, a recess in one, or a veil over it.

use super::{Bounds, Canvas, PaintError, Rgba, UiVisual};
use crate::theme::{Appearance, DESTRUCTIVE, GUI_PIXELS_PER_REM};
use ui::container_glass::ContainerGlass;
use ui_engine::engine::glass::{Backdrop, GlassSurface, RoundedBox};

/// Boxes at most this high or wide, in rem, are lines rather than surfaces.
const LINE: f32 = 0.45;
/// The share of its short side a corner may take, so that small boxes do not turn into discs.
const ROUNDEST: f32 = 0.35;
/// What a pane over other panes covers: their words would show through thinner glass.
const OVER_COVER: u8 = 238;
/// What a pane covers at least: menus write in light colours over any world.
const MIN_COVER: u8 = 105;
const EDGE: Rgba = [255, 255, 255, 76];

/// The look and what this frame has painted with it.
#[derive(Default)]
pub(in super::super) struct Glass {
    look: Option<ContainerGlass>,
    window: [f32; 2],
    /// The panes painted so far by their first node, in window coordinates.
    panes: Vec<(usize, Bounds)>,
    /// From this node on, panes lie over others, as a dialog's do.
    over: Option<usize>,
    /// Surfaces that may still change their extent: their first node, node count and colour.
    surfaces: Vec<(usize, usize, Rgba)>,
}

/// What a flat box stands for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Meaning {
    /// Paint it as it is.
    Plain(Rgba),
    /// An outline or shadow that glass does without.
    Nothing,
    Pane(Rgba),
    /// The ground of a field, row or button inside a pane.
    Recess,
    /// A lighter, darker or coloured area inside a pane.
    Veil(Rgba),
}

fn lightness([r, g, b, _]: Rgba) -> i32 {
    (i32::from(r) + i32::from(g) + i32::from(b)) / 3
}

fn neutral([r, g, b, _]: Rgba) -> bool {
    r.max(g).max(b) - r.min(g).min(b) <= 28
}

/// The veil that sets a neutral surface off from its pane as its own colour did.
fn veil(color: Rgba) -> Rgba {
    let alpha = ((lightness(color) - 32) * 3 / 2).clamp(0, 104) as u8;
    [255, 255, 255, alpha]
}

/// Reads a box of `size` rem by its colour; `inside` is whether a pane already holds it.
fn meaning(size: [f32; 2], color: Rgba, inside: bool) -> Meaning {
    let (light, grey) = (lightness(color), neutral(color));
    if size[0].min(size[1]) <= LINE {
        let shadow = if grey { 100 } else { 76 };
        return match light {
            _ if color[3] > 40 && (light <= shadow || color == DESTRUCTIVE.shadow) => {
                Meaning::Nothing
            }
            140..=235 if grey && color[3] == 255 => {
                Meaning::Plain([color[0], color[1], color[2], 60])
            }
            _ => Meaning::Plain(color),
        };
    }
    match (inside, grey) {
        (false, true) => Meaning::Pane([0; 4]),
        (false, false) => Meaning::Pane(color),
        (true, true) if light <= 26 => Meaning::Recess,
        (true, true) => match veil(color) {
            [.., 0] => Meaning::Nothing,
            [r, g, b, a] => {
                Meaning::Veil([r, g, b, (u16::from(a) * u16::from(color[3]) / 255) as u8])
            }
        },
        (true, false) => {
            let [r, g, b, a] = color;
            Meaning::Veil([r, g, b, (u16::from(a) * 200 / 255) as u8])
        }
    }
}

impl Canvas<'_> {
    /// Draws everything from here on as glass, for a window of `window` logical pixels.
    pub(in super::super) fn set_glass(&mut self, look: Option<ContainerGlass>, window: [f32; 2]) {
        self.glass = Glass {
            look,
            window,
            ..Glass::default()
        };
    }

    pub(in super::super) fn is_glass(&self) -> bool {
        self.glass.look.is_some()
    }

    /// Selects the palette; glass is dark whatever the saved appearance.
    pub(in super::super) fn set_dark(&mut self, dark: bool) {
        self.appearance = Appearance::from_dark(dark || self.is_glass());
    }

    /// Marks a canvas that paints over a menu drawn before it.
    pub(in super::super) fn lie_over_panes(&mut self) {
        self.glass.over = Some(0);
    }

    /// Starts a layer over everything painted so far, as a dialog's dimmed ground does.
    pub(super) fn cover_panes(&mut self) {
        self.forget_withdrawn();
        if !self.glass.panes.is_empty() {
            self.glass.over = Some(self.nodes.len());
            self.glass.panes.clear();
        }
    }

    /// Drops what belongs to nodes a route took back to paint again.
    fn forget_withdrawn(&mut self) {
        let painted = self.nodes.len();
        self.glass.panes.retain(|(first, _)| *first < painted);
        self.glass.surfaces.retain(|(first, ..)| *first < painted);
        self.glass.over = self.glass.over.filter(|first| *first <= painted);
    }

    /// Whether the look paints `bounds`; otherwise the caller paints it flat.
    pub(super) fn glass_fill(&mut self, bounds: Bounds, color: Rgba) -> Result<bool, PaintError> {
        let Some(look) = self.glass.look else {
            return Ok(false);
        };
        let size = [bounds[2] - bounds[0], bounds[3] - bounds[1]];
        // What dims or covers the whole window stays what it is.
        if (0..2).all(|axis| size[axis] >= self.glass.window[axis] - 1.0) {
            return Ok(false);
        }
        self.forget_withdrawn();
        let first = self.nodes.len();
        let visuals = self.surface(look, first, bounds, color);
        for (bounds, visual) in visuals {
            self.push(bounds, visual)?;
        }
        let count = self.nodes.len() - first;
        if count > 0 {
            self.glass.surfaces.push((first, count, color));
        }
        Ok(true)
    }

    /// Paints the surface whose first node is `first` again at its final extent. Whether the
    /// look painted it.
    pub(super) fn glass_resize(
        &mut self,
        first: usize,
        bounds: Bounds,
    ) -> Result<bool, PaintError> {
        let Some(look) = self.glass.look else {
            return Ok(false);
        };
        let surfaces = &self.glass.surfaces;
        let Some(&(_, count, color)) = surfaces.iter().rev().find(|(at, ..)| *at == first) else {
            return Ok(true);
        };
        // Its own first extent holds nothing else yet.
        self.glass.panes.retain(|(at, _)| *at != first);
        let visuals = self.surface(look, first, bounds, color);
        for (index, (bounds, visual)) in visuals.into_iter().take(count).enumerate() {
            let area = self.local(bounds)?;
            let node = &mut self.nodes[first + index];
            *node = ui::UiNode::new(node.id(), node.parent(), area).with_visual(visual);
        }
        Ok(true)
    }

    /// An outline of `width` rem around `b`, rounded like the box it belongs to.
    pub(super) fn glass_frame(
        &mut self,
        b: Bounds,
        width: f32,
        color: Rgba,
    ) -> Result<bool, PaintError> {
        let Some(look) = self.glass.look else {
            return Ok(false);
        };
        let size = [b[2] - b[0], b[3] - b[1]];
        if lightness(color) <= 75 || size[0] <= 0.0 || size[1] <= 0.0 {
            return Ok(true);
        }
        let shape = RoundedBox {
            size,
            radius: self.corner(look, b),
            fill: [0; 4],
            edge: (self.r(width), self.faded(color)),
        };
        if let Some(mesh) = self.glass_geometry().rounded(shape) {
            self.push(b, UiVisual::Mesh(mesh))?;
        }
        Ok(true)
    }

    fn glass_geometry(&self) -> GlassSurface {
        GlassSurface {
            dpi_scale: self.metrics.dpi_scale.get(),
            solid_page: self.solid_page,
        }
    }

    /// A box's corner radius; a bar across the whole window keeps square corners.
    fn corner(&self, look: ContainerGlass, b: Bounds) -> f32 {
        let [width, height] = [b[2] - b[0], b[3] - b[1]];
        if width >= self.glass.window[0] - 1.0 {
            return 0.0;
        }
        (look.radius * self.rem / GUI_PIXELS_PER_REM).min(width.min(height) * ROUNDEST)
    }

    /// `color` at the opacity of a screen that fades in. Meshes carry their colours, so this
    /// happens before they are built.
    fn faded(&self, [r, g, b, a]: Rgba) -> Rgba {
        let alpha = f32::from(a) * self.alpha.clamp(0.0, 1.0);
        [r, g, b, alpha.round() as u8]
    }

    /// The nodes that draw a flat box as glass; remembers it if it is a pane.
    fn surface(
        &mut self,
        look: ContainerGlass,
        first: usize,
        b: Bounds,
        color: Rgba,
    ) -> Vec<(Bounds, UiVisual)> {
        let color = self.appearance.surface(color);
        let size = [b[2] - b[0], b[3] - b[1]];
        let slack = self.r(0.1);
        // A list's rows reach past its pane where it cuts them off.
        let seen = self.clipped(b);
        let inside = self.glass.panes.iter().any(|(_, pane)| {
            seen[0] >= pane[0] - slack
                && seen[1] >= pane[1] - slack
                && seen[2] <= pane[2] + slack
                && seen[3] <= pane[3] + slack
        });
        let radius = self.corner(look, b);
        let geometry = self.glass_geometry();
        let line = self.r(0.12);
        let rounded = |fill: Rgba, edge: Rgba| {
            geometry
                .rounded(RoundedBox {
                    size,
                    radius,
                    fill: self.faded(fill),
                    edge: (line, self.faded(edge)),
                })
                .map(|mesh| (b, UiVisual::Mesh(mesh)))
        };
        match meaning(size.map(|side| side / self.rem), color, inside) {
            Meaning::Nothing => Vec::new(),
            Meaning::Plain(color) => vec![(
                b,
                UiVisual::Solid {
                    texture_page: self.solid_page,
                    color,
                },
            )],
            Meaning::Recess => rounded([0, 0, 0, 56], [255, 255, 255, 46])
                .into_iter()
                .collect(),
            Meaning::Veil(color) => rounded(color, [0; 4]).into_iter().collect(),
            Meaning::Pane(tint) => {
                let [r, g, b_, a] = look.tint;
                let cover = if self.glass.over.is_some() {
                    OVER_COVER
                } else {
                    a.max(MIN_COVER)
                };
                // Glass in the menus is dark whatever the inventory's, and keeps a strong hue.
                let fill = match (tint[3], look.is_dark()) {
                    (0, true) => [r, g, b_, cover],
                    (0, false) => [30, 36, 50, cover],
                    _ => [tint[0], tint[1], tint[2], 176],
                };
                let backdrop = Backdrop {
                    blur: f64::from(look.blur),
                    saturation: 1.4,
                    brightness: 1.0,
                };
                let opacity = self.faded([255; 4])[3];
                let pixel = self.rem / GUI_PIXELS_PER_REM;
                let blurred = geometry.backdrop(size, radius, opacity, backdrop, pixel);
                let shine = self.faded([255, 255, 255, 120]);
                let shine = geometry.highlight(size, radius, shine, line);
                let visuals = [
                    blurred.map(|mesh| (b, UiVisual::Mesh(mesh))),
                    rounded(fill, EDGE),
                    shine.map(|mesh| (b, UiVisual::Mesh(mesh))),
                ];
                self.glass.panes.push((first, b));
                visuals.into_iter().flatten().collect()
            }
        }
    }
}

#[cfg(test)]
mod tests;

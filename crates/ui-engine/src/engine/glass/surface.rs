//! Glass geometry for screens that paint their own nodes instead of JSON-UI.

use std::sync::Arc;

use ui::UiMesh;

use super::{
    super::rounded::{self, RoundedPaint},
    Backdrop, glass_mesh, highlight_mesh,
};

/// A rounded box in logical pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoundedBox {
    pub size: [f32; 2],
    pub radius: f32,
    pub fill: [u8; 4],
    /// Width and colour of the edge inside the box; zero draws none.
    pub edge: (f32, [u8; 4]),
}

/// Builds cached meshes, each normalised to the box it is drawn over.
#[derive(Clone, Copy)]
pub struct GlassSurface {
    pub dpi_scale: f32,
    /// A texture page with a white texel.
    pub solid_page: u16,
}

impl GlassSurface {
    /// The antialiased box itself.
    pub fn rounded(&self, shape: RoundedBox) -> Option<Arc<UiMesh>> {
        rounded::shape(
            RoundedPaint {
                size: shape.size,
                radius: shape.radius,
                fill: shape.fill,
                border: shape.edge.0,
                border_color: shape.edge.1,
            },
            self.dpi_scale,
            self.solid_page,
        )
    }

    /// The processed world inside a rounded outline; `gui_pixel` is a GUI pixel's logical size.
    pub fn backdrop(
        &self,
        size: [f32; 2],
        radius: f32,
        opacity: u8,
        backdrop: Backdrop,
        gui_pixel: f32,
    ) -> Option<Arc<UiMesh>> {
        let paint = backdrop.paint(gui_pixel * self.dpi_scale);
        let (dpi, page) = (self.dpi_scale, self.solid_page);
        glass_mesh(size, radius, opacity, paint, dpi, page)
    }

    /// A `width` line along the inside of the top edge that thins out down the corners.
    pub fn highlight(
        &self,
        size: [f32; 2],
        radius: f32,
        color: [u8; 4],
        width: f32,
    ) -> Option<Arc<UiMesh>> {
        let shape = RoundedPaint {
            size,
            radius,
            fill: [0; 4],
            border: 0.0,
            border_color: [0; 4],
        };
        highlight_mesh(shape, color, width, self.dpi_scale, self.solid_page)
    }
}

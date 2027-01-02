//! The local glass look of container screens, as a mod asks for it.

/// Largest corner radius of a glass panel, in GUI pixels.
pub const MAX_GLASS_RADIUS: f32 = 16.0;
/// Labels darker than this are redrawn in light ink over dark glass.
const DARK_INK: f32 = 110.0;
const LIGHT_LABEL: [u8; 3] = [240, 243, 250];

/// Rounded, translucent panels and slots in place of a container screen's own art.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ContainerGlass {
    /// Blur of the world behind the panels, a Gaussian standard deviation in GUI pixels.
    pub blur: f32,
    /// Panel colour; its alpha is how much of the world it covers.
    pub tint: [u8; 4],
    /// Corner radius of the panels in GUI pixels; slots and buttons round in proportion.
    pub radius: f32,
}

impl ContainerGlass {
    /// Whether light labels read better on this glass than dark ones.
    #[must_use]
    pub fn is_dark(&self) -> bool {
        luminance(self.tint) < 128.0
    }

    /// The ink a label of `color` draws in: dark words turn light on dark glass.
    #[must_use]
    pub fn label(&self, color: [u8; 4]) -> [u8; 4] {
        let neutral = color[..3].iter().max().zip(color[..3].iter().min());
        let neutral = neutral.is_some_and(|(high, low)| high - low < 40);
        if self.is_dark() && neutral && luminance(color) < DARK_INK {
            let [r, g, b] = LIGHT_LABEL;
            [r, g, b, color[3]]
        } else {
            color
        }
    }
}

/// Perceived brightness, 0 to 255.
fn luminance(color: [u8; 4]) -> f32 {
    let [r, g, b, _] = color.map(f32::from);
    0.299 * r + 0.587 * g + 0.114 * b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_dark_grey_words_change_and_only_on_dark_glass() {
        let glass = |tint| ContainerGlass {
            blur: 8.0,
            tint,
            radius: 10.0,
        };
        let dark = glass([20, 24, 34, 120]);
        let light = glass([240, 244, 255, 90]);
        assert!(dark.is_dark() && !light.is_dark());
        let title = [76, 76, 76, 200];
        assert_eq!(dark.label(title), [240, 243, 250, 200]);
        assert_eq!(light.label(title), title);
        for kept in [[255, 255, 255, 255], [170, 0, 0, 255], [0, 0, 170, 255]] {
            assert_eq!(dark.label(kept), kept);
        }
    }
}

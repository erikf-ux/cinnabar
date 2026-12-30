//! Zoom while the key is held; the wheel changes how far.

pub const KEY: &str = "KeyC";
const DEFAULT: f32 = 4.0;
const MIN: f32 = 1.5;
/// The strongest zoom the camera interface allows.
const MAX: f32 = 10.0;
/// One wheel notch.
const STEP: f32 = 1.2;
/// Share of the way left after a second of easing; small is quick.
const LEFT_AFTER_SECOND: f32 = 1e-7;

pub struct Zoom {
    /// The magnification the held key goes to.
    level: f32,
    /// The magnification shown now.
    shown: f32,
}

impl Default for Zoom {
    fn default() -> Self {
        Self {
            level: DEFAULT,
            shown: 1.0,
        }
    }
}

impl Zoom {
    /// Advances one frame and returns the view and look scale to show, `None` for the plain
    /// view. Releasing the key eases out and forgets the wheel.
    pub fn frame(&mut self, held: bool, notches: f32, seconds: f32) -> Option<f32> {
        if held {
            self.level = (self.level * STEP.powf(notches)).clamp(MIN, MAX);
        } else {
            self.level = DEFAULT;
        }
        let goal = if held { self.level } else { 1.0 };
        let left = LEFT_AFTER_SECOND.powf(seconds.clamp(0.0, 1.0));
        self.shown = goal + (self.shown - goal) * left;
        if (self.shown - goal).abs() < 0.005 {
            self.shown = goal;
        }
        (self.shown > 1.0).then(|| (1.0 / self.shown).clamp(0.1, 1.0))
    }

    /// Back to the plain view at once, as when a screen opens.
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn is_idle(&self) -> bool {
        self.shown <= 1.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_key_eases_in_and_out_and_the_wheel_stays_within_the_camera_limits() {
        let mut zoom = Zoom::default();
        assert_eq!(zoom.frame(false, 0.0, 0.016), None);
        let first = zoom.frame(true, 0.0, 0.016).unwrap();
        assert!(first < 1.0 && first > 0.25);
        for _ in 0..60 {
            zoom.frame(true, 0.0, 0.016);
        }
        assert_eq!(zoom.frame(true, 0.0, 0.016), Some(0.25));
        for _ in 0..60 {
            let scale = zoom.frame(true, 5.0, 0.016).unwrap();
            assert!((0.1..=1.0).contains(&scale));
        }
        for _ in 0..60 {
            zoom.frame(true, -5.0, 0.016);
        }
        assert!((zoom.frame(true, 0.0, 0.016).unwrap() - 1.0 / MIN).abs() < 1e-4);
        for _ in 0..60 {
            zoom.frame(false, 0.0, 0.016);
        }
        assert!(zoom.is_idle());
        assert_eq!(zoom.frame(false, 3.0, 0.016), None);
    }
}

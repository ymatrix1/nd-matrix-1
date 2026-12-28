//! Size, radius, type and component colour tokens of the Modern UI, in points.
//!
//! ASSUMED: every value here is the one the widgets used before they became components (issue of
//! the owner's UI polish request); none comes from the hardware. A geometry test per component
//! (`components/gallery`) holds the sizes.

use egui::{Color32, Vec2};

// Control sizes.
pub const ICON_BUTTON: f32 = 24.0;
pub const POWER: f32 = 22.0;
pub const LAYER_POWER: f32 = 18.0;
pub const LED_BOX: f32 = 8.0;
pub const NOTE_BADGE: f32 = 36.0;
pub const FADER_WIDTH: f32 = 20.0;
pub const DRAWBAR_BOX_WIDTH: f32 = 30.0;
pub const DRAWBAR_WIDTH: f32 = 20.0;
pub const SCOPE_HEIGHT: f32 = 40.0;
pub const SELECT_HEIGHT: f32 = 24.0;
/// Push buttons and the path fields beside them. ASSUMED: layout choice (WCAG 2.5.8 target), no
/// hardware source.
pub const BUTTON_HEIGHT: f32 = 24.0;
pub const FIELD_HEIGHT: f32 = 22.0;
pub const MORPH_PILL: Vec2 = Vec2::new(104.0, 22.0);
pub const CHIP_MIN: Vec2 = Vec2::new(22.0, 21.0);
pub const LAYER_LETTER: Vec2 = Vec2::new(20.0, 18.0);
pub const ZONE_BUTTON: Vec2 = Vec2::new(15.0, 16.0);
pub const FLAG_BUTTON: Vec2 = Vec2::new(20.6, 16.0);
pub const STEP_BUTTON: Vec2 = Vec2::new(18.0, 16.0);
pub const OCTAVE_LABEL: Vec2 = Vec2::new(30.0, 16.0);
/// Width of one layer strip row (zones, flags, octave).
pub const STRIP_WIDTH: f32 = 66.0;

// Corner radii.
pub const R_BAR: u8 = 1;
pub const R_CAP: u8 = 2;
pub const R_TINY: u8 = 3;
pub const R_SLOT: u8 = 4;
pub const R_CONTROL: u8 = 5;
pub const R_BUTTON: u8 = 6;
pub const R_BADGE: u8 = 8;
pub const R_CARD: u8 = 9;
pub const R_PILL: u8 = 11;

// Type sizes.
pub const F_TINY: f32 = 8.5;
pub const F_SMALL: f32 = 9.0;
pub const F_CAPTION: f32 = 9.5;
pub const F_LABEL: f32 = 10.0;
pub const F_BODY: f32 = 10.5;
pub const F_TITLE: f32 = 11.0;

// Component colours that do not follow the theme accessors.
/// Text and marks on an accent fill.
pub const INK: Color32 = Color32::from_rgb(9, 11, 16);
pub const LED_OFF: Color32 = Color32::from_rgb(51, 65, 85);
pub const SLATE_DARK: Color32 = Color32::from_rgb(51, 65, 85);
pub const SLATE_CAP: Color32 = Color32::from_rgb(71, 85, 105);
pub const SUN: Color32 = Color32::from_rgb(251, 191, 36);
pub const LIGHT_SURFACE: Color32 = Color32::from_rgb(241, 245, 249);
pub const KNOB_BODY_DARK: Color32 = Color32::from_rgb(28, 35, 50);
pub const METER_TRACK_DARK: Color32 = Color32::from_rgb(35, 44, 62);
pub const METER_TRACK_LIGHT: Color32 = Color32::from_rgb(203, 213, 225);
pub const SCOPE_LINE_DARK: Color32 = Color32::from_rgb(192, 132, 252);
pub const SCOPE_LINE_LIGHT: Color32 = Color32::from_rgb(124, 58, 237);

/// Fill of an inset panel inside a card, dark theme (`from_rgba_unmultiplied`).
pub fn panel_fill_dark() -> Color32 {
    Color32::from_rgba_unmultiplied(11, 14, 20, 185)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn controls_fit_their_strip() {
        let zones = 4.0 * ZONE_BUTTON.x + 3.0 * 2.0;
        let flags = 3.0 * FLAG_BUTTON.x + 2.0 * 2.0;
        let octave = 2.0 * STEP_BUTTON.x + OCTAVE_LABEL.x;
        for width in [zones, flags, octave] {
            assert!(width <= STRIP_WIDTH + 0.01, "{width}");
        }
    }
}

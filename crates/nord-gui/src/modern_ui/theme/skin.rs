//! Visual styles of the Modern UI: colours, radii, spacing and the knob, LED and card finishes
//! behind one set of design tokens. [`Skin::CURRENT`] is the shipped look and stays the default;
//! the others are options the owner picks from (`--ui-style`, `docs/research/ui-style-options.md`).
//!
//! ASSUMED: every value is a design choice; none comes from the hardware or another product. All
//! styles use the two fonts egui bundles.
//!
//! The active skin is per thread (the UI thread), so tests of different skins do not interfere.

use egui::{Color32, Vec2};
use std::cell::Cell;

mod options;
pub mod store;
#[cfg(test)]
mod tests;
pub mod user;

/// How a knob is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KnobFinish {
    /// Thin track, glowing value arc, shaded body.
    Arc,
    /// Solid disc, thin value arc without glow.
    Flat,
    /// Wide soft glow around the value arc.
    Glow,
    /// Scale ticks around a cap, no value arc track.
    Ticks,
}

/// How a status LED is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LedFinish {
    Dot,
    Square,
    /// Dot in a metal bezel with a highlight.
    Jewel,
}

/// How a section card is framed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardFinish {
    /// Accent bar along the top edge.
    AccentBar,
    /// A hairline in the accent colour under the top edge, inset from the corners.
    Hairline,
    /// Accent bar and a soft drop shadow.
    Shadow,
    /// Raised metal: light top edge, dark bottom edge, short accent mark.
    Bevel,
    /// A second frame line inside the border.
    DoubleFrame,
}

/// Colours of one style, dark unless [`Skin::light`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Palette {
    pub chassis: Color32,
    pub surface: Color32,
    pub surface_2: Color32,
    pub surface_3: Color32,
    pub inset: Color32,
    pub window: Color32,
    pub header: Color32,
    pub sidebar: Color32,
    pub top_bar: Color32,
    pub ribbon: Color32,
    pub footer: Color32,
    pub border_subtle: Color32,
    pub border_strong: Color32,
    pub text: Color32,
    pub text_2: Color32,
    pub text_muted: Color32,
    pub organ: Color32,
    pub piano: Color32,
    pub synth: Color32,
    pub fx: Color32,
    pub morph: Color32,
    pub warn: Color32,
    pub gold: Color32,
    pub led_off: Color32,
    pub knob_body: Color32,
    pub knob_body_hover: Color32,
    pub knob_pointer: Color32,
    /// Inset panel inside a card.
    pub panel: Color32,
    pub meter_track: Color32,
    pub scope_line: Color32,
    /// What an accent is blended into for a lit chip.
    pub chip_base: Color32,
    pub banner: Color32,
    pub banner_edge: Color32,
    /// Bed of the keybed.
    pub tray: Color32,
    /// Strip along the top of the keys.
    pub felt: Color32,
}

/// One visual style.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Skin {
    /// Name on the command line.
    pub id: &'static str,
    pub name: &'static str,
    /// Dark text on light surfaces.
    pub light: bool,
    pub colors: Palette,
    pub knob: KnobFinish,
    pub led: LedFinish,
    pub card: CardFinish,
    /// Factor on the corner radius of every control and container.
    pub radius_scale: f32,
    /// Largest corner radius.
    pub radius_max: u8,
    /// Horizontal padding inside chips and buttons.
    pub button_pad: f32,
    /// Knob labels and row captions in the monospace face.
    pub mono_labels: bool,
}

impl Skin {
    pub fn button_padding(&self) -> Vec2 {
        Vec2::new(self.button_pad, 4.0)
    }

    /// The corner radius this style uses where the shipped look uses `r`.
    pub fn radius(&self, r: u8) -> u8 {
        ((f32::from(r) * self.radius_scale).round() as u8).min(self.radius_max)
    }

    pub fn label_family(&self) -> egui::FontFamily {
        if self.mono_labels {
            egui::FontFamily::Monospace
        } else {
            egui::FontFamily::Proportional
        }
    }

    /// The style named `id`.
    pub fn by_id(id: &str) -> Option<&'static Skin> {
        ALL.iter().find(|s| s.id == id).copied()
    }
}

pub use options::{ALL, ALUMINIUM, GRAPHITE, MIDNIGHT, WALNUT};

thread_local! {
    static ACTIVE: Cell<Skin> = const { Cell::new(Skin::CURRENT) };
}

/// The style of this thread's UI.
pub fn active() -> Skin {
    ACTIVE.with(Cell::get)
}

/// Selects the style of this thread's UI. Apply the visuals after a change.
pub fn set_active(skin: Skin) {
    ACTIVE.with(|a| a.set(skin));
}

#[cfg(test)]
mod radius_tests {
    use super::*;

    #[test]
    fn the_shipped_look_keeps_every_radius_and_others_are_capped() {
        for r in [0, 1, 5, 9, 11] {
            assert_eq!(Skin::CURRENT.radius(r), r);
        }
        assert_eq!(MIDNIGHT.radius(11), MIDNIGHT.radius_max);
        assert_eq!(GRAPHITE.radius(9), 2);
    }
}

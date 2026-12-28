//! LED ladders and indicator LEDs of the layer strips (manual p.7, p.18, p.21, p.45).
//!
//! All of them are painted into space the widgets already leave free, so the bay keeps its height.

use super::theme::{self, accent_organ};
use egui::{Color32, Painter, Pos2, Rect, Ui, Vec2};

/// LEDs of a drawbar ladder (manual p.21).
pub const DRAWBAR_LEDS: usize = 8;

/// Segments of a layer level ladder.
///
/// ASSUMED: 11 (`docs/specs/visual-style-and-panel.md` 4.1); the manual only says "LED graph"
/// (p.18). A panel photo count would confirm it.
pub const LEVEL_LEDS: usize = 11;

/// Lit segments of a level ladder for `level` in `0..=1`.
///
/// ASSUMED: any level above zero lights the first segment, then equal steps of the fader travel.
/// A hardware recording of the ladder against the fader would confirm it.
pub fn level_segments(level: f32) -> usize {
    (level.clamp(0.0, 1.0) * LEVEL_LEDS as f32).ceil() as usize
}

fn unlit() -> Color32 {
    theme::border_subtle()
}

/// Mask of the first `value` LEDs of a drawbar ladder.
pub fn first_leds(value: u8) -> u8 {
    (0xFF_u16 >> (DRAWBAR_LEDS - usize::from(value).min(DRAWBAR_LEDS))) as u8
}

/// The ladder left of a drawbar track: LED 1 at the top, LED `n + 1` lit by bit `n` of `mask`.
pub fn drawbar_ladder(painter: &Painter, track: Rect, mask: u8) {
    let step = track.height() / DRAWBAR_LEDS as f32;
    for i in 0..DRAWBAR_LEDS {
        let led = Rect::from_min_size(
            Pos2::new(track.left() - 4.5, track.top() + i as f32 * step + 1.0),
            Vec2::new(3.0, step - 2.0),
        );
        let fill = if mask & (1 << i) != 0 {
            accent_organ()
        } else {
            unlit()
        };
        painter.rect_filled(led, crate::modern_ui::theme::corner(1), fill);
    }
}

/// Where a level ladder sits right of its fader: the space before it and the LED width.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lane {
    pub gap: f32,
    pub width: f32,
}

impl Lane {
    /// The Organ and Piano strips, whose faders stand far enough apart.
    pub const WIDE: Self = Self {
        gap: 2.5,
        width: 4.0,
    };
    /// The Synth strip: three faders 3 points apart leave room for a thin ladder only.
    pub const NARROW: Self = Self {
        gap: 0.5,
        width: 2.0,
    };
}

/// The ladder right of a layer fader, filled from the bottom.
pub fn level_ladder(ui: &Ui, fader: Rect, level: f32, accent: Color32, lane: Lane) {
    let lit = level_segments(level);
    let step = fader.height() / LEVEL_LEDS as f32;
    for i in 0..LEVEL_LEDS {
        let led = Rect::from_min_size(
            Pos2::new(
                fader.right() + lane.gap,
                fader.bottom() - (i + 1) as f32 * step + 0.75,
            ),
            Vec2::new(lane.width, step - 1.5),
        );
        let fill = if i < lit { accent } else { unlit() };
        ui.painter()
            .rect_filled(led, crate::modern_ui::theme::corner(1), fill);
    }
}

/// The AUX KB LED of one layer, above its level ladder.
pub fn aux_led(ui: &mut Ui, fader: Rect, name: &str, on: bool) {
    let centre = Pos2::new(fader.right() + 4.5, fader.top() - 11.0);
    let rect = Rect::from_center_size(centre, Vec2::splat(7.0));
    ui.interact(rect, ui.id().with(name), egui::Sense::hover())
        .on_hover_text(format!(
            "Layer {name} AUX KB: {}",
            if on { "on" } else { "off" }
        ));
    let fill = if on { theme::accent_piano() } else { unlit() };
    ui.painter().circle_filled(centre, 2.8, fill);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_leds_fill_from_the_top() {
        assert_eq!(first_leds(0), 0);
        assert_eq!(first_leds(1), 0b1);
        assert_eq!(first_leds(8), 0xFF);
        assert_eq!(first_leds(200), 0xFF);
    }

    #[test]
    fn level_segments_cover_the_fader_travel() {
        assert_eq!(level_segments(0.0), 0);
        assert_eq!(level_segments(0.01), 1);
        assert_eq!(level_segments(0.5), 6);
        assert_eq!(level_segments(1.0), LEVEL_LEDS);
        assert_eq!(level_segments(2.0), LEVEL_LEDS);
    }
}

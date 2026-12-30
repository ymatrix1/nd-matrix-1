//! The octave arrows at both ends of the footer keybed. An arrow also says when a note sounds
//! beyond its end of the view.

use super::components::{classify, Class};
use super::theme::{self, accent_piano};
use crate::panel::bay_program::split::note_name;
use egui::{Align2, Color32, FontId, Response, Sense, Stroke, Ui, Vec2};

/// Width of an arrow (WCAG 2.5.8 target).
pub(super) const ARROW_W: f32 = 24.0;

/// The sounding note farthest beyond one end of `low..=high`: below it for `step < 0`, else
/// above it.
pub(super) fn beyond(sounding: impl Fn(u8) -> bool, low: u8, high: u8, step: i8) -> Option<u8> {
    if step < 0 {
        (0..low).find(|&n| sounding(n))
    } else {
        (high.saturating_add(1)..=127).rev().find(|&n| sounding(n))
    }
}

/// One arrow, `height` tall. `off` is a note sounding beyond this end.
pub(super) fn arrow(
    ui: &mut Ui,
    step: i8,
    height: f32,
    enabled: bool,
    off: Option<u8>,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ARROW_W, height), Sense::click());
    let name = if step < 0 {
        "Keys octave down"
    } else {
        "Keys octave up"
    };
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, name));
    classify(ui, &resp, Class::KeySide);
    let p = ui.painter();
    let fill = match off {
        Some(_) => accent_piano(),
        None if resp.hovered() && enabled => theme::bg_surface_3(),
        None => theme::bg_surface_2(),
    };
    let ink = match off {
        Some(_) => Color32::from_rgb(9, 11, 16),
        None if enabled => theme::text_primary(),
        None => theme::border_strong(),
    };
    p.rect(
        rect,
        theme::corner(5),
        fill,
        Stroke::new(1.0_f32, theme::border_subtle()),
        egui::StrokeKind::Inside,
    );
    p.text(
        rect.center(),
        Align2::CENTER_CENTER,
        if step < 0 { "‹" } else { "›" },
        FontId::proportional(16.0),
        ink,
    );
    if let Some(note) = off {
        p.text(
            rect.center_bottom() - Vec2::new(0.0, 10.0),
            Align2::CENTER_CENTER,
            note_name(note),
            FontId::monospace(8.0),
            ink,
        );
    }
    resp.on_hover_text(match off {
        Some(note) => format!("{name} ({} is sounding there)", note_name(note)),
        None => name.to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_farthest_note_off_each_end_is_named() {
        let held = |n: u8| matches!(n, 10 | 18 | 60 | 110 | 120);
        assert_eq!(beyond(held, 21, 108, -1), Some(10));
        assert_eq!(beyond(held, 21, 108, 1), Some(120));
        assert_eq!(beyond(held, 0, 127, -1), None);
        assert_eq!(beyond(held, 0, 127, 1), None);
    }
}

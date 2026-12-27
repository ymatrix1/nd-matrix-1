//! Drives one component with a real pointer (`#[cfg(test)]` only).

use egui::{Event, Modifiers, PointerButton, Pos2, Rect, Ui, Vec2};

/// Runs `draw` once per frame of `events`, after a frame that lays the component out.
fn frames(events: Vec<Vec<Event>>, draw: &mut dyn FnMut(&mut Ui)) {
    let ctx = egui::Context::default();
    // A tooltip after a hover is not the answer to a click.
    ctx.style_mut(|s| s.interaction.tooltip_delay = f32::MAX);
    for (i, events) in std::iter::once(Vec::new()).chain(events).enumerate() {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(300.0, 200.0))),
            time: Some(i as f64 * 0.1),
            events,
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| {
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ctx, |ui| draw(ui));
        });
    }
}

fn button(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    }
}

/// Clicks at `at`, measured from the top left of the component's `Ui`. The move and the press
/// share a frame, so no tooltip opens between them.
pub(super) fn click(at: Pos2, draw: &mut dyn FnMut(&mut Ui)) {
    frames(
        vec![
            vec![Event::PointerMoved(at), button(at, true)],
            vec![button(at, false)],
        ],
        draw,
    );
}

/// Presses at `from`, moves to `to` and lets go.
pub(super) fn drag(from: Pos2, to: Pos2, draw: &mut dyn FnMut(&mut Ui)) {
    frames(
        vec![
            vec![Event::PointerMoved(from), button(from, true)],
            vec![Event::PointerMoved(to)],
            vec![button(to, false)],
        ],
        draw,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_click_reaches_the_widget_under_it() {
        let mut clicks = 0;
        click(Pos2::new(5.0, 5.0), &mut |ui| {
            clicks += u32::from(ui.button("x").clicked());
        });
        assert_eq!(clicks, 1);
    }
}

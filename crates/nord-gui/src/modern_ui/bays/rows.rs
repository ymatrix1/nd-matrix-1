//! Two bays side by side end at the same height.

use crate::modern_ui::components::take_tallest_card;
use egui::{Id, Ui};

/// Draws row `row` of the 2x2 layout. Both cards get the height of the taller one (never less
/// than `base`): the natural height is measured in one frame and applied in the next.
pub(in crate::modern_ui) fn equal_row(
    ui: &mut Ui,
    row: usize,
    base: f32,
    cards: impl FnOnce(&mut Ui),
) {
    let memory = Id::new(("ndm1_row_tallest", row));
    let ctx = ui.ctx().clone();
    let last = ctx.data(|d| d.get_temp::<f32>(memory)).unwrap_or(0.0);
    let height = Id::new("ndm1_bay_row_height");
    ctx.data_mut(|d| d.insert_temp(height, base.max(last)));
    take_tallest_card(&ctx);
    cards(ui);
    let tallest = take_tallest_card(&ctx);
    if (tallest - last).abs() > 0.5 {
        ctx.data_mut(|d| d.insert_temp(memory, tallest));
        ctx.request_repaint();
    }
    ctx.data_mut(|d| d.insert_temp(height, base));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modern_ui::components::SectionCard;

    #[test]
    fn a_short_card_grows_to_its_neighbour() {
        let ctx = egui::Context::default();
        let mut bottoms = Vec::new();
        for _ in 0..3 {
            let _ = ctx.run(Default::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    bottoms.clear();
                    equal_row(ui, 0, 306.0, |ui| {
                        ui.columns(2, |cols| {
                            for (col, rows) in cols.iter_mut().zip([40, 2]) {
                                let accent = egui::Color32::WHITE;
                                SectionCard { accent }.show(col, |ui| {
                                    for _ in 0..rows {
                                        ui.label("row");
                                    }
                                });
                                bottoms.push(col.min_rect().bottom());
                            }
                        });
                    });
                });
            });
        }
        // the tall card is 40 labels: it must not keep growing frame after frame
        assert!((320.0..1000.0).contains(&bottoms[0]), "{bottoms:?}");
        assert!((bottoms[0] - bottoms[1]).abs() < 0.5, "{bottoms:?}");
    }
}

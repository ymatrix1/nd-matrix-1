//! EXTERN of the focused Synth layer (manual p.46-47, Shift+Mode on the panel) and its dials
//! CC VAL 1, CC VAL 2 and PROGRAM, shown while the layer is an Extern layer.

use crate::audio::{AudioCommand, AudioHandle, SynthEdit};
use crate::modern_ui::state::ModernUiState;
use crate::modern_ui::theme::{accent_synth, text_muted};
use crate::modern_ui::widgets::chip_button;
use crate::panel::Stage4PanelState;
use egui::Ui;

/// Dial captions, in the order of `SynthLayerUi::extern_vals`.
const DIALS: [&str; 3] = ["CC VAL 1", "CC VAL 2", "PROGRAM"];

/// The edit a turn of dial `index` of Synth layer `layer` sends.
fn dial_edit(layer: u8, index: usize, value: u8) -> SynthEdit {
    match index {
        0 | 1 => SynthEdit::ExternCc {
            layer,
            slot: index as u8,
            value,
        },
        _ => SynthEdit::ExternProgram {
            layer,
            program: value,
        },
    }
}

/// Adds the chip, and the dials of an Extern layer, to the current row.
pub(super) fn show(
    ui: &mut Ui,
    state: &mut Stage4PanelState,
    modern: &mut ModernUiState,
    audio: &AudioHandle,
    sf: usize,
) {
    let layer = &mut state.synth_ui.layers[sf];
    let chip = chip_button(ui, "Extern", layer.extern_on, accent_synth())
        .on_hover_text("EXTERN: this layer sends MIDI and makes no sound");
    if chip.clicked() {
        layer.extern_on = !layer.extern_on;
        audio.send_command(AudioCommand::Synth(SynthEdit::Extern {
            layer: sf as u8,
            on: layer.extern_on,
        }));
        modern.dirty = true;
    }
    if !layer.extern_on {
        return;
    }
    // Boxes as tall as the chip, and narrow enough that the row does not widen the bay.
    ui.spacing_mut().interact_size = egui::vec2(30.0, chip.rect.height());
    for (index, caption) in DIALS.iter().enumerate() {
        ui.label(egui::RichText::new(*caption).size(9.0).color(text_muted()));
        let dial = egui::DragValue::new(&mut layer.extern_vals[index]).range(0..=127);
        if ui.add(dial).changed() {
            let edit = dial_edit(sf as u8, index, layer.extern_vals[index]);
            audio.send_command(AudioCommand::Synth(edit));
            modern.dirty = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_three_dials_send_their_own_edits() {
        assert!(matches!(
            dial_edit(1, 1, 9),
            SynthEdit::ExternCc {
                layer: 1,
                slot: 1,
                value: 9
            }
        ));
        assert!(matches!(
            dial_edit(2, 2, 5),
            SynthEdit::ExternProgram {
                layer: 2,
                program: 5
            }
        ));
    }

    fn texts(state: &mut Stage4PanelState) -> Vec<String> {
        let ctx = egui::Context::default();
        let (audio, _rx) = AudioHandle::new();
        let mut modern = ModernUiState::new(true);
        let out = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| show(ui, state, &mut modern, &audio, 1));
        });
        out.shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Text(t) => Some(t.galley.text().to_owned()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn the_dials_show_only_for_an_extern_layer() {
        let mut state = Stage4PanelState::default();
        assert!(!texts(&mut state).iter().any(|t| t == "PROGRAM"));
        state.synth_ui.layers[1].extern_on = true;
        let shown = texts(&mut state);
        assert!(
            DIALS.iter().all(|d| shown.iter().any(|t| t == d)),
            "{shown:?}"
        );
    }

    #[test]
    fn a_click_on_the_chip_switches_the_layer_into_extern() {
        let ctx = egui::Context::default();
        let (audio, rx) = AudioHandle::new();
        let mut modern = ModernUiState::new(true);
        let mut state = Stage4PanelState::default();
        let mut pos = egui::pos2(0.0, 0.0);
        let pointer = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        for frame in 0..3 {
            let events = match frame {
                1 => vec![egui::Event::PointerMoved(pos), pointer(pos, true)],
                2 => vec![pointer(pos, false)],
                _ => vec![],
            };
            let input = egui::RawInput {
                events,
                ..Default::default()
            };
            let out = ctx.run(input, |ctx| {
                egui::CentralPanel::default()
                    .show(ctx, |ui| show(ui, &mut state, &mut modern, &audio, 2));
            });
            for s in &out.shapes {
                if let egui::Shape::Text(t) = &s.shape {
                    if frame == 0 && t.galley.text() == "Extern" {
                        pos = t.visual_bounding_rect().center();
                    }
                }
            }
        }
        assert!(state.synth_ui.layers[2].extern_on);
        assert!(rx.try_iter().any(|c| matches!(
            c,
            AudioCommand::Synth(SynthEdit::Extern { layer: 2, on: true })
        )));
    }

    /// The room left beside the sub-tabs in the Synth bay at the default window: a wider row
    /// pushes the bay's cards out past its header buttons.
    #[test]
    fn the_extern_row_fits_beside_the_sub_tabs() {
        let ctx = egui::Context::default();
        crate::modern_ui::theme::apply_modern_visuals_mode(&ctx, false);
        let (audio, _rx) = AudioHandle::new();
        let mut modern = ModernUiState::new(true);
        let mut state = Stage4PanelState::default();
        state.synth_ui.layers[0].extern_on = true;
        let mut width = 0.0;
        // fonts are ready from the second frame
        for _ in 0..2 {
            let _ = ctx.run(egui::RawInput::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let row = ui.horizontal(|ui| show(ui, &mut state, &mut modern, &audio, 0));
                    width = row.response.rect.width();
                });
            });
        }
        assert!(width <= 300.0, "{width}");
    }
}

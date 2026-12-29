//! VOICE (Mono / Legato), GLIDE and UNISON of the focused layer (manual p.34-35).

use crate::audio::{AudioCommand, AudioHandle, SynthEdit, SynthParam, SynthTarget};
use crate::modern_ui::bays::sub_panel;
use crate::modern_ui::state::ModernUiState;
use crate::modern_ui::synth_view::SynthView;
use crate::modern_ui::synth_voice::glide_secs;
use crate::modern_ui::theme::{accent_synth, text_muted};
use crate::modern_ui::widgets::{arc_knob_shown, chip_button};
use egui::Ui;

pub(super) fn show(
    ui: &mut Ui,
    modern: &mut ModernUiState,
    audio: &AudioHandle,
    v: &mut SynthView,
    sf: usize,
) {
    let send = |modern: &mut ModernUiState, p: SynthParam| {
        audio.send_command(AudioCommand::Synth(SynthEdit::Param(
            SynthTarget::Layer(sf as u8),
            p,
        )));
        modern.dirty = true;
    };
    let voice = &mut v.tabs.voice;
    let caption = |ui: &mut Ui, text: &str| {
        ui.label(
            egui::RichText::new(text)
                .size(9.0)
                .strong()
                .color(text_muted()),
        );
    };
    sub_panel(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            caption(ui, "VOICE");
            // With both off the layer is polyphonic, as the panel's two LEDs.
            for (mode, label) in [(1u8, "Mono"), (2, "Legato")] {
                if chip_button(ui, label, voice.mode == mode, accent_synth()).clicked() {
                    voice.mode = if voice.mode == mode { 0 } else { mode };
                    send(modern, SynthParam::Voice(voice.mode));
                }
            }
            caption(ui, "UNISON");
            for (level, label) in [(1u8, "1"), (2, "2"), (3, "3")] {
                if chip_button(ui, label, voice.unison == level, accent_synth()).clicked() {
                    voice.unison = if voice.unison == level { 0 } else { level };
                    send(modern, SynthParam::Unison(voice.unison));
                }
            }
        });
        // A host value beyond the scale: the knob reads full, shows the time and moves down from
        // it. Upwards it stops where it is.
        let beyond = (voice.glide > 10.001).then(|| format!("{:.1} s", glide_secs(voice.glide)));
        let top = voice.glide.max(10.0);
        if arc_knob_shown(
            ui,
            "Glide",
            &mut voice.glide,
            (0.0, top, 0.0),
            ("", beyond.as_deref()),
            accent_synth(),
            25.0,
            false,
        ) {
            send(modern, SynthParam::Glide(glide_secs(voice.glide)));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modern_ui::bays::synth::testing::paints;
    use crate::modern_ui::synth_voice::SynthVoiceView;
    use crate::panel::Stage4PanelState;

    #[test]
    fn it_names_the_voice_glide_and_unison_controls() {
        let text = paints(|ui, modern, audio, v, sf, _| show(ui, modern, audio, v, sf));
        for label in ["VOICE", "Mono", "Legato", "UNISON", "Glide"] {
            assert!(text.iter().any(|t| t == label), "{label}: {text:?}");
        }
    }

    /// Drags the Glide knob of a layer showing `glide` by `dy` points; returns the texts of the
    /// first frame and the last time sent.
    fn drag_glide(glide: f32, dy: f32) -> (Vec<String>, Option<f32>) {
        let ctx = egui::Context::default();
        let (audio, rx) = AudioHandle::new();
        let mut modern = ModernUiState::new(true);
        let mut v = SynthView::from_state(&Stage4PanelState::default(), &modern);
        v.tabs.voice.glide = glide;
        let mut frame = |events: Vec<egui::Event>| {
            let input = egui::RawInput {
                events,
                ..Default::default()
            };
            ctx.run(input, |ctx| {
                egui::CentralPanel::default()
                    .show(ctx, |ui| show(ui, &mut modern, &audio, &mut v, 0));
            })
        };
        let out = frame(Vec::new());
        let label = out.shapes.iter().find_map(|s| match &s.shape {
            egui::Shape::Text(t) if t.galley.text() == "Glide" => {
                Some(t.galley.rect.translate(t.pos.to_vec2()))
            }
            _ => None,
        });
        let texts = out
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Text(t) => Some(t.galley.text().to_owned()),
                _ => None,
            })
            .collect();
        // the 25 point knob sits right above its label
        let from = label.expect("the knob label").center_top() - egui::vec2(0.0, 14.0);
        let to = from + egui::vec2(0.0, dy);
        let button = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        frame(vec![egui::Event::PointerMoved(from), button(from, true)]);
        frame(vec![egui::Event::PointerMoved(to)]);
        frame(vec![button(to, false)]);
        let sent = rx
            .try_iter()
            .filter_map(|c| match c {
                AudioCommand::Synth(SynthEdit::Param(_, SynthParam::Glide(s))) => Some(s),
                _ => None,
            })
            .last();
        (texts, sent)
    }

    /// The host parameter reaches 4 s/oct, the knob's 10 is 2 s/oct.
    #[test]
    fn a_glide_beyond_the_scale_moves_from_the_host_value() {
        let shown = SynthVoiceView::glide_knob(3.0);
        let (texts, sent) = drag_glide(shown, 12.0);
        assert!(texts.iter().any(|t| t == "3.0 s"), "{texts:?}");
        let sent = sent.expect("a drag down edits");
        assert!(sent > 2.0 && sent < 3.0, "{sent}");
        assert_eq!(drag_glide(shown, -12.0).1, None, "no edit upwards");
    }

    #[test]
    fn a_glide_on_the_scale_stays_on_it() {
        let top = crate::modern_ui::synth_voice::glide_secs(10.0);
        let sent = drag_glide(10.0, 12.0).1.expect("a drag down edits");
        assert!(sent < top, "{sent}");
        assert_eq!(drag_glide(10.0, -12.0).1, None);
    }
}

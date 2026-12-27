//! Morph Copy and Paste (manual p.43-44), from the right-click menu of a morph source pill, with
//! the firmware's messages (`fw_messages.rs`).
//!
//! The engine holds the copied assignments (`ProgramEdit::Copy`), in the clipboard it shares with
//! the layer Copy (`bays/layer_clipboard.rs`), so each Copy forgets the other one here.
//!
//! Standalone only, like the layer menu: the plugin keeps its program in host parameters, which
//! these engine edits do not write.

use crate::audio::{AudioCommand, AudioHandle, CopyItem, ProgramEdit};
use crate::modern_ui::ModernUiState;
use crate::panel::{FwMessage, Stage4PanelState};
use nord_core::morph::MorphSource;

/// An entry of a pill's menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MorphAction {
    Copy,
    Paste,
}

/// Runs `action` on the pill of `source`. A command the queue rejects changes nothing.
fn run(
    action: MorphAction,
    source: MorphSource,
    state: &mut Stage4PanelState,
    modern: &mut ModernUiState,
    audio: &AudioHandle,
) {
    let send = |edit| audio.send_command(AudioCommand::Program(edit));
    match action {
        MorphAction::Copy => {
            if send(ProgramEdit::Copy(CopyItem::Morph(source))) {
                modern.morph_clip = Some(source);
                modern.layer_clip = None;
            }
        }
        MorphAction::Paste => {
            if modern.morph_clip.is_none() {
                state.program_ui.show(FwMessage::NothingToPaste);
            } else if send(ProgramEdit::Paste(CopyItem::Morph(source))) {
                modern.dirty = true;
                state.program_ui.show(FwMessage::Pasted);
            }
        }
    }
}

/// The right-click menu of the pill of `source`.
pub(super) fn menu(
    pill: &egui::Response,
    source: MorphSource,
    state: &mut Stage4PanelState,
    modern: &mut ModernUiState,
    audio: &AudioHandle,
) {
    if !modern.app_shortcuts {
        return;
    }
    pill.context_menu(|ui| {
        for (label, action) in [
            ("Copy morph", MorphAction::Copy),
            ("Paste morph", MorphAction::Paste),
        ] {
            if ui.button(label).clicked() {
                run(action, source, state, modern, audio);
                ui.close_menu();
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use nord_core::engine::Stage4Engine;

    fn sent(rx: &crossbeam_channel::Receiver<AudioCommand>) -> Vec<ProgramEdit> {
        rx.try_iter()
            .filter_map(|c| match c {
                AudioCommand::Program(edit) => Some(edit),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn copy_then_paste_moves_the_depths_to_the_other_source() {
        let (audio, rx) = AudioHandle::new();
        let mut state = Stage4PanelState::default();
        let mut modern = ModernUiState::new(true);
        let mut engine = Stage4Engine::new(48_000.0);
        engine.layer_levels[2].delta_wheel = 0.5;

        run(
            MorphAction::Copy,
            MorphSource::ModWheel,
            &mut state,
            &mut modern,
            &audio,
        );
        run(
            MorphAction::Paste,
            MorphSource::Aftertouch,
            &mut state,
            &mut modern,
            &audio,
        );
        for edit in sent(&rx) {
            edit.apply(&mut engine);
        }
        assert_eq!(engine.layer_levels[2].delta_aftertouch, 0.5);
        assert_eq!(
            engine.layer_levels[2].delta_wheel, 0.5,
            "the source keeps its own"
        );
        assert!(modern.dirty);
    }

    #[test]
    fn paste_without_a_copied_morph_says_so_and_sends_nothing() {
        let (audio, rx) = AudioHandle::new();
        let mut state = Stage4PanelState::default();
        let mut modern = ModernUiState::new(true);
        run(
            MorphAction::Paste,
            MorphSource::ControlPedal,
            &mut state,
            &mut modern,
            &audio,
        );
        assert!(sent(&rx).is_empty());
        assert_eq!(
            state.program_ui.message.as_ref().map(|m| m.0.as_str()),
            Some("Nothing to Paste")
        );
    }

    #[test]
    fn a_right_click_offers_both_entries_in_the_app_and_nothing_in_the_plugin() {
        for app_shortcuts in [true, false] {
            let (audio, _rx) = AudioHandle::new();
            let mut state = Stage4PanelState::default();
            let mut modern = ModernUiState::new(true);
            modern.app_shortcuts = app_shortcuts;
            let ctx = egui::Context::default();
            let mut rect = egui::Rect::NOTHING;
            let mut frame = |events: Vec<egui::Event>, rect: &mut egui::Rect| {
                let raw = egui::RawInput {
                    events,
                    ..Default::default()
                };
                ctx.run(raw, |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        let pill = ui.button("pill");
                        *rect = pill.rect;
                        menu(
                            &pill,
                            MorphSource::ModWheel,
                            &mut state,
                            &mut modern,
                            &audio,
                        );
                    });
                })
            };
            frame(vec![], &mut rect);
            let pos = rect.center();
            let button = |pressed| egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Secondary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            frame(
                vec![egui::Event::PointerMoved(pos), button(true)],
                &mut rect,
            );
            frame(vec![button(false)], &mut rect);
            let out = frame(vec![], &mut rect);
            for label in ["Copy morph", "Paste morph"] {
                let shown = out
                    .shapes
                    .iter()
                    .any(|s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.text() == label));
                assert_eq!(shown, app_shortcuts, "{label}");
            }
        }
    }
}

//! Layer Copy, Paste and Swap of the Modern UI (manual p.43-44, bean `ns4-0u5u`), from the
//! right-click menu of a layer letter, with the firmware's messages (`fw_messages.rs`).
//!
//! The engine holds the copied layer (`ProgramEdit::Copy`). The Modern UI keeps its own control
//! values per layer, so it copies them beside it and writes them where the engine wrote the layer.
//! The FX chips are not refreshed: they mirror one chain only.
//!
//! The engine's layer copy carries the layer, its effects and its level, not the KB zone, Aux KB,
//! SUSTPED or PSTICK switches, so those stay with the destination here too.
//!
//! ASSUMED (no control flow traced in the firmware): Paste puts the copied layer, as it was when
//! copied, onto the clicked layer; Swap exchanges the copied layer (as it is now) with the clicked
//! one; a clipboard from another section, or a swap of a layer with itself, gets the same message
//! as an empty one.

use crate::audio::{AudioCommand, AudioHandle, CopyItem, ProgramEdit};
use crate::modern_ui::layer_views::{OrganView, PianoView};
use crate::modern_ui::state::ModernUiState;
use crate::modern_ui::synth_view::SynthView;
use crate::modern_ui::zones::Section;
use crate::panel::{FwMessage, Stage4PanelState};
use nord_core::morph::LayerId;

/// An entry of a layer letter's menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayerAction {
    Copy,
    Paste,
    Swap,
}

/// Control values of one layer.
#[derive(Debug, Clone, PartialEq)]
enum Controls {
    Organ(OrganView),
    Piano(PianoView),
    Synth(SynthView),
}

/// What the Modern UI shows for one layer and the engine copies with it.
#[derive(Debug, Clone, PartialEq)]
pub struct LayerUi {
    controls: Controls,
    level: f32,
    /// Piano or sample name, and a sound not yet decoded for a layer that is off.
    name: Option<String>,
    deferred: Option<(String, u64)>,
}

/// The copied layer.
#[derive(Debug, Clone)]
pub struct LayerClipboard {
    section: Section,
    layer: usize,
    ui: LayerUi,
}

/// Layers as they were before the last Paste or Swap, for UNDO.
#[derive(Debug, Clone)]
pub struct LayerUndo {
    edits: u32,
    before: Vec<(Section, usize, LayerUi)>,
}

fn layer_id(section: Section, layer: usize) -> LayerId {
    LayerId::ALL[section.first_layer() + layer]
}

/// Index of a layer in `Stage4PanelState::deferred_sounds` (Piano A, B, Synth A, B, C).
fn deferred_slot(section: Section, layer: usize) -> Option<usize> {
    (section.first_layer() + layer).checked_sub(Section::Piano.first_layer())
}

fn level(state: &mut Stage4PanelState, section: Section, layer: usize) -> &mut f32 {
    match (section, layer) {
        (Section::Organ, 0) => &mut state.organ_a_level,
        (Section::Organ, _) => &mut state.organ_b_level,
        (Section::Piano, 0) => &mut state.piano_a_level,
        (Section::Piano, _) => &mut state.piano_b_level,
        (Section::Synth, 0) => &mut state.synth_a_level,
        (Section::Synth, 1) => &mut state.synth_b_level,
        (Section::Synth, _) => &mut state.synth_c_level,
    }
}

fn read(
    state: &mut Stage4PanelState,
    modern: &ModernUiState,
    section: Section,
    layer: usize,
) -> LayerUi {
    let controls = match section {
        Section::Organ => Controls::Organ(if layer == 0 {
            OrganView::from_state(state)
        } else {
            modern.organ_view_b
        }),
        Section::Piano => Controls::Piano(if layer == 0 {
            PianoView::from_state(state, modern)
        } else {
            modern.piano_view_b
        }),
        Section::Synth => Controls::Synth(if layer == 0 {
            SynthView::from_state(state, modern)
        } else {
            modern.synth_view[layer - 1]
        }),
    };
    let name = match section {
        Section::Organ => None,
        Section::Piano => state.piano_name(layer),
        Section::Synth => state.sample_name(layer),
    }
    .map(str::to_owned);
    LayerUi {
        controls,
        level: *level(state, section, layer),
        name,
        deferred: deferred_slot(section, layer).and_then(|i| state.deferred_sounds[i].clone()),
    }
}

/// Writes `ui` to a layer of the same section as the one it was read from.
fn write(
    state: &mut Stage4PanelState,
    modern: &mut ModernUiState,
    section: Section,
    layer: usize,
    ui: &LayerUi,
) {
    match ui.controls {
        Controls::Organ(view) if layer == 0 => view.store(state),
        Controls::Organ(view) => modern.organ_view_b = view,
        Controls::Piano(view) if layer == 0 => view.store(state, modern),
        Controls::Piano(view) => modern.piano_view_b = view,
        Controls::Synth(view) if layer == 0 => view.store(state, modern),
        Controls::Synth(view) => modern.synth_view[layer - 1] = view,
    }
    *level(state, section, layer) = ui.level;
    match (section, layer) {
        (Section::Organ, _) => {}
        (Section::Piano, 0) => state.loaded_piano_name = ui.name.clone(),
        (Section::Piano, _) => state.loaded_piano_b_name = ui.name.clone(),
        (Section::Synth, 0) => state.loaded_sample_name = ui.name.clone(),
        (Section::Synth, n) => state.loaded_sample_bc_names[n - 1] = ui.name.clone(),
    }
    if let Some(i) = deferred_slot(section, layer) {
        state.deferred_sounds[i] = ui.deferred.clone();
    }
}

/// Runs a Copy, Paste or Swap aimed at layer `layer` of `section`. A command the queue rejects
/// changes nothing.
pub fn run(
    action: LayerAction,
    section: Section,
    layer: usize,
    state: &mut Stage4PanelState,
    modern: &mut ModernUiState,
    audio: &AudioHandle,
) {
    let send = |edit| audio.send_command(AudioCommand::Program(edit));
    let target = layer_id(section, layer);
    match action {
        LayerAction::Copy => {
            if send(ProgramEdit::Copy(CopyItem::Layer(target))) {
                // The engine has one clipboard: the copied morph is gone.
                modern.morph_clip = None;
                modern.layer_clip = Some(LayerClipboard {
                    section,
                    layer,
                    ui: read(state, modern, section, layer),
                });
            }
        }
        LayerAction::Paste => {
            let clip = modern.layer_clip.clone().filter(|c| c.section == section);
            let Some(clip) = clip else {
                state.program_ui.show(FwMessage::NothingToPaste);
                return;
            };
            let before = vec![(section, layer, read(state, modern, section, layer))];
            if send(ProgramEdit::Paste(CopyItem::Layer(target))) {
                write(state, modern, section, layer, &clip.ui);
                finish(state, modern, audio, before, FwMessage::Pasted);
            }
        }
        LayerAction::Swap => {
            let source = modern
                .layer_clip
                .as_ref()
                .filter(|c| c.section == section && c.layer != layer)
                .map(|c| c.layer);
            let Some(source) = source else {
                state.program_ui.show(FwMessage::NothingToSwapWith);
                return;
            };
            let a = read(state, modern, section, source);
            let b = read(state, modern, section, layer);
            if send(ProgramEdit::Swap(layer_id(section, source), target)) {
                write(state, modern, section, source, &b);
                write(state, modern, section, layer, &a);
                let before = vec![(section, source, a), (section, layer, b)];
                finish(state, modern, audio, before, FwMessage::Swapped);
            }
        }
    }
}

fn finish(
    state: &mut Stage4PanelState,
    modern: &mut ModernUiState,
    audio: &AudioHandle,
    before: Vec<(Section, usize, LayerUi)>,
    message: FwMessage,
) {
    modern.layer_undo = Some(LayerUndo {
        edits: audio.edit_count(),
        before,
    });
    modern.dirty = true;
    state.program_ui.show(message);
}

impl ModernUiState {
    /// UNDO right after a Paste or Swap: the engine puts the layers back, so their controls go
    /// back too. Does nothing unless that edit is still the last one.
    pub(crate) fn undo_layer_views(&mut self, state: &mut Stage4PanelState, edits: u32) {
        match self.layer_undo.take() {
            Some(undo) if undo.edits == edits => {
                for (section, layer, ui) in &undo.before {
                    write(state, self, *section, *layer, ui);
                }
            }
            _ => {}
        }
    }
}

fn pending_id() -> egui::Id {
    egui::Id::new("ndm1_layer_action")
}

fn offered_id() -> egui::Id {
    egui::Id::new("ndm1_layer_menu")
}

/// The right-click menu of a layer letter. The choice waits for [`run_pending`]: the bay writes its
/// own copy of the focused layer back at the end of its pass, which would undo a change made now.
///
/// Standalone only: the plugin keeps its layers in host parameters, which these engine edits do not
/// write, so the menu is not offered there (`app_shortcuts`, as for UNDO).
pub(super) fn layer_menu(letter: &egui::Response, section: Section, layer: usize) {
    if letter.ctx.data(|d| d.get_temp::<bool>(offered_id())) != Some(true) {
        return;
    }
    letter.context_menu(|ui| {
        for (label, action) in [
            ("Copy layer", LayerAction::Copy),
            ("Paste layer", LayerAction::Paste),
            ("Swap with copied layer", LayerAction::Swap),
        ] {
            if ui.button(label).clicked() {
                ui.data_mut(|d| d.insert_temp(pending_id(), (action, section, layer)));
                ui.close_menu();
            }
        }
    });
}

/// Runs the choice made in a layer menu; each bay calls this after its write-back.
pub(super) fn run_pending(
    ctx: &egui::Context,
    state: &mut Stage4PanelState,
    modern: &mut ModernUiState,
    audio: &AudioHandle,
) {
    ctx.data_mut(|d| d.insert_temp(offered_id(), modern.app_shortcuts));
    let pending = ctx.data_mut(|d| {
        let pending = d.get_temp::<(LayerAction, Section, usize)>(pending_id());
        d.remove::<(LayerAction, Section, usize)>(pending_id());
        pending
    });
    if let Some((action, section, layer)) = pending {
        run(action, section, layer, state, modern, audio);
        ctx.request_repaint();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nord_core::engine::Stage4Engine;

    fn setup() -> (Stage4PanelState, ModernUiState, AudioHandle) {
        let (audio, rx) = AudioHandle::new();
        std::mem::forget(rx);
        (
            Stage4PanelState::default(),
            ModernUiState::new(false),
            audio,
        )
    }

    fn message(state: &mut Stage4PanelState) -> String {
        state.program_ui.message.take().expect("a message").0
    }

    /// The panel must not show a zone, Aux KB, SUSTPED or PSTICK the engine did not move.
    #[test]
    fn paste_and_swap_show_the_switches_the_engine_holds() {
        let (mut state, mut modern, audio) = setup();
        let mut engine = Stage4Engine::new(48_000.0);
        let ids = [LayerId::OrganA, LayerId::OrganB];
        engine.set_layer_zone_leds(ids[0], 0b0001);
        engine.set_layer_zone_leds(ids[1], 0b1100);
        modern.kb.load_zones([0b0001, 0b1100, 0, 0, 0, 0, 0]);
        engine.set_layer_aux(ids[0], true);
        modern.kb.load_aux(0, true);
        engine.pedals.sustped[..2].copy_from_slice(&[true, false]);
        engine.pedals.pstick[..2].copy_from_slice(&[true, false]);
        state.organ_ui.sustped = [true, false];
        state.organ_ui.pstick = [true, false];

        let item = |id| CopyItem::Layer(id);
        run(
            LayerAction::Copy,
            Section::Organ,
            0,
            &mut state,
            &mut modern,
            &audio,
        );
        ProgramEdit::Copy(item(ids[0])).apply(&mut engine);
        for (action, edit) in [
            (LayerAction::Paste, ProgramEdit::Paste(item(ids[1]))),
            (LayerAction::Swap, ProgramEdit::Swap(ids[0], ids[1])),
        ] {
            run(action, Section::Organ, 1, &mut state, &mut modern, &audio);
            edit.apply(&mut engine);
            for (i, id) in ids.into_iter().enumerate() {
                assert_eq!(modern.kb.zones_of(i), engine.layer_zone_leds(id), "{i}");
                assert_eq!(modern.kb.aux_of(i), engine.aux_kb.layers[i], "{i}");
                assert_eq!(state.organ_ui.sustped[i], engine.pedals.sustped[i], "{i}");
                assert_eq!(state.organ_ui.pstick[i], engine.pedals.pstick[i], "{i}");
            }
        }
    }

    #[test]
    fn paste_and_swap_without_a_usable_copy_say_so_and_send_nothing() {
        let (mut state, mut modern, audio) = setup();
        let count = audio.edit_count();
        run(
            LayerAction::Paste,
            Section::Piano,
            1,
            &mut state,
            &mut modern,
            &audio,
        );
        assert_eq!(message(&mut state), "Nothing to Paste");
        run(
            LayerAction::Swap,
            Section::Piano,
            1,
            &mut state,
            &mut modern,
            &audio,
        );
        assert_eq!(message(&mut state), "Nothing to Swap with");
        assert_eq!(audio.edit_count(), count);

        run(
            LayerAction::Copy,
            Section::Piano,
            0,
            &mut state,
            &mut modern,
            &audio,
        );
        run(
            LayerAction::Paste,
            Section::Synth,
            1,
            &mut state,
            &mut modern,
            &audio,
        );
        assert_eq!(message(&mut state), "Nothing to Paste", "another section");
        run(
            LayerAction::Swap,
            Section::Piano,
            0,
            &mut state,
            &mut modern,
            &audio,
        );
        assert_eq!(message(&mut state), "Nothing to Swap with", "itself");
    }

    #[test]
    fn paste_shows_the_copied_values_and_undo_brings_the_old_ones_back() {
        let (mut state, mut modern, audio) = setup();
        state.synth_cutoff = 1111.0;
        state.synth_a_level = 0.4;
        state.loaded_sample_name = Some("Flute".into());
        modern.lfo_rate = 0.7;
        modern.kb.load_zones([0, 0, 0, 0, 0b0011, 0, 0]);
        run(
            LayerAction::Copy,
            Section::Synth,
            0,
            &mut state,
            &mut modern,
            &audio,
        );
        // Paste takes the layer as it was copied.
        state.synth_cutoff = 2222.0;
        let old = read(&mut state, &modern, Section::Synth, 2);
        run(
            LayerAction::Paste,
            Section::Synth,
            2,
            &mut state,
            &mut modern,
            &audio,
        );
        assert_eq!(message(&mut state), "Pasted");
        assert_eq!(modern.synth_view[1].cutoff, 1111.0);
        assert_eq!(modern.synth_view[1].tabs.lfo_rate, 0.7);
        assert_eq!(state.synth_c_level, 0.4);
        assert_eq!(state.sample_name(2), Some("Flute"));
        assert_eq!(modern.kb.zones_of(6), 0b1111, "the zone stays");

        modern.undo_layer_views(&mut state, audio.edit_count());
        assert_eq!(read(&mut state, &modern, Section::Synth, 2), old);
    }

    #[test]
    fn swap_exchanges_the_copied_layer_with_the_clicked_one() {
        let (mut state, mut modern, audio) = setup();
        state.organ_drawbars = [1; 9];
        modern.organ_view_b.drawbars = [2; 9];
        state.organ_ui.pstick = [true, false];
        run(
            LayerAction::Copy,
            Section::Organ,
            0,
            &mut state,
            &mut modern,
            &audio,
        );
        run(
            LayerAction::Swap,
            Section::Organ,
            1,
            &mut state,
            &mut modern,
            &audio,
        );
        assert_eq!(message(&mut state), "Swapped");
        assert_eq!(state.organ_drawbars, [2; 9]);
        assert_eq!(modern.organ_view_b.drawbars, [1; 9]);
        assert_eq!(state.organ_ui.pstick, [true, false], "PSTICK stays");
        // A later edit owns the Undo slot.
        modern.undo_layer_views(&mut state, audio.edit_count() + 1);
        assert_eq!(state.organ_drawbars, [2; 9]);
    }

    #[test]
    fn the_menu_choice_runs_once() {
        let (mut state, mut modern, audio) = setup();
        let ctx = egui::Context::default();
        ctx.data_mut(|d| {
            d.insert_temp(pending_id(), (LayerAction::Paste, Section::Organ, 0usize));
        });
        run_pending(&ctx, &mut state, &mut modern, &audio);
        assert_eq!(message(&mut state), "Nothing to Paste");
        run_pending(&ctx, &mut state, &mut modern, &audio);
        assert!(state.program_ui.message.is_none());
    }

    #[test]
    fn a_right_click_on_a_layer_letter_offers_the_three_entries() {
        let ctx = egui::Context::default();
        let (mut state, mut modern, audio) = setup();
        modern.app_shortcuts = true;
        run_pending(&ctx, &mut state, &mut modern, &audio);
        let mut at = egui::Pos2::ZERO;
        let mut texts = Vec::new();
        let mut frame = |events: Vec<egui::Event>| {
            let input = egui::RawInput {
                events,
                ..Default::default()
            };
            let out = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let letter = ui.button("A");
                    at = letter.rect.center();
                    layer_menu(&letter, Section::Piano, 0);
                });
            });
            texts = out
                .shapes
                .iter()
                .filter_map(|s| match &s.shape {
                    egui::Shape::Text(t) => Some((t.galley.text().to_owned(), t.pos)),
                    _ => None,
                })
                .collect::<Vec<_>>();
            (at, texts.clone())
        };
        let click = |pos, button| {
            let event = |pressed| egui::Event::PointerButton {
                pos,
                button,
                pressed,
                modifiers: Default::default(),
            };
            vec![egui::Event::PointerMoved(pos), event(true), event(false)]
        };
        let (letter, _) = frame(Vec::new());
        frame(click(letter, egui::PointerButton::Secondary));
        let (_, texts) = frame(Vec::new());
        let find = |label: &str| texts.iter().find(|(t, _)| t == label).map(|(_, p)| *p);
        assert!(find("Copy layer").is_some() && find("Swap with copied layer").is_some());
        let paste = find("Paste layer").expect("Paste entry") + egui::vec2(4.0, 4.0);
        frame(click(paste, egui::PointerButton::Primary));
        let chosen = ctx.data(|d| d.get_temp::<(LayerAction, Section, usize)>(pending_id()));
        assert_eq!(chosen, Some((LayerAction::Paste, Section::Piano, 0)));
    }

    #[test]
    fn the_plugin_offers_no_menu() {
        let ctx = egui::Context::default();
        let (mut state, mut modern, audio) = setup();
        modern.app_shortcuts = false;
        run_pending(&ctx, &mut state, &mut modern, &audio);
        let mut texts = 0;
        for secondary in [true, false] {
            let pos = egui::pos2(12.0, 12.0);
            let event = |pressed| egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Secondary,
                pressed,
                modifiers: Default::default(),
            };
            let events = if secondary {
                vec![egui::Event::PointerMoved(pos), event(true), event(false)]
            } else {
                Vec::new()
            };
            let input = egui::RawInput {
                events,
                ..Default::default()
            };
            let out = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let letter = ui.button("A");
                    layer_menu(&letter, Section::Piano, 0);
                });
            });
            texts = out
                .shapes
                .iter()
                .filter(|s| matches!(&s.shape, egui::Shape::Text(_)))
                .count();
        }
        assert_eq!(texts, 1, "only the letter itself");
    }
}

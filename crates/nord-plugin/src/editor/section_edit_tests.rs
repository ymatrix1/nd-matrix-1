//! SECTION EDIT (manual p.43) in the plugin editor: an edit that reaches every layer of a section
//! writes each layer's host parameter. These tests send such edits through `draw_editor` and check
//! the host writes of all layers. The Modern UI has no control that latches Section Edit.

use super::draw::{draw_editor, EditorState, DEFAULT_SIZE};
use super::index::ParamIndex;
use super::notes::note_queue;
use super::sink::test_support::Recorder;
use super::write::{ParamWrite, ParamWriter};
use crate::params::Stage4Params;
use nih_plug_egui::{egui, EguiState};
use nord_gui::audio::{AudioCommand, OrganEdit, PianoEdit};
use nord_gui::panel::ui_state::{fx::Unit, FxUi};
use std::sync::Arc;

struct Shared<'a>(&'a mut Recorder);

impl ParamWriter for Shared<'_> {
    fn write(&mut self, w: &ParamWrite) -> bool {
        self.0.write(w)
    }
}

fn editor() -> EditorState {
    let params = Stage4Params::default();
    let index = Arc::new(ParamIndex::new(&params));
    let (tx, _rx) = note_queue(8);
    let (load_tx, load_rx) = crate::loader::load_queue(8);
    std::mem::forget(load_rx); // keep the queue connected; these tests do not read it
    EditorState::with_library(index, tx, load_tx, Default::default(), None)
}

/// One editor frame; returns the host writes it made.
fn frame(st: &mut EditorState) -> Vec<ParamWrite> {
    let egui_state = EguiState::from_size(DEFAULT_SIZE.0, DEFAULT_SIZE.1);
    let ctx = egui::Context::default();
    let mut rec = Recorder::default();
    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        draw_editor(ctx, &egui_state, st, Shared(&mut rec));
    });
    rec.writes
}

fn layers_of(writes: &[ParamWrite], family: &str) -> Vec<u8> {
    let mut v: Vec<u8> = writes
        .iter()
        .filter(|w| w.family == family)
        .filter_map(|w| w.layer)
        .collect();
    v.sort_unstable();
    v
}

#[test]
fn an_fx_edit_with_section_edit_writes_every_chain_of_the_section() {
    let mut st = editor();
    let mut fx = FxUi {
        section_edit: true,
        ..Default::default()
    };
    fx.chains[3].reverb_mix = 0.7;
    for e in fx.after_edit(3, Unit::Reverb) {
        st.handle.send_command(AudioCommand::Fx(e));
    }
    // Synth A/B/C are chains 4, 5, 6 (host layers 5, 6, 7).
    assert_eq!(layers_of(&frame(&mut st), "fx_rev_mix"), [5, 6, 7]);
}

#[test]
fn organ_and_piano_fan_out_edits_reach_each_layers_host_parameter() {
    let mut st = editor();
    for layer in 0..2u8 {
        st.handle
            .send_command(AudioCommand::Organ(OrganEdit::Octave { layer, shift: 1 }));
        st.handle
            .send_command(AudioCommand::Piano(PianoEdit::Unison { layer, amount: 2 }));
    }
    let writes = frame(&mut st);
    assert_eq!(layers_of(&writes, "organx_octave"), [1, 2]);
    assert_eq!(layers_of(&writes, "pianox_unison"), [1, 2]);
}

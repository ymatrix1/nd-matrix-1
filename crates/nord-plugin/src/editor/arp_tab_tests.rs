//! The Arp / Gate tab clicked inside real editor frames: the PRESET dial and a step write their
//! host parameters, and the dial reads `0` after the edit.

use super::dialog_tests::editor;
use super::draw::{draw_editor, EditorState, DEFAULT_SIZE};
use super::index::ParamIndex;
use super::write::{ParamWrite, ParamWriter};
use nih_plug_egui::{egui, EguiState};
use nord_core::synth::PATTERN_PRESETS;
use nord_gui::modern_ui::state::SynthSubTab;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

/// Records writes and shows them to the editor's read-back, as the host writer does.
#[derive(Clone)]
struct Shared {
    log: Rc<RefCell<Vec<(String, f32)>>>,
    index: Arc<ParamIndex>,
}

impl ParamWriter for Shared {
    fn write(&mut self, w: &ParamWrite) -> bool {
        self.index.note_written(&w.host_id(), w.plain);
        self.log.borrow_mut().push((w.host_id(), w.plain));
        true
    }
}

/// Every text drawn by one frame with `events`, with its rectangle.
fn frame(
    ctx: &egui::Context,
    st: &mut EditorState,
    writes: &Shared,
    events: Vec<egui::Event>,
) -> Vec<(String, egui::Rect)> {
    let egui_state = EguiState::from_size(DEFAULT_SIZE.0, DEFAULT_SIZE.1);
    let size = egui::vec2(DEFAULT_SIZE.0 as f32, DEFAULT_SIZE.1 as f32);
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
        events,
        ..Default::default()
    };
    let out = ctx.run(input, |ctx| {
        draw_editor(ctx, &egui_state, st, writes.clone())
    });
    out.shapes
        .iter()
        .filter_map(|s| match &s.shape {
            egui::Shape::Text(t) => {
                Some((t.galley.text().to_owned(), s.shape.visual_bounding_rect()))
            }
            _ => None,
        })
        .collect()
}

fn find(texts: &[(String, egui::Rect)], text: &str) -> egui::Rect {
    texts
        .iter()
        .find(|(t, _)| t == text)
        .unwrap_or_else(|| panic!("{text:?} is not drawn"))
        .1
}

fn click(ctx: &egui::Context, st: &mut EditorState, writes: &Shared, at: egui::Pos2) {
    let button = |pressed| egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    frame(ctx, st, writes, vec![egui::Event::PointerMoved(at)]);
    frame(ctx, st, writes, vec![button(true)]);
    frame(ctx, st, writes, vec![button(false)]);
}

#[test]
fn a_step_clicked_on_a_selected_preset_copies_it_and_the_dial_reads_zero() {
    let (mut st, _rx) = editor();
    st.modern.synth_sub_tab = SynthSubTab::ArpGate;
    let ctx = egui::Context::default();
    let writes = Shared {
        log: Rc::default(),
        index: st.index.clone(),
    };
    for _ in 0..4 {
        frame(&ctx, &mut st, &writes, Vec::new());
    }
    let texts = frame(&ctx, &mut st, &writes, Vec::new());
    let readout = find(&texts, "PRESET 0 (CUSTOM)");
    // The "+" on the readout's row, right of it.
    let plus = texts
        .iter()
        .filter(|(t, r)| {
            t == "+"
                && r.left() > readout.right()
                && (r.center().y - readout.center().y).abs() < 8.0
        })
        .map(|(_, r)| *r)
        .min_by(|a, b| a.left().total_cmp(&b.left()))
        .expect("the + of the PRESET dial");
    // The first cell of the grid, the row below the readout.
    let step = texts
        .iter()
        .filter(|(t, r)| t == "E" && r.top() > readout.bottom())
        .map(|(_, r)| *r)
        .min_by(|a, b| a.left().total_cmp(&b.left()))
        .expect("a step cell");
    let has = |id: &str, v: f32| {
        let log = writes.log.borrow();
        log.iter().any(|(i, p)| i == id && (p - v).abs() < 1e-6)
    };

    writes.log.borrow_mut().clear();
    click(&ctx, &mut st, &writes, plus.center());
    assert!(has("synthg_pat_preset_1", 1.0), "{:?}", writes.log.borrow());
    assert!(has("synthp_pat_custom_1", 0.0));
    find(&frame(&ctx, &mut st, &writes, Vec::new()), "PRESET 1");

    writes.log.borrow_mut().clear();
    click(&ctx, &mut st, &writes, step.center());
    let preset = &PATTERN_PRESETS[1];
    assert!(has("synthp_pat_custom_1", 1.0), "{:?}", writes.log.borrow());
    assert!(has("synthp_pat_len_1", f32::from(preset.len)));
    for k in 1..16 {
        let n = k + 1;
        assert!(
            has(
                &format!("synthp_step_gate_{n}_1"),
                f32::from(preset.steps[k])
            ),
            "gate {n}"
        );
        let tie = f32::from(u8::from(preset.tie[k]));
        assert!(has(&format!("synthp_step_tie_{n}_1"), tie), "tie {n}");
    }
    find(
        &frame(&ctx, &mut st, &writes, Vec::new()),
        "PRESET 0 (CUSTOM)",
    );
}

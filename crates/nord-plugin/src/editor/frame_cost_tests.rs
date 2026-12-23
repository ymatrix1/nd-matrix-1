//! CPU cost of one editor frame (layout plus tessellation) at 1x and 2x, for the Phase 6b frame
//! budget (4 ms at 2x on the reference machine). The GPU side is not measured.
//!
//! `cargo test -p nord-plugin --release frame_cost -- --nocapture` prints the figures.

use super::dialog_tests::editor;
use super::draw::{draw_editor, DEFAULT_SIZE};
use super::sink::test_support::Recorder;
use nih_plug_egui::{egui, EguiState};
use std::time::{Duration, Instant};

/// Median run + tessellate time and the vertex count of the default editor at `scale`.
fn frame_cost(scale: f32) -> (Duration, usize) {
    let (mut st, _rx) = editor();
    let ctx = egui::Context::default();
    let egui_state = EguiState::from_size(DEFAULT_SIZE.0, DEFAULT_SIZE.1);
    let size = egui::vec2(DEFAULT_SIZE.0 as f32, DEFAULT_SIZE.1 as f32);
    let mut times = Vec::new();
    let mut vertices = 0;
    for i in 0..48 {
        let mut input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            ..Default::default()
        };
        input
            .viewports
            .entry(egui::ViewportId::ROOT)
            .or_default()
            .native_pixels_per_point = Some(scale);
        let start = Instant::now();
        let out = ctx.run(input, |ctx| {
            draw_editor(ctx, &egui_state, &mut st, Recorder::default())
        });
        let meshes = ctx.tessellate(out.shapes, out.pixels_per_point);
        // The first frames build the font atlas and the layout cache.
        if i >= 8 {
            times.push(start.elapsed());
            vertices = meshes
                .iter()
                .map(|m| match &m.primitive {
                    egui::epaint::Primitive::Mesh(mesh) => mesh.vertices.len(),
                    egui::epaint::Primitive::Callback(_) => 0,
                })
                .sum();
        }
        assert_eq!(ctx.pixels_per_point(), scale);
    }
    times.sort();
    (times[times.len() / 2], vertices)
}

#[test]
fn a_frame_at_1x_and_2x_stays_within_a_loose_bound() {
    for scale in [1.0, 2.0] {
        let (median, vertices) = frame_cost(scale);
        println!("frame_cost {scale}x: median {median:?}, {vertices} vertices");
        assert!(vertices > 1000, "the editor drew nothing");
        // Loose on purpose: debug builds on shared CI runners. The budget is checked by hand on
        // the release figures.
        assert!(median < Duration::from_millis(500), "{scale}x: {median:?}");
    }
}

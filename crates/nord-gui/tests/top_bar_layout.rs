//! The top bar at the widths large text leaves it: controls keep clear of each other and of the
//! window sides, and its two rows end on the same edge.
//!
//! Linux only, like `ux_walkthrough.rs` (egui_kittest is a Linux dev dependency).
#![cfg(target_os = "linux")]

use egui::accesskit::Role;
use egui::{Pos2, Rect, Vec2};
use egui_kittest::{kittest::Queryable, Harness};
use nord_gui::audio::AudioHandle;
use nord_gui::library::BackupLibraryState;
use nord_gui::modern_ui::{apply_modern_visuals, render_modern_ui, ModernUiState};
use nord_gui::os_update_panel::OsUpdatePanel;
use nord_gui::panel::Stage4PanelState;

/// Widths in points: what the text sizes leave of a window. EMPIRICAL: 1512 / 2.12 = 713 (the
/// 14 inch screen at 212 %), 1512 / 1.4 = 1080, 720 / 1.4 = 514 (the smallest window at 140 %) and
/// 1280 (the plugin editor's default).
const WIDTHS: [f32; 14] = [
    514.0, 580.0, 640.0, 713.0, 900.0, 1080.0, 1140.0, 1150.0, 1200.0, 1222.0, 1232.0, 1280.0,
    1512.0, 1920.0,
];

/// The buttons and number fields of the top bar.
fn controls(width: f32) -> Vec<(String, Rect)> {
    bar(width).0
}

/// The controls of the top bar, and its framed groups (painted boxes one bar high, wider than any
/// single button).
fn bar(width: f32) -> (Vec<(String, Rect)>, Vec<Rect>) {
    let (audio, _rx) = AudioHandle::new();
    let mut state = Stage4PanelState::default();
    let mut library = BackupLibraryState::new();
    let mut os = OsUpdatePanel::with_args(None, None, &[]);
    let mut modern = ModernUiState::new(true);
    modern.setup_wizard_open = false;
    modern.setup_banner_dismissed = true;
    modern.persist_paths = false;
    let mut h = Harness::builder()
        .with_size(Vec2::new(width, 700.0))
        .build(move |ctx| {
            apply_modern_visuals(ctx);
            render_modern_ui(ctx, &mut state, &mut modern, &audio, &mut library, &mut os);
        });
    h.run_steps(4);
    let bar = h
        .ctx
        .memory(|m| m.area_rect(egui::Id::new("ndm1_top_bar")))
        .map_or(80.0, |r| r.bottom());
    // the morph ribbon starts below the bar: its first control marks the end
    let ribbon = h
        .node()
        .query_all(egui_kittest::kittest::By::new().predicate(|_| true))
        .filter(|n| n.label().is_some_and(|l| l == "Mod Wheel"))
        .filter_map(|n| n.raw_bounds())
        .map(|b| b.y0 as f32)
        .next()
        .unwrap_or(bar);
    let mut frames: Vec<Rect> = h
        .output()
        .shapes
        .iter()
        .filter_map(|c| match &c.shape {
            egui::Shape::Rect(r) => Some(r.rect),
            _ => None,
        })
        .filter(|r| (r.height() - 24.0).abs() <= 1.5 && r.width() > 60.0 && r.bottom() < ribbon)
        .collect();
    frames.sort_by(|a, b| a.left().total_cmp(&b.left()));
    frames.dedup_by(|a, b| (a.left() - b.left()).abs() < 2.0 && (a.top() - b.top()).abs() < 2.0);
    let controls = h
        .node()
        .query_all(egui_kittest::kittest::By::new().predicate(|_| true))
        .filter(|n| matches!(n.role(), Role::Button | Role::SpinButton | Role::Slider))
        .filter_map(|n| {
            let b = n.raw_bounds()?;
            let rect = Rect::from_min_max(
                Pos2::new(b.x0 as f32, b.y0 as f32),
                Pos2::new(b.x1 as f32, b.y1 as f32),
            );
            (rect.center().y < ribbon - 4.0).then(|| (n.label().unwrap_or_default(), rect))
        })
        .collect();
    (controls, frames)
}

#[test]
fn the_top_bar_has_no_overlap_and_two_rows_that_end_together() {
    for width in WIDTHS {
        let found = controls(width);
        for (i, (label, a)) in found.iter().enumerate() {
            assert!(
                a.left() >= 0.0 && a.right() <= width + 0.5,
                "{width}: {label:?} {a:?}"
            );
            for (other, b) in &found[i + 1..] {
                assert!(
                    !a.shrink(0.5).intersects(b.shrink(0.5)),
                    "{width}: {label:?} {a:?} covers {other:?} {b:?}"
                );
            }
        }
        let rect = |name: &str| {
            let hit = found.iter().find(|(l, _)| l == name);
            hit.unwrap_or_else(|| panic!("{width}: no {name} in {found:?}"))
                .1
        };
        let (undo, panic) = (rect("Undo"), rect("!"));
        let two_rows = panic.center().y > undo.bottom();
        assert_eq!(
            two_rows,
            width - 22.0 < 1121.0,
            "{width}: {undo:?} {panic:?}"
        );
        if two_rows {
            assert!(
                (undo.right() - panic.right()).abs() <= 0.5,
                "{width}: rows end at {} and {}",
                undo.right(),
                panic.right()
            );
        }
    }
}

/// Owner report: on the second row three groups sat on the left and the output on the right. The
/// free width is shared out so that the gaps between the groups are equal.
#[test]
fn the_second_row_spaces_its_groups_evenly() {
    for width in WIDTHS.into_iter().filter(|w| w - 22.0 < 1121.0) {
        let (found, frames) = bar(width);
        let rect = |name: &str| found.iter().find(|(l, _)| l == name).map(|(_, r)| *r);
        let undo = rect("Undo").expect("Undo");
        let row: Vec<Rect> = frames
            .into_iter()
            .filter(|r| r.top() > undo.bottom())
            .collect();
        // the output starts at the More menu where there is one, else at the Master knob
        let output = match rect("More") {
            Some(more) => more.left(),
            // the knob itself, not the wider box it is laid out in
            None => found
                .iter()
                .filter(|(_, r)| r.top() > undo.bottom() && r.left() > row.last().unwrap().right())
                .map(|(_, r)| r.left())
                .fold(f32::MAX, f32::min),
        };
        let mut gaps: Vec<f32> = row.windows(2).map(|w| w[1].left() - w[0].right()).collect();
        gaps.push(output - row.last().unwrap().right());
        let least = gaps.iter().copied().fold(f32::MAX, f32::min);
        let most = gaps.iter().copied().fold(f32::MIN, f32::max);
        assert!(gaps.len() >= 2, "{width}: {row:?}");
        assert!(least >= 4.5 && most - least <= 1.0, "{width}: {gaps:?}");
    }
}

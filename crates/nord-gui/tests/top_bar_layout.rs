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
const WIDTHS: [f32; 11] = [
    514.0, 580.0, 640.0, 713.0, 900.0, 1080.0, 1222.0, 1232.0, 1280.0, 1512.0, 1920.0,
];

/// The buttons and number fields of the top bar.
fn controls(width: f32) -> Vec<(String, Rect)> {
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
    h.node()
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
        .collect()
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
            width - 22.0 < 1210.0,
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

//! The top command bar: brand and program, Master Clock, layout, UI scale, output.

mod controls;
mod output;

use super::program::step_program;
use crate::audio::{AudioCommand, AudioHandle, ProgramEdit};
use crate::library::BackupLibraryState;
use crate::modern_ui::theme::tokens;
use crate::modern_ui::theme::{self, accent_piano, text_muted};
use crate::modern_ui::widgets::*;
use crate::modern_ui::{overlays, ModernUiState};
use crate::panel::Stage4PanelState;
use egui::{Color32, Stroke, Ui, Vec2};

/// Content width from which everything fits on one row. EMPIRICAL: the painted groups at UI
/// scale 1.0 (points do not change with the scale), with a few points of margin.
const ONE_ROW_W: f32 = 1210.0;
/// From here one row still fits with the brand as its badge alone: [`ONE_ROW_W`] less the brand
/// words (84) and the space before them.
const ONE_ROW_ICON_W: f32 = ONE_ROW_W - 89.0;
/// Below this the layout switch of the second row moves into the `More` menu. EMPIRICAL, as above.
const LAYOUT_IN_ROW_W: f32 = 690.0;
/// Below this the level meter is left out of the second row. EMPIRICAL, as above.
const METER_IN_ROW_W: f32 = 540.0;
/// The box of the Master knob is this much wider than the knob on each side (`output_group`).
const KNOB_INSET: f32 = 2.0;
/// Width of the preset field on the single row; on two rows it takes what is left of the first.
const PILL_W: f32 = 204.0;

/// One row when everything fits, first with the brand words, then with its badge alone. Else two
/// fixed rows that both end at the right edge: the program (badge, preset, New, Save, Undo) above
/// tempo, layout, text size and output.
pub(in crate::modern_ui) fn render_top_bar(
    ui: &mut Ui,
    state: &mut Stage4PanelState,
    modern: &mut ModernUiState,
    audio: &AudioHandle,
    library: &mut BackupLibraryState,
    all_ready: bool,
) {
    let now = ui.ctx().input(|i| i.time);
    let width = ui.available_width();
    ui.spacing_mut().item_spacing = Vec2::new(5.0, 6.0);
    if width >= ONE_ROW_ICON_W {
        ui.horizontal(|ui| {
            ui.set_height(tokens::BAR_HEIGHT);
            let row = Row {
                brand_words: width >= ONE_ROW_W,
                stretch: false,
            };
            program_group(ui, state, modern, audio, library, now, row);
            controls::clock_group(ui, state, modern, audio, now);
            controls::layout_group(ui, modern);
            controls::scale_group(ui, modern);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                output::output_group(ui, state, modern, audio, all_ready, now, true)
            });
        });
        return;
    }
    ui.horizontal(|ui| {
        ui.set_height(tokens::BAR_HEIGHT);
        let row = Row {
            brand_words: false,
            stretch: true,
        };
        program_group(ui, state, modern, audio, library, now, row);
    });
    second_row(ui, state, modern, audio, all_ready, now, width);
}

/// Tempo, layout, text size and output, with equal gaps between these groups: the free width is
/// shared from the group widths of the last pass, and a pass whose widths changed is redone.
fn second_row(
    ui: &mut Ui,
    state: &mut Stage4PanelState,
    modern: &mut ModernUiState,
    audio: &AudioHandle,
    all_ready: bool,
    now: f64,
    width: f32,
) {
    let memory = egui::Id::new("ndm1_top_bar_groups");
    let last: Vec<f32> = ui.data(|d| d.get_temp(memory)).unwrap_or_default();
    let gap = even_gap(width, &last, ui.spacing().item_spacing.x);
    let mut widths = Vec::new();
    ui.horizontal(|ui| {
        ui.set_height(tokens::BAR_HEIGHT);
        let space = gap - ui.spacing().item_spacing.x;
        let mut measured = |ui: &mut Ui, draw: &mut dyn FnMut(&mut Ui)| {
            let left = ui.cursor().left();
            draw(ui);
            widths.push(ui.min_rect().right() - left);
            ui.add_space(space);
        };
        measured(ui, &mut |ui| {
            controls::clock_group(ui, state, modern, audio, now)
        });
        if width >= LAYOUT_IN_ROW_W {
            measured(ui, &mut |ui| controls::layout_group(ui, modern));
        }
        measured(ui, &mut |ui| controls::scale_group(ui, modern));
        let output = ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let meter = width >= METER_IN_ROW_W;
            output::output_group(ui, state, modern, audio, all_ready, now, meter);
            if width < LAYOUT_IN_ROW_W {
                controls::layout_menu(ui, modern);
            }
        });
        // the group starts where it is seen to: at the More menu, or at the knob inside its box
        let inset = if width < LAYOUT_IN_ROW_W {
            0.0
        } else {
            KNOB_INSET
        };
        widths.push(output.response.rect.width() - inset);
    });
    if widths != last {
        ui.data_mut(|d| d.insert_temp(memory, widths));
        ui.ctx().request_discard("top bar group widths changed");
        ui.ctx().request_repaint();
    }
}

/// The gap that spreads groups of these widths over `width`, never under `min`.
fn even_gap(width: f32, groups: &[f32], min: f32) -> f32 {
    if groups.len() < 2 {
        return min;
    }
    ((width - groups.iter().sum::<f32>()) / (groups.len() - 1) as f32).max(min)
}

/// How the program group sits in its row.
#[derive(Clone, Copy)]
struct Row {
    /// "ND MATRIX 1 / STUDIO ENGINE" beside the badge.
    brand_words: bool,
    /// The preset field takes what is left of the row.
    stretch: bool,
}

/// Brand, program stepper, preset pill, New, Save, Undo.
fn program_group(
    ui: &mut Ui,
    state: &mut Stage4PanelState,
    modern: &mut ModernUiState,
    audio: &AudioHandle,
    library: &mut BackupLibraryState,
    now: f64,
    row: Row,
) {
    // Brand: Black M1 + ND MATRIX 1 (optically centered to 26px bar height)
    m1_badge(ui, 26.0);
    if row.brand_words {
        let (brand_rect, _) = ui.allocate_exact_size(Vec2::new(84.0, 26.0), egui::Sense::hover());
        let p = ui.painter();
        let cy = brand_rect.center().y;
        p.text(
            egui::Pos2::new(brand_rect.left() + 1.0, cy - 5.2),
            egui::Align2::LEFT_CENTER,
            "ND MATRIX 1",
            egui::FontId::proportional(11.5),
            theme::text_primary(),
        );
        p.text(
            egui::Pos2::new(brand_rect.left() + 1.0, cy + 6.2),
            egui::Align2::LEFT_CENTER,
            "STUDIO ENGINE",
            egui::FontId::proportional(8.2),
            theme::text_secondary(),
        );
    }
    ui.separator();

    // Prev preset stepper + Preset Pill + Star + Next preset stepper + New + Save + Undo icon
    if step_arrow_button(ui, false)
        .on_hover_text("Previous Program")
        .clicked()
    {
        step_program(-1, state, modern, audio, library, now);
    }
    let dirty_prefix = if modern.dirty { "* " } else { "" };
    // The buttons after the preset field, in the order they are read.
    let mut after = |ui: &mut Ui, at: usize, state: &mut Stage4PanelState, modern: &mut _| match at
    {
        0 => {
            let modern: &mut ModernUiState = modern;
            let fav_key = overlays::current_fav_key(state, modern, library);
            let is_fav = modern.is_favorite(&fav_key);
            if star_button(ui, is_fav)
                .on_hover_text("Toggle Favorite")
                .clicked()
            {
                let added = modern.toggle_favorite(&fav_key);
                modern.show_toast(
                    if added {
                        "Added to Favorites"
                    } else {
                        "Removed from Favorites"
                    },
                    now,
                );
            }
        }
        1 => {
            let modern: &mut ModernUiState = modern;
            if step_arrow_button(ui, true)
                .on_hover_text("Next Program")
                .clicked()
            {
                step_program(1, state, modern, audio, library, now);
            }
        }
        2 => {
            let modern: &mut ModernUiState = modern;
            if ui
                .add(
                    egui::Button::new(egui::RichText::new("+ New").size(10.5))
                        .min_size(Vec2::new(48.0, 24.0)),
                )
                .clicked()
            {
                state.prog_id = "NEW".to_string();
                state.prog_title = "Init Program".to_string();
                modern.browser_selected = None;
                modern.dirty = true;
                modern.show_toast("Initialized blank preset", now);
            }
        }
        3 => {
            let modern: &mut ModernUiState = modern;
            if ui
                .add(
                    egui::Button::new(egui::RichText::new("Save").size(10.5))
                        .min_size(Vec2::new(42.0, 24.0)),
                )
                .clicked()
            {
                modern.open_save_modal_for_current(&state.prog_id, &state.prog_title);
            }
        }
        _ => {
            let modern: &mut ModernUiState = modern;
            if undo_icon_button(ui)
                .on_hover_text("Undo last program edit")
                .clicked()
            {
                // The plugin has no engine Undo (`app_shortcuts` is off only there), so the screen
                // must not go back while the sound stays.
                if modern.app_shortcuts {
                    state.restore_sample_name(audio.edit_count());
                    modern.undo_preset_views(state, audio.edit_count());
                }
                audio.send_command(AudioCommand::Program(ProgramEdit::Undo));
                modern.show_toast("Undo", now);
            }
        }
    };
    let pill = |ui: &mut Ui, width: f32, state: &Stage4PanelState, modern: &mut ModernUiState| {
        let (pill_rect, pill_resp) =
            ui.allocate_exact_size(Vec2::new(width, 24.0), egui::Sense::click());
        let pill_resp = pill_resp
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text("Open In-Window Preset Browser (Ctrl+K)");
        {
            let p = ui.painter();
            let border = if pill_resp.hovered() {
                accent_piano()
            } else {
                theme::border_strong()
            };
            p.rect(
                pill_rect,
                crate::modern_ui::theme::corner(5),
                theme::bg_inset(),
                Stroke::new(1.0_f32, border),
                egui::StrokeKind::Inside,
            );
            let id_rect = egui::Rect::from_min_size(
                pill_rect.min + Vec2::new(4.0, 3.0),
                Vec2::new(36.0, 18.0),
            );
            p.rect_filled(
                id_rect,
                crate::modern_ui::theme::corner(3),
                theme::dim_accent(accent_piano(), 32),
            );
            p.text(
                id_rect.center(),
                egui::Align2::CENTER_CENTER,
                &state.prog_id,
                egui::FontId::monospace(10.0),
                if modern.light_mode {
                    Color32::from_rgb(2, 132, 199)
                } else {
                    accent_piano()
                },
            );
            // Split / Layer tag beside the chevron; the name is cut off before it.
            let tag = if state.split_active { "Split" } else { "Layer" };
            let tag_w = 34.0;
            let tag_rect = egui::Rect::from_min_size(
                egui::Pos2::new(pill_rect.right() - 18.0 - tag_w, pill_rect.top() + 4.0),
                Vec2::new(tag_w, 16.0),
            );
            let name_left = id_rect.right() + 7.0;
            let mut name = egui::text::LayoutJob::simple_singleline(
                format!("{dirty_prefix}{}", state.prog_title),
                egui::FontId::proportional(11.0),
                theme::text_primary(),
            );
            name.wrap =
                egui::text::TextWrapping::truncate_at_width(tag_rect.left() - 4.0 - name_left);
            let name = p.layout_job(name);
            p.galley(
                egui::Pos2::new(name_left, pill_rect.center().y - name.size().y / 2.0),
                name,
                theme::text_primary(),
            );
            p.rect_filled(
                tag_rect,
                crate::modern_ui::theme::corner(8),
                theme::bg_surface_2(),
            );
            p.text(
                tag_rect.center(),
                egui::Align2::CENTER_CENTER,
                tag,
                egui::FontId::proportional(8.5),
                text_muted(),
            );
            let cx = pill_rect.right() - 10.0;
            let cy = pill_rect.center().y;
            p.add(egui::Shape::line(
                vec![
                    egui::Pos2::new(cx - 3.0, cy - 1.3),
                    egui::Pos2::new(cx, cy + 1.7),
                    egui::Pos2::new(cx + 3.0, cy - 1.3),
                ],
                Stroke::new(1.3_f32, text_muted()),
            ));
        }
        if pill_resp.clicked() {
            modern.browser_open = !modern.browser_open;
        }
    };
    if !row.stretch {
        pill(ui, PILL_W, state, modern);
        for at in 0..5 {
            after(ui, at, state, modern);
        }
    } else {
        // Laid out from the right edge, so that the field takes exactly what is left.
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            for at in (0..5).rev() {
                after(ui, at, state, modern);
            }
            pill(ui, ui.available_width(), state, modern);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_free_width_is_shared_between_the_groups() {
        assert_eq!(even_gap(100.0, &[20.0, 20.0, 30.0], 5.0), 15.0);
        assert_eq!(even_gap(70.0, &[20.0, 20.0, 30.0], 5.0), 5.0);
        assert_eq!(even_gap(100.0, &[], 5.0), 5.0);
    }

    /// The rows of the bar drawn `width` points wide: each painted text with its left edge.
    fn rows(width: f32) -> Vec<Vec<(String, f32)>> {
        let ctx = egui::Context::default();
        let (audio, _rx) = AudioHandle::new();
        let mut state = Stage4PanelState::default();
        let mut modern = ModernUiState::new(true);
        let mut library = BackupLibraryState::new();
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                Vec2::new(width, 520.0),
            )),
            ..Default::default()
        };
        let mut out = egui::FullOutput::default();
        for _ in 0..3 {
            out = ctx.run(input.clone(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    render_top_bar(ui, &mut state, &mut modern, &audio, &mut library, true)
                });
            });
        }
        let mut rows = std::collections::BTreeMap::<i32, Vec<(String, f32)>>::new();
        for s in &out.shapes {
            if let egui::Shape::Text(t) = &s.shape {
                let r = t.galley.rect.translate(t.pos.to_vec2());
                let text = t.galley.text().to_owned();
                assert!(
                    r.left() >= 0.0 && r.right() <= width,
                    "{width}: {text} {r:?}"
                );
                rows.entry((r.center().y / 30.0) as i32)
                    .or_default()
                    .push((text, r.left()));
            }
        }
        rows.into_values().collect()
    }

    fn has(row: &[(String, f32)], text: &str) -> bool {
        row.iter().any(|(t, _)| t == text)
    }

    const WORDS: &str = "ND MATRIX 1";

    #[test]
    fn a_wide_bar_is_one_row_with_the_brand_words() {
        // 1280 is the plugin editor's default width
        for width in [1280.0, 1400.0] {
            let rows = rows(width);
            assert_eq!(rows.len(), 1, "{width}: {rows:?}");
            assert!(has(&rows[0], WORDS) && has(&rows[0], "M1"), "{rows:?}");
        }
    }

    #[test]
    fn a_medium_bar_is_one_row_with_the_brand_icon_alone() {
        for width in [1140.0, 1200.0] {
            let rows = rows(width);
            assert_eq!(rows.len(), 1, "{width}: {rows:?}");
            assert!(has(&rows[0], "M1") && !has(&rows[0], WORDS), "{rows:?}");
        }
    }

    #[test]
    fn a_narrow_bar_is_two_rows_with_the_brand_icon_alone() {
        for width in [1100.0, 900.0, 720.0, 620.0, 530.0] {
            let rows = rows(width);
            assert_eq!(rows.len(), 2, "{width}: {rows:?}");
            assert!(has(&rows[0], "M1"), "{width}: {rows:?}");
            assert!(rows.iter().all(|r| !has(r, WORDS)), "{width}: {rows:?}");
            for text in ["+ New", "Save"] {
                assert!(has(&rows[0], text), "{width}: {text} {rows:?}");
            }
            for text in ["TAP", "A-", "A+", "Ready", "!"] {
                assert!(has(&rows[1], text), "{width}: {text} {rows:?}");
            }
        }
    }

    #[test]
    fn the_layout_switch_moves_into_a_menu_when_the_row_cannot_hold_it() {
        let wide = rows(720.0);
        assert!(has(&wide[1], "Tabs") && !has(&wide[1], "More"), "{wide:?}");
        let narrow = rows(620.0);
        assert!(
            !has(&narrow[1], "Tabs") && has(&narrow[1], "More"),
            "{narrow:?}"
        );
    }
}

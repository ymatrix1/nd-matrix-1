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

/// Widths of the top bar's groups, to wrap them as a whole. EMPIRICAL: measured from the painted
/// groups at UI scale 1.0 (points do not change with the scale), with a few points of margin.
const CLOCK_GROUP_W: f32 = 170.0;
const LAYOUT_GROUP_W: f32 = 165.0;
const SCALE_GROUP_W: f32 = 100.0;
const RIGHT_GROUP_W: f32 = 260.0;

pub(in crate::modern_ui) fn render_top_bar(
    ui: &mut Ui,
    state: &mut Stage4PanelState,
    modern: &mut ModernUiState,
    audio: &AudioHandle,
    library: &mut BackupLibraryState,
    all_ready: bool,
) {
    let now = ui.ctx().input(|i| i.time);
    // Fixed before any widget: a group that overflows would widen `max_rect` with it.
    let right_edge = ui.max_rect().right();
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(5.0, 6.0);
        ui.set_row_height(tokens::BAR_HEIGHT);
        program_group(ui, state, modern, audio, library, now);

        // Frames do not wrap on their own: start a new row when the next group would not fit.
        let fit = |ui: &mut Ui, width: f32| {
            if ui.cursor().left() + width > right_edge {
                ui.end_row();
            }
        };

        fit(ui, CLOCK_GROUP_W);
        controls::clock_group(ui, state, modern, audio, now);
        fit(ui, LAYOUT_GROUP_W);
        controls::layout_group(ui, modern);
        fit(ui, SCALE_GROUP_W);
        controls::scale_group(ui, modern);
        fit(ui, RIGHT_GROUP_W);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            output::output_group(ui, state, modern, audio, all_ready, now)
        });
    });
}

/// Brand, program stepper, preset pill, New, Save, Undo.
fn program_group(
    ui: &mut Ui,
    state: &mut Stage4PanelState,
    modern: &mut ModernUiState,
    audio: &AudioHandle,
    library: &mut BackupLibraryState,
    now: f64,
) {
    // Brand: Black M1 + ND MATRIX 1 (optically centered to 26px bar height)
    m1_badge(ui, 26.0);
    let (brand_rect, _) = ui.allocate_exact_size(Vec2::new(84.0, 26.0), egui::Sense::hover());
    {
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
            text_muted(),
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
    let (pill_rect, pill_resp) =
        ui.allocate_exact_size(Vec2::new(204.0, 24.0), egui::Sense::click());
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
        let id_rect =
            egui::Rect::from_min_size(pill_rect.min + Vec2::new(4.0, 3.0), Vec2::new(36.0, 18.0));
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
        // Split / Layer tag beside the chevron; the name is cut off before it. A wider pill
        // would wrap the top bar in the plugin editor at its default width.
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
        name.wrap = egui::text::TextWrapping::truncate_at_width(tag_rect.left() - 4.0 - name_left);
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
    if step_arrow_button(ui, true)
        .on_hover_text("Next Program")
        .clicked()
    {
        step_program(1, state, modern, audio, library, now);
    }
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
    if ui
        .add(
            egui::Button::new(egui::RichText::new("Save").size(10.5))
                .min_size(Vec2::new(42.0, 24.0)),
        )
        .clicked()
    {
        modern.open_save_modal_for_current(&state.prog_id, &state.prog_title);
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_narrow_bar_wraps_inside_the_window() {
        let ctx = egui::Context::default();
        let (audio, _rx) = AudioHandle::new();
        let mut state = Stage4PanelState::default();
        let mut modern = ModernUiState::new(true);
        let mut library = BackupLibraryState::new();
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                Vec2::new(720.0, 520.0),
            )),
            ..Default::default()
        };
        let out = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                render_top_bar(ui, &mut state, &mut modern, &audio, &mut library, true)
            });
        });
        let mut rows = std::collections::BTreeSet::new();
        for s in &out.shapes {
            if let egui::Shape::Text(t) = &s.shape {
                assert!(t.pos.x < 720.0, "{}", t.galley.text());
                rows.insert((t.pos.y / 30.0) as i32);
            }
        }
        assert!(rows.len() > 1, "the groups wrap: {rows:?}");
    }
}

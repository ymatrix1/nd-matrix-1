//! ND Matrix 1 Modern Responsive Pro-VST UI Shell.
//!
//! Mirrors `docs/mockups/modern-vst-ui.html`:
//! - Unified Top Command Bar (`M1` badge, Preset Pill + Favorite + New + Save, BPM, Responsive
//!   Auto/Inline/2x2/Tabs switcher, Master + Stereo Meter, Setup/Ready, Settings, Panic)
//! - Morph, Scene I/II, Live 1-8, Split, and Transpose Ribbon
//! - Responsive 4-bay console (`Organ`, `Piano`, `Synth`, `Effects`)
//! - Collapsible Performance Footer (Wheels / 2D XY Pad + 4-Zone Keybed)
//! - In-Window Preset Browser, Save Modal, 10-Section Settings Sidebar, and First-Run Setup Wizard

pub mod arp_pattern;
pub mod bays;
pub mod components;
pub mod drop;
pub mod footer;
pub mod fx_focus;
pub mod fx_modes;
mod keybed_geometry;
mod keybed_scroll;
mod ladders;
pub mod layer_ops;
mod layer_solo;
pub mod layer_views;
pub mod menu_persist;
mod meter;
pub mod midi_learn_panel;
pub mod overlays;
pub mod persist;
pub mod preset_undo;
mod program_mirror;
mod program_mirror_panel;
mod program_store;
pub mod screens;
pub mod shared_prefs;
mod shell;
pub mod shortcuts;
pub mod state;
pub mod synth_arp;
pub mod synth_env;
pub mod synth_filter;
pub mod synth_tabs;
pub mod synth_view;
pub mod synth_voice;
pub mod system_theme;
pub mod theme;
mod toast;
pub mod widgets;
mod zone_rail;
pub mod zones;

pub use state::{EffectiveLayout, LayoutMode, ModernUiState, SectionTab};
pub use theme::{apply_modern_visuals, m1_window_icon};

use crate::audio::AudioHandle;
use crate::library::BackupLibraryState;
use crate::os_update_panel::OsUpdatePanel;
use crate::panel::Stage4PanelState;
use egui::Stroke;
use shell::{render_morph_ribbon, render_setup_banner, render_top_bar};
use theme::{accent_fx, accent_organ, accent_piano, accent_synth, tokens};
use widgets::chip_button;

/// Renders the complete ND Matrix 1 Modern Responsive VST UI.
pub fn render_modern_ui(
    ctx: &egui::Context,
    state: &mut Stage4PanelState,
    modern: &mut ModernUiState,
    audio: &AudioHandle,
    library: &mut BackupLibraryState,
    os_update: &mut OsUpdatePanel,
) {
    let window = shortcuts::window_size(ctx);
    ctx.set_zoom_factor(shortcuts::applied_zoom(modern.ui_scale, window));
    // Closing Settings drops an unsaved style.
    if !modern.settings_open {
        modern.styles.draft = None;
        modern.styles.error = None;
    }
    // The style of this frame: the page's draft, the run's flag, else the chosen one. Set every
    // frame: two plugin editors can share a thread.
    let style = modern.styles.draft.as_ref().map_or_else(
        || {
            let name = modern
                .ui_style_override
                .as_deref()
                .unwrap_or(&modern.ui_style);
            theme::skin::user::resolve(name, &modern.styles.list)
        },
        theme::skin::user::UserStyle::skin,
    );
    theme::skin::set_active(style);
    modern.resolve_theme(ctx.system_theme(), style);
    let applied = egui::Id::new("ndm1_applied_look");
    // What this context was styled with. One never styled by this function has the shipped dark
    // look from the app. The light mode flag is shared by every context, so it is not enough.
    let before = ctx.data(|d| d.get_temp::<(theme::skin::Skin, bool)>(applied));
    let look = (style, modern.light_mode);
    if theme::light_mode_flag() != modern.light_mode
        || before.unwrap_or((theme::skin::Skin::CURRENT, false)) != look
    {
        theme::apply_modern_visuals_mode(ctx, modern.light_mode);
    }
    ctx.data_mut(|d| d.insert_temp(applied, look));

    layer_solo::escape(ctx, state, modern);
    shortcuts::handle(ctx, state, modern, os_update.is_loaded());
    modern.sync_program(state);
    modern.follow_engine_menus(state, audio.control().and_then(|c| c.engine_menus()));
    audio.midi_learn().show(ctx, state, modern);
    // A Learn left waiting after Settings closed would bind the next stray movement.
    if !modern.settings_open {
        audio.midi_learn().cancel();
    }
    audio.set_midi_options(modern.follow_midi_clock, modern.extern_arp);
    state.program_ui.preset_pc = modern.preset_pc;
    if let Some(bpm) = audio.take_clock_tempo() {
        modern.follow_external_tempo(bpm, ctx.input(|i| i.time));
    }

    let avail_w = ctx.screen_rect().width();
    let eff = modern.layout.effective(avail_w);
    let now = ctx.input(|i| i.time);
    if let Some(path) = overlays::poll_pending_file_pick(ctx, modern, library, os_update, now) {
        drop::open_loose_file(&path, state, modern, audio, library, now);
    }
    drop::handle_dropped_files(ctx, state, modern, audio, library, os_update);
    modern.toast_load_errors(&mut library.load_errors, now);
    let fw_ok = os_update.is_loaded();
    let bank_ok = library.archive.is_some();

    // 1. Top Command Bar
    let topbar_fill = theme::bg_top_bar();
    egui::TopBottomPanel::top("ndm1_top_bar")
        .frame(
            egui::Frame::NONE
                .fill(topbar_fill)
                .stroke(Stroke::new(1.0_f32, theme::border_subtle()))
                .inner_margin(egui::Margin::symmetric(10, 5)),
        )
        .show(ctx, |ui| {
            render_top_bar(ui, state, modern, audio, library, fw_ok && bank_ok);
        });

    render_setup_banner(ctx, modern, fw_ok, bank_ok);

    // 2. Morph, Scene, Live, Split & Transpose Ribbon
    let ribbon_fill = theme::bg_ribbon();
    egui::TopBottomPanel::top("ndm1_morph_ribbon")
        .frame(
            egui::Frame::NONE
                .fill(ribbon_fill)
                .stroke(Stroke::new(1.0_f32, theme::border_subtle()))
                .inner_margin(egui::Margin::symmetric(10, 4)),
        )
        .show(ctx, |ui| {
            render_morph_ribbon(ui, state, modern, audio);
        });

    // 4. Collapsible Performance Footer (Wheels / XY Pad + 4-Zone Keybed)
    let footer_fill = theme::bg_footer();
    egui::TopBottomPanel::bottom("ndm1_perf_footer")
        .frame(
            egui::Frame::NONE
                .fill(footer_fill)
                .stroke(Stroke::new(1.0_f32, theme::border_subtle()))
                .inner_margin(egui::Margin::symmetric(10, 5)),
        )
        .show(ctx, |ui| {
            footer::render_footer(ui, state, modern, audio);
        });

    // 3. Responsive 4-Bay Studio Console
    egui::CentralPanel::default()
        .frame(
            egui::Frame::NONE
                .fill(theme::bg_chassis())
                .inner_margin(egui::Margin::same(0)),
        )
        .show(ctx, |ui| {
            if eff == EffectiveLayout::Compact {
                egui::Frame::NONE
                    .inner_margin(egui::Margin {
                        left: tokens::CARD_MARGIN,
                        right: tokens::CARD_MARGIN,
                        top: 8,
                        bottom: 2,
                    })
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            for (lbl, tab, col) in [
                                ("Organ", SectionTab::Organ, accent_organ()),
                                ("Piano", SectionTab::Piano, accent_piano()),
                                ("Synth", SectionTab::Synth, accent_synth()),
                                ("Effects", SectionTab::Effects, accent_fx()),
                            ] {
                                if chip_button(ui, lbl, modern.active_section_tab == tab, col)
                                    .clicked()
                                {
                                    modern.active_section_tab = tab;
                                }
                            }
                        });
                    });
            }

            let avail_h = ui.available_height();
            let row_h = match eff {
                // whole points, so the second row does not start between pixels
                EffectiveLayout::Stacked => ((avail_h - 30.0) * 0.5 - 14.0).max(274.0).floor(),
                EffectiveLayout::Inline => (avail_h - 34.0).max(320.0),
                EffectiveLayout::Compact => (avail_h - 56.0).max(300.0),
            };
            ctx.data_mut(|d| d.insert_temp(egui::Id::new("ndm1_bay_row_height"), row_h));

            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    egui::Frame::NONE
                        .inner_margin(egui::Margin::symmetric(tokens::CARD_MARGIN, 8))
                        .show(ui, |ui| match eff {
                            EffectiveLayout::Inline => {
                                egui::ScrollArea::horizontal()
                                    .id_salt("ndm1_inline_hscroll")
                                    .auto_shrink([false, false])
                                    .show(ui, |ui| {
                                        ui.set_min_width(ui.available_width().max(2120.0));
                                        ui.columns(4, |cols| {
                                            bays::render_organ_bay(
                                                &mut cols[0],
                                                state,
                                                modern,
                                                audio,
                                            );
                                            bays::render_piano_bay(
                                                &mut cols[1],
                                                state,
                                                modern,
                                                audio,
                                                library,
                                            );
                                            bays::render_synth_bay(
                                                &mut cols[2],
                                                state,
                                                modern,
                                                audio,
                                            );
                                            bays::render_effects_bay(
                                                &mut cols[3],
                                                state,
                                                modern,
                                                audio,
                                            );
                                        });
                                    });
                            }
                            EffectiveLayout::Stacked => {
                                ui.spacing_mut().item_spacing.x = tokens::CARD_GUTTER;
                                bays::equal_row(ui, 0, row_h, |ui| {
                                    ui.columns(2, |cols| {
                                        bays::render_organ_bay(&mut cols[0], state, modern, audio);
                                        bays::render_piano_bay(
                                            &mut cols[1],
                                            state,
                                            modern,
                                            audio,
                                            library,
                                        );
                                    });
                                });
                                ui.add_space(tokens::CARD_GUTTER - ui.spacing().item_spacing.y);
                                bays::equal_row(ui, 1, row_h, |ui| {
                                    ui.columns(2, |cols| {
                                        bays::render_synth_bay(&mut cols[0], state, modern, audio);
                                        bays::render_effects_bay(
                                            &mut cols[1],
                                            state,
                                            modern,
                                            audio,
                                        );
                                    });
                                });
                            }
                            EffectiveLayout::Compact => match modern.active_section_tab {
                                SectionTab::Organ => {
                                    bays::render_organ_bay(ui, state, modern, audio)
                                }
                                SectionTab::Piano => {
                                    bays::render_piano_bay(ui, state, modern, audio, library)
                                }
                                SectionTab::Synth => {
                                    bays::render_synth_bay(ui, state, modern, audio)
                                }
                                SectionTab::Effects => {
                                    bays::render_effects_bay(ui, state, modern, audio)
                                }
                            },
                        });
                });
        });

    // 5. In-Window Overlays
    overlays::render_preset_browser(ctx, state, modern, audio, library);
    overlays::render_save_modal(ctx, state, modern, audio, library);
    overlays::render_settings_drawer(
        ctx,
        modern,
        &mut state.program_ui.menu,
        audio,
        library,
        os_update,
    );
    load_requested_live_slots(ctx, state, modern, audio, library);
    load_requested_settings(ctx, state, modern, audio, library);
    overlays::render_setup_wizard(ctx, modern, audio, library, os_update);

    // 6. Floating Toast Notification
    let now = ctx.input(|i| i.time);
    if let Some(msg) = modern.active_toast(now).map(str::to_owned) {
        // Without input no later frame comes by itself to take the toast down (D462).
        if let Some(left) = modern.toast_remaining(now) {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(left));
        }
        toast::show(ctx, msg);
    }
}

/// Applies the backup's `Settings.ns4t` when Settings asked for it.
fn load_requested_settings(
    ctx: &egui::Context,
    state: &mut Stage4PanelState,
    modern: &mut ModernUiState,
    audio: &AudioHandle,
    library: &mut BackupLibraryState,
) {
    if !std::mem::take(&mut modern.backup_settings_requested) {
        return;
    }
    let now = ctx.input(|i| i.time);
    match library.import_backup_settings(&mut state.program_ui.menu, audio) {
        Ok(message) => modern.show_toast(message, now),
        Err(error) => modern.show_toast(format!("Error: {error}"), now),
    }
}

/// Loads the backup's `.ns4l` entries into the eight Live slots when Settings asked for it
/// (standalone and plugin share this screen).
fn load_requested_live_slots(
    ctx: &egui::Context,
    state: &mut Stage4PanelState,
    modern: &mut ModernUiState,
    audio: &AudioHandle,
    library: &mut BackupLibraryState,
) {
    if !std::mem::take(&mut modern.live_slots_requested) {
        return;
    }
    let now = ctx.input(|i| i.time);
    match library.import_live_slots(&mut state.program_ui.library) {
        Ok((message, filled)) => {
            for command in state.program_ui.live_slots_replaced(&filled) {
                audio.send_command(command);
            }
            modern.show_toast(message, now);
        }
        Err(error) => modern.show_toast(format!("Error: {error}"), now),
    }
}

#[cfg(test)]
mod getting_started_tests;
#[cfg(test)]
mod shell_tests;

#[cfg(test)]
mod showback_tests;

#[cfg(test)]
mod tests {
    use super::*;

    /// Through the render function, as the app runs it.
    #[test]
    fn every_context_gets_the_light_look_not_only_the_first() {
        for _ in 0..2 {
            let ctx = egui::Context::default();
            let (audio, _rx) = AudioHandle::new();
            let mut state = Stage4PanelState::default();
            let mut modern = ModernUiState::new(true);
            let mut library = BackupLibraryState::new();
            let mut os = OsUpdatePanel::with_args(None, None, &[]);
            let _ = ctx.run(egui::RawInput::default(), |ctx| {
                render_modern_ui(ctx, &mut state, &mut modern, &audio, &mut library, &mut os);
            });
            assert!(!ctx.style().visuals.dark_mode);
        }
    }

    #[test]
    fn a_requested_load_fills_the_slots_and_recalls_the_active_one() {
        use crate::audio::{AudioCommand, ProgramEdit};
        use crate::library::support::build_synthetic_zip_stored;
        use nord_core::cbin::ProgramDecoded;

        let mut program = ProgramDecoded::default();
        program.global.tempo_bpm = 93.0;
        let bytes = program.to_live_cbin_file(2).unwrap().to_bytes();
        let zip = build_synthetic_zip_stored(&[("Live/Bank 1/Live 2.ns4l", &bytes)]);
        let path = std::env::temp_dir().join(format!("ns4-live-{}.ns4b", std::process::id()));
        std::fs::write(&path, zip).unwrap();

        let ctx = egui::Context::default();
        let (audio, rx) = AudioHandle::new();
        let mut state = Stage4PanelState::default();
        let mut modern = ModernUiState::new(true);
        modern.persist_paths = false;
        let mut library = BackupLibraryState::new();
        library.open_backup_path(&path).unwrap();
        let mut os_update = OsUpdatePanel::new(None, None);
        state.program_ui.live.select(3);
        modern.live_slots_requested = true;
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            render_modern_ui(
                ctx,
                &mut state,
                &mut modern,
                &audio,
                &mut library,
                &mut os_update,
            );
        });
        assert!(!modern.live_slots_requested);
        assert!(state.program_ui.library.live(2).is_some());
        let recalled = rx.try_iter().find_map(|c| match c {
            AudioCommand::Program(ProgramEdit::Recall(state)) => Some(state),
            _ => None,
        });
        let mut probe = nord_core::engine::Stage4Engine::new(48_000.0);
        probe.apply_state(recalled.expect("the active slot is recalled"));
        assert_eq!(probe.master_clock.bpm, 93.0);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn a_request_without_a_library_reports_the_error() {
        let ctx = egui::Context::default();
        let (audio, _rx) = AudioHandle::new();
        let mut state = Stage4PanelState::default();
        let mut modern = ModernUiState::new(true);
        let mut library = BackupLibraryState::new();
        modern.live_slots_requested = true;
        load_requested_live_slots(&ctx, &mut state, &mut modern, &audio, &mut library);
        assert_eq!(
            modern.active_toast(0.0),
            Some("Error: Open a sound library first")
        );
    }

    #[test]
    fn a_settings_request_is_taken_once_and_reports_the_result() {
        let ctx = egui::Context::default();
        let (audio, rx) = AudioHandle::new();
        let mut state = Stage4PanelState::default();
        let mut modern = ModernUiState::new(true);
        let mut library = BackupLibraryState::new();
        modern.backup_settings_requested = true;
        load_requested_settings(&ctx, &mut state, &mut modern, &audio, &mut library);
        assert!(!modern.backup_settings_requested);
        assert_eq!(
            modern.active_toast(0.0),
            Some("Error: Open a sound library first")
        );
        assert_eq!(rx.try_iter().count(), 0);
    }

    #[test]
    fn full_modern_ui_renders_across_all_responsive_widths() {
        let ctx = egui::Context::default();
        apply_modern_visuals(&ctx);
        let (audio, _rx) = AudioHandle::new();
        let mut state = Stage4PanelState::default();
        let mut modern = ModernUiState::new(true);
        let mut library = BackupLibraryState::new();
        let mut os_update = OsUpdatePanel::new(None, None);

        for width in [1600.0_f32, 1280.0, 720.0] {
            let raw = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::Vec2::new(width, 900.0),
                )),
                ..Default::default()
            };
            let _ = ctx.run(raw, |ctx| {
                render_modern_ui(
                    ctx,
                    &mut state,
                    &mut modern,
                    &audio,
                    &mut library,
                    &mut os_update,
                );
            });
        }
    }
}

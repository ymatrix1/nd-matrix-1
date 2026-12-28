//! Layer SOLO of the Program area (manual p.15 and p.42): the SOLO chip of the ribbon monitors the
//! layer whose button was pressed last. SOLO again or Escape leaves; a loaded program ends it.
//!
//! Standalone app only: the plugin's engine has no host parameter for a monitor state. The
//! section `S` chips are a different function (they switch the other sections off).

use crate::audio::{AudioCommand, AudioHandle, ProgramEdit};
use crate::modern_ui::theme::accent_warn;
use crate::modern_ui::widgets::chip_button;
use crate::modern_ui::zones::{LayerKb, Section};
use crate::modern_ui::ModernUiState;
use crate::panel::Stage4PanelState;
use nord_core::morph::LayerId;

/// The layer SOLO monitors: the one whose layer button was pressed last. Without a press since
/// the program loaded it is the focused layer of the first section that has it on (else Organ),
/// and SOLO keeps that layer while it stays on.
fn target(kb: &LayerKb, state: &Stage4PanelState) -> LayerId {
    let on = [
        state.organ_a_active,
        state.organ_b_active,
        state.piano_a_active,
        state.piano_b_active,
        state.synth_a_active,
        state.synth_b_active,
        state.synth_c_active,
    ];
    let slot = |s: Section| s.first_layer() + kb.focus(s);
    if let Some((section, layer)) = kb.last_press() {
        return LayerId::ALL[section.first_layer() + layer];
    }
    state.program_ui.layer_solo_sent.unwrap_or_else(|| {
        let section = [Section::Organ, Section::Piano, Section::Synth]
            .into_iter()
            .find(|&s| on[slot(s)])
            .unwrap_or(Section::Organ);
        LayerId::ALL[slot(section)]
    })
}

fn name(layer: LayerId) -> &'static str {
    match layer {
        LayerId::OrganA => "ORG A",
        LayerId::OrganB => "ORG B",
        LayerId::PianoA => "PNO A",
        LayerId::PianoB => "PNO B",
        LayerId::SynthA => "SYN A",
        LayerId::SynthB => "SYN B",
        LayerId::SynthC => "SYN C",
    }
}

/// Escape leaves SOLO (the manual's EXIT) when no overlay is open; with one open it only closes
/// that. Runs before [`super::shortcuts::handle`], which closes the overlays.
pub(super) fn escape(ctx: &egui::Context, state: &mut Stage4PanelState, modern: &ModernUiState) {
    let overlay = modern.browser_open
        || modern.save_modal_open
        || modern.settings_open
        || modern.setup_wizard_open;
    if !overlay && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        state.program_ui.layer_solo = false;
    }
}

/// The SOLO chip, and the engine command when the monitored layer changed.
pub(super) fn chip(
    ui: &mut egui::Ui,
    state: &mut Stage4PanelState,
    modern: &ModernUiState,
    audio: &AudioHandle,
) {
    if !modern.app_shortcuts {
        return;
    }
    let layer = target(&modern.kb, state);
    let label = if state.program_ui.layer_solo {
        format!("SOLO {}", name(layer))
    } else {
        "SOLO".to_string()
    };
    if chip_button(ui, &label, state.program_ui.layer_solo, accent_warn())
        .on_hover_text("Hear only the layer whose button was pressed last (SOLO or Esc leaves)")
        .clicked()
    {
        state.program_ui.layer_solo = !state.program_ui.layer_solo;
    }
    let want = state.program_ui.layer_solo.then_some(layer);
    // A full command queue: try again on the next frame.
    if want != state.program_ui.layer_solo_sent
        && audio.send_command(AudioCommand::Program(ProgramEdit::LayerMonitor(want)))
    {
        state.program_ui.layer_solo_sent = want;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::AudioCommand;

    struct App {
        ctx: egui::Context,
        state: Stage4PanelState,
        modern: ModernUiState,
        audio: AudioHandle,
        rx: crossbeam_channel::Receiver<AudioCommand>,
        chip: egui::Pos2,
    }

    impl App {
        fn new(standalone: bool) -> Self {
            let (audio, rx) = AudioHandle::new();
            let mut modern = ModernUiState::new(true);
            modern.app_shortcuts = standalone;
            let mut app = Self {
                ctx: egui::Context::default(),
                state: Stage4PanelState::default(),
                modern,
                audio,
                rx,
                chip: egui::Pos2::ZERO,
            };
            app.frame(Vec::new());
            app
        }

        /// One frame; returns the monitor commands it sent.
        fn frame(&mut self, events: Vec<egui::Event>) -> Vec<Option<LayerId>> {
            let input = egui::RawInput {
                events,
                ..Default::default()
            };
            let _ = self.ctx.run(input, |ctx| {
                escape(ctx, &mut self.state, &self.modern);
                egui::CentralPanel::default().show(ctx, |ui| {
                    self.chip = ui.cursor().min + egui::vec2(8.0, 8.0);
                    chip(ui, &mut self.state, &self.modern, &self.audio);
                });
            });
            self.rx
                .try_iter()
                .filter_map(|c| match c {
                    AudioCommand::Program(ProgramEdit::LayerMonitor(layer)) => Some(layer),
                    _ => None,
                })
                .collect()
        }

        fn click(&mut self) -> Vec<Option<LayerId>> {
            let pos = self.chip;
            let button = |pressed| egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            };
            self.frame(vec![
                egui::Event::PointerMoved(pos),
                button(true),
                button(false),
            ])
        }

        fn escape(&mut self) -> Vec<Option<LayerId>> {
            self.frame(vec![egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Default::default(),
            }])
        }
    }

    #[test]
    fn solo_follows_the_last_pressed_layer_and_a_second_press_leaves() {
        let mut app = App::new(true);
        app.modern.kb.press_layer(Section::Piano, 1);
        assert_eq!(app.click(), [Some(LayerId::PianoB)]);
        app.modern.kb.press_layer(Section::Synth, 2);
        assert_eq!(app.frame(Vec::new()), [Some(LayerId::SynthC)]);
        assert_eq!(app.frame(Vec::new()), [], "sent once");
        assert_eq!(app.click(), [None]);
    }

    #[test]
    fn escape_leaves_solo_after_the_overlays() {
        let mut app = App::new(true);
        app.click();
        app.modern.browser_open = true;
        assert_eq!(app.escape(), [], "Escape belongs to the open overlay");
        app.modern.browser_open = false;
        assert_eq!(app.escape(), [None]);
        assert!(!app.state.program_ui.layer_solo);
    }

    #[test]
    fn a_loaded_program_ends_solo() {
        let mut app = App::new(true);
        app.click();
        app.state
            .apply_program(&nord_core::cbin::ProgramDecoded::default());
        assert_eq!(app.frame(Vec::new()), [None]);
    }

    /// Loads a program with only Piano A on, as the app does: apply, then mirror.
    fn load_piano_program(app: &mut App) {
        let mut prog = nord_core::cbin::ProgramDecoded::default();
        prog.piano.layer_a.enabled = true;
        app.state.apply_program(&prog);
        app.modern.sync_program(&mut app.state);
        app.state.organ_a_active = false;
        app.state.piano_a_active = true;
        app.state.synth_a_active = false;
    }

    #[test]
    fn a_program_load_is_not_a_layer_press() {
        let mut app = App::new(true);
        app.modern.kb.press_layer(Section::Organ, 1);
        load_piano_program(&mut app);
        assert_eq!(app.click(), [Some(LayerId::PianoA)]);
    }

    #[test]
    fn a_scene_switch_keeps_the_monitored_layer() {
        // with a press, and before any press
        for (press, layer) in [(true, LayerId::PianoB), (false, LayerId::PianoA)] {
            let mut app = App::new(true);
            load_piano_program(&mut app);
            if press {
                app.modern.kb.press_layer(Section::Piano, 1);
            }
            assert_eq!(app.click(), [Some(layer)]);
            app.modern.show_scene(&mut app.state, true);
            assert_eq!(app.frame(Vec::new()), [], "press: {press}");
        }
    }

    #[test]
    fn before_any_press_solo_takes_the_first_section_that_is_on() {
        let kb = LayerKb::default();
        let state = Stage4PanelState {
            organ_a_active: false,
            piano_a_active: true,
            ..Default::default()
        };
        assert_eq!(target(&kb, &state), LayerId::PianoA);
    }

    #[test]
    fn the_plugin_editor_has_no_solo_chip() {
        let mut app = App::new(false);
        assert_eq!(app.click(), []);
        assert!(!app.state.program_ui.layer_solo);
    }
}

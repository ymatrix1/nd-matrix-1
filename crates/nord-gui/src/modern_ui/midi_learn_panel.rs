//! The MIDI learn list in Settings > MIDI (standalone and plugin): one row per bindable control with Learn,
//! range, invert, channel and Clear. Spec: `midi-and-control.md` section 6.2.

use crate::midi_learn::{targets::TARGETS, LearnHub};
use crate::modern_ui::theme;
use nord_core::midi_learn::{Binding, Source};

/// Width of the name column, so that every Learn button starts at the same x.
const NAME_WIDTH: f32 = 100.0;
/// Height of a row: names, buttons and fields share one centre line.
const ROW_HEIGHT: f32 = crate::modern_ui::theme::tokens::BUTTON_HEIGHT;
/// Width of the Learn or Cancel button.
const BUTTON_WIDTH: f32 = 56.0;
/// Width of the column naming the source, so that every Clear button starts at the same x.
const SOURCE_WIDTH: f32 = 130.0;

/// One user action of a row.
#[derive(Debug, Clone, PartialEq)]
enum Action {
    Learn(&'static str),
    Cancel,
    /// The edited binding replaces the one of its control.
    Set(Binding),
    Clear(&'static str),
    ClearAll,
}

fn act(hub: &LearnHub, action: Action) {
    match action {
        Action::Learn(id) => {
            hub.learn(id);
        }
        Action::Cancel => hub.cancel(),
        // Replacing an existing binding cannot find the map full.
        Action::Set(binding) => hub.edit(|map| {
            let _ = map.bind(binding);
        }),
        Action::Clear(id) => hub.edit(|map| {
            map.unbind(id);
        }),
        Action::ClearAll => {
            hub.cancel();
            hub.edit(|map| map.clear());
        }
    }
}

fn channel_of(source: Source) -> Option<u8> {
    match source {
        Source::Cc { channel, .. }
        | Source::PitchBend { channel }
        | Source::Aftertouch { channel }
        | Source::ProgramChange { channel, .. } => channel,
    }
}

fn with_channel(mut source: Source, new: Option<u8>) -> Source {
    match &mut source {
        Source::Cc { channel, .. }
        | Source::PitchBend { channel }
        | Source::Aftertouch { channel }
        | Source::ProgramChange { channel, .. } => *channel = new,
    }
    source
}

/// What the controller sends, as a user reads it (channels and programs from 1 as on the panel).
fn describe(source: Source) -> String {
    let what = match source {
        Source::Cc { controller, .. } => format!("CC {controller}"),
        Source::PitchBend { .. } => "Pitch bend".to_string(),
        Source::Aftertouch { .. } => "Aftertouch".to_string(),
        Source::ProgramChange { program, .. } => format!("Program {}", u16::from(program) + 1),
    };
    match channel_of(source) {
        Some(c) => format!("{what}, ch {}", c + 1),
        None => format!("{what}, any ch"),
    }
}

/// Range, invert and channel of one binding; `Some` when the user changed something.
fn edit_row(ui: &mut egui::Ui, mut binding: Binding) -> Option<Binding> {
    let mut changed = false;
    for (label, end) in [("Min", &mut binding.min), ("Max", &mut binding.max)] {
        let mut percent = *end * 100.0;
        ui.label(egui::RichText::new(label).size(10.0));
        let drag = egui::DragValue::new(&mut percent)
            .range(0.0..=100.0)
            .suffix("%")
            .max_decimals(0);
        if ui.add(drag).changed() {
            *end = percent / 100.0;
            changed = true;
        }
    }
    changed |= ui.checkbox(&mut binding.invert, "Invert").changed();
    let learned = channel_of(binding.source);
    let mut any = learned.is_none();
    if ui.checkbox(&mut any, "Any channel").changed() {
        // Turning it off again falls back to channel 1; Learn picks up the real one.
        binding.source = with_channel(binding.source, (!any).then_some(0));
        changed = true;
    }
    changed.then_some(binding)
}

/// A label in a column of fixed width, on the row's centre line.
fn column(ui: &mut egui::Ui, width: f32, text: egui::RichText) {
    ui.allocate_ui_with_layout(
        egui::vec2(width, ROW_HEIGHT),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.set_min_width(width);
            ui.label(text);
        },
    );
}

/// Learn and Cancel share one width, so what follows them does not move.
fn learn_button(ui: &mut egui::Ui, label: &str) -> bool {
    let button = egui::Button::new(label).min_size(egui::vec2(BUTTON_WIDTH, ROW_HEIGHT));
    ui.add(button).clicked()
}

/// Draws the list and applies what the user did. A bound control takes a second line for its
/// range, invert and channel, so the columns stay aligned whatever the source is called.
pub fn show(ui: &mut egui::Ui, hub: &LearnHub) {
    let map = hub.map();
    let learning = hub.learning();
    let mut actions = Vec::new();
    ui.spacing_mut().item_spacing.x = 8.0;
    ui.spacing_mut().interact_size.y = ROW_HEIGHT;
    ui.label(
        egui::RichText::new("Press Learn, then move a knob, fader, stick or button.")
            .size(11.0)
            .color(theme::text_secondary()),
    );
    let mut group = "";
    for target in TARGETS {
        if target.group != group {
            group = target.group;
            ui.add_space(4.0);
            ui.label(egui::RichText::new(group).size(11.0).strong());
        }
        let binding = map.get(target.id);
        ui.horizontal(|ui| {
            column(ui, NAME_WIDTH, egui::RichText::new(target.name).size(11.0));
            if learning == Some(target.id) {
                if learn_button(ui, "Cancel") {
                    actions.push(Action::Cancel);
                }
                ui.label("Move a control...");
            } else if learn_button(ui, "Learn") {
                actions.push(Action::Learn(target.id));
            }
            if let Some(binding) = binding {
                let source = egui::RichText::new(describe(binding.source)).strong();
                column(ui, SOURCE_WIDTH, source);
                if ui.button("Clear").clicked() {
                    actions.push(Action::Clear(target.id));
                }
            }
        });
        if let Some(binding) = binding {
            ui.horizontal(|ui| {
                ui.add_space(NAME_WIDTH + ui.spacing().item_spacing.x);
                if let Some(edited) = edit_row(ui, binding.clone()) {
                    actions.push(Action::Set(edited));
                }
            });
        }
    }
    if !map.bindings().is_empty() && ui.button("Clear all").clicked() {
        actions.push(Action::ClearAll);
    }
    for action in actions {
        act(hub, action);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CC: Source = Source::Cc {
        channel: Some(0),
        controller: 74,
    };

    #[test]
    fn sources_read_with_one_based_numbers() {
        assert_eq!(describe(CC), "CC 74, ch 1");
        assert_eq!(describe(with_channel(CC, None)), "CC 74, any ch");
        let program = Source::ProgramChange {
            channel: Some(15),
            program: 127,
        };
        assert_eq!(describe(program), "Program 128, ch 16");
    }

    #[test]
    fn actions_edit_and_clear_the_bindings() {
        let hub = LearnHub::default();
        act(&hub, Action::Learn("master_level"));
        assert_eq!(hub.learning(), Some("master_level"));
        act(&hub, Action::Cancel);
        assert_eq!(hub.learning(), None);

        let mut binding = Binding::new(CC, "master_level");
        binding.invert = true;
        act(&hub, Action::Set(binding.clone()));
        act(&hub, Action::Set(Binding::new(CC, "rotary_drive")));
        assert_eq!(hub.map().get("master_level"), Some(&binding));
        act(&hub, Action::Clear("master_level"));
        assert_eq!(hub.map().bindings().len(), 1);
        act(&hub, Action::Learn("master_level"));
        act(&hub, Action::ClearAll);
        assert!(hub.map().bindings().is_empty());
        assert_eq!(hub.learning(), None);
    }

    #[test]
    fn the_list_draws_bound_unbound_and_learning_rows() {
        let hub = LearnHub::default();
        act(&hub, Action::Set(Binding::new(CC, "master_level")));
        act(&hub, Action::Learn("organ_a_level"));
        let ctx = egui::Context::default();
        let out = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| show(ui, &hub));
        });
        let text = format!("{:?}", out.shapes);
        for wanted in [
            "CC 74, ch 1",
            "Move a control...",
            "Rotary speed",
            "Organ B drawbars",
            "Layers",
        ] {
            assert!(text.contains(wanted), "{wanted}");
        }
    }

    #[test]
    fn closing_settings_cancels_a_waiting_learn() {
        use crate::modern_ui::{render_modern_ui, ModernUiState};
        let (audio, _rx) = crate::audio::AudioHandle::new();
        audio.midi_learn().learn("master_level");
        let mut state = crate::panel::Stage4PanelState::default();
        let mut modern = ModernUiState::new(true);
        let mut library = crate::library::BackupLibraryState::new();
        let mut os_update = crate::os_update_panel::OsUpdatePanel::with_args(None, None, &[]);
        for (open, waiting) in [(true, Some("master_level")), (false, None)] {
            modern.settings_open = open;
            let ctx = egui::Context::default();
            let _ = ctx.run(Default::default(), |ctx| {
                render_modern_ui(
                    ctx,
                    &mut state,
                    &mut modern,
                    &audio,
                    &mut library,
                    &mut os_update,
                );
            });
            assert_eq!(audio.midi_learn().learning(), waiting);
        }
    }

    /// The Organ bay draws layer B from `organ_view_b`, not from the panel state.
    #[test]
    fn a_bound_organ_b_drawbar_moves_on_screen() {
        use crate::modern_ui::{render_modern_ui, ModernUiState};
        let (audio, _rx) = crate::audio::AudioHandle::new();
        let hub = audio.midi_learn();
        hub.edit(|map| {
            let _ = map.bind(Binding::new(CC, "drawbar_b_4_4"));
        });
        let event = nord_core::midi::MidiEvent::ControlChange {
            channel: 0,
            controller: 74,
            value: 127,
        };
        assert!(hub.on_midi(event, |_| {}));
        let mut state = crate::panel::Stage4PanelState::default();
        let mut modern = ModernUiState::new(true);
        let mut library = crate::library::BackupLibraryState::new();
        let mut os_update = crate::os_update_panel::OsUpdatePanel::with_args(None, None, &[]);
        let ctx = egui::Context::default();
        for _ in 0..2 {
            let _ = ctx.run(Default::default(), |ctx| {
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
        assert_eq!(modern.organ_view_b.drawbars[3], 8);
    }
}

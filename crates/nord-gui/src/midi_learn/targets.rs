//! The controls a binding can name. Ids are host parameter ids, so a saved map means the same in
//! the standalone app and the plugin.

use crate::audio::AudioCommand;
use crate::modern_ui::ModernUiState;
use crate::panel::Stage4PanelState;
use nord_core::organ::RotarySpeed;

/// One bindable control.
pub struct Target {
    /// Host parameter id.
    pub id: &'static str,
    /// Name in the list of bindings.
    pub name: &'static str,
    /// Heading it is listed under.
    pub group: &'static str,
    /// What the control's own widget would send for a normalized position.
    pub command: fn(f32) -> AudioCommand,
    /// Moves the on-screen control to match.
    pub show: fn(&mut Stage4PanelState, &mut ModernUiState, f32),
}

fn speed(position: f32) -> RotarySpeed {
    if position >= 0.5 {
        RotarySpeed::Fast
    } else {
        RotarySpeed::Slow
    }
}

macro_rules! level {
    ($id:literal, $name:literal, $command:ident, $field:ident) => {
        Target {
            id: $id,
            name: $name,
            group: "Levels",
            command: AudioCommand::$command,
            show: |state, _, v| state.$field = v,
        }
    };
}

/// A drawbar position (`0..=8`, pulled out at the top of the source).
fn stop(position: f32) -> u8 {
    (position * 8.0).round().clamp(0.0, 8.0) as u8
}

fn drawbar<const LAYER: u8, const BAR: u8>(position: f32) -> AudioCommand {
    AudioCommand::SetDrawbar {
        layer: LAYER,
        bar: BAR,
        value: stop(position),
    }
}

fn show_drawbar<const LAYER: u8, const BAR: u8>(
    state: &mut Stage4PanelState,
    modern: &mut ModernUiState,
    position: f32,
) {
    let (bar, value) = (usize::from(BAR), stop(position));
    // The physical position follows in both modes, as the engine's does: Live must not show, and
    // write back, a stale one. The preset keeps its own in Drawbar Live.
    state.organ_ui.live_bars[bar] = value;
    if state.organ_ui.drawbar_live {
        return;
    }
    if LAYER == 0 {
        state.organ_drawbars[bar] = value;
    } else {
        // The bay draws layer B from the Modern UI's own view of it.
        modern.organ_view_b.drawbars[bar] = value;
        state.organ_ui.drawbars_b[bar] = value;
    }
}

macro_rules! bar {
    ($id:literal, $name:literal, $group:literal, $layer:literal, $bar:literal) => {
        Target {
            id: $id,
            name: $name,
            group: $group,
            command: drawbar::<$layer, $bar>,
            show: show_drawbar::<$layer, $bar>,
        }
    };
}

macro_rules! switch {
    ($id:literal, $name:literal, $layer:literal, $field:ident) => {
        Target {
            id: $id,
            name: $name,
            group: "Layers",
            command: |v| AudioCommand::SetLayerActive($layer, v >= 0.5),
            show: |state, _, v| state.$field = v >= 0.5,
        }
    };
}

/// Every bindable control. The index is the number the compiled table carries.
pub const TARGETS: &[Target] = &[
    level!(
        "master_level",
        "Master level",
        SetMasterVolume,
        master_volume
    ),
    level!(
        "organ_a_level",
        "Organ A level",
        SetOrganLevel,
        organ_a_level
    ),
    level!(
        "organ_b_level",
        "Organ B level",
        SetOrganBLevel,
        organ_b_level
    ),
    level!(
        "piano_a_level",
        "Piano A level",
        SetPianoLevel,
        piano_a_level
    ),
    level!(
        "piano_b_level",
        "Piano B level",
        SetPianoBLevel,
        piano_b_level
    ),
    level!(
        "synth_a_level",
        "Synth A level",
        SetSynthLevel,
        synth_a_level
    ),
    level!(
        "synth_b_level",
        "Synth B level",
        SetSynthBLevel,
        synth_b_level
    ),
    level!(
        "synth_c_level",
        "Synth C level",
        SetSynthCLevel,
        synth_c_level
    ),
    Target {
        id: "rotary_drive",
        name: "Rotary drive",
        group: "Rotary",
        command: AudioCommand::SetRotaryDrive,
        show: |state, _, v| state.rotary_drive = v,
    },
    Target {
        id: "rotary_speed_fast",
        name: "Rotary speed",
        group: "Rotary",
        command: |v| AudioCommand::SetRotarySpeed(speed(v)),
        show: |state, _, v| state.rotary_speed = speed(v),
    },
    bar!("drawbar_1_16", "Organ A 16'", "Organ A drawbars", 0, 0),
    bar!(
        "drawbar_2_5_1_3",
        "Organ A 5 1/3'",
        "Organ A drawbars",
        0,
        1
    ),
    bar!("drawbar_3_8", "Organ A 8'", "Organ A drawbars", 0, 2),
    bar!("drawbar_4_4", "Organ A 4'", "Organ A drawbars", 0, 3),
    bar!(
        "drawbar_5_2_2_3",
        "Organ A 2 2/3'",
        "Organ A drawbars",
        0,
        4
    ),
    bar!("drawbar_6_2", "Organ A 2'", "Organ A drawbars", 0, 5),
    bar!(
        "drawbar_7_1_3_5",
        "Organ A 1 3/5'",
        "Organ A drawbars",
        0,
        6
    ),
    bar!(
        "drawbar_8_1_1_3",
        "Organ A 1 1/3'",
        "Organ A drawbars",
        0,
        7
    ),
    bar!("drawbar_9_1", "Organ A 1'", "Organ A drawbars", 0, 8),
    bar!("drawbar_b_1_16", "Organ B 16'", "Organ B drawbars", 1, 0),
    bar!(
        "drawbar_b_2_5_1_3",
        "Organ B 5 1/3'",
        "Organ B drawbars",
        1,
        1
    ),
    bar!("drawbar_b_3_8", "Organ B 8'", "Organ B drawbars", 1, 2),
    bar!("drawbar_b_4_4", "Organ B 4'", "Organ B drawbars", 1, 3),
    bar!(
        "drawbar_b_5_2_2_3",
        "Organ B 2 2/3'",
        "Organ B drawbars",
        1,
        4
    ),
    bar!("drawbar_b_6_2", "Organ B 2'", "Organ B drawbars", 1, 5),
    bar!(
        "drawbar_b_7_1_3_5",
        "Organ B 1 3/5'",
        "Organ B drawbars",
        1,
        6
    ),
    bar!(
        "drawbar_b_8_1_1_3",
        "Organ B 1 1/3'",
        "Organ B drawbars",
        1,
        7
    ),
    bar!("drawbar_b_9_1", "Organ B 1'", "Organ B drawbars", 1, 8),
    switch!("organ_a_enabled", "Organ A on", 0, organ_a_active),
    switch!("organ_b_enabled", "Organ B on", 1, organ_b_active),
    switch!("piano_a_enabled", "Piano A on", 2, piano_a_active),
    switch!("piano_b_enabled", "Piano B on", 3, piano_b_active),
    switch!("synth_a_enabled", "Synth A on", 4, synth_a_active),
    switch!("synth_b_enabled", "Synth B on", 5, synth_b_active),
    switch!("synth_c_enabled", "Synth C on", 6, synth_c_active),
];

/// The number of control `id`.
pub fn resolve(id: &str) -> Option<u16> {
    let index = TARGETS.iter().position(|t| t.id == id)?;
    u16::try_from(index).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_resolve_to_their_own_index() {
        for (i, target) in TARGETS.iter().enumerate() {
            assert_eq!(resolve(target.id), Some(i as u16), "{}", target.id);
        }
        assert_eq!(resolve("nothing"), None);
    }

    #[test]
    fn drawbars_and_layer_switches_send_their_own_control() {
        let at = |id: &str| &TARGETS[usize::from(resolve(id).unwrap())];
        assert!(matches!(
            (at("drawbar_b_8_1_1_3").command)(0.5),
            AudioCommand::SetDrawbar {
                layer: 1,
                bar: 7,
                value: 4
            }
        ));
        assert!(matches!(
            (at("synth_c_enabled").command)(1.0),
            AudioCommand::SetLayerActive(6, true)
        ));
        let mut state = Stage4PanelState::default();
        let mut modern = ModernUiState::new(true);
        (at("drawbar_3_8").show)(&mut state, &mut modern, 1.0);
        (at("drawbar_b_3_8").show)(&mut state, &mut modern, 0.0);
        (at("organ_b_enabled").show)(&mut state, &mut modern, 1.0);
        assert_eq!(
            (state.organ_drawbars[2], modern.organ_view_b.drawbars[2]),
            (8, 0)
        );
        assert!(state.organ_b_active);
        state.organ_ui.drawbar_live = true;
        (at("drawbar_3_8").show)(&mut state, &mut modern, 0.0);
        assert_eq!(
            (state.organ_drawbars[2], state.organ_ui.live_bars[2]),
            (8, 0)
        );
    }

    #[test]
    fn the_shown_control_matches_the_command_sent() {
        let mut state = Stage4PanelState::default();
        let mut modern = ModernUiState::new(true);
        for target in TARGETS {
            (target.show)(&mut state, &mut modern, 1.0);
        }
        assert_eq!(state.synth_c_level, 1.0);
        assert_eq!(state.rotary_speed, RotarySpeed::Fast);
        assert!(matches!(
            (TARGETS[0].command)(0.25),
            AudioCommand::SetMasterVolume(v) if v == 0.25
        ));
    }
}

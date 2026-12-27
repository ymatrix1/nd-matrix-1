//! The controls a binding can name. Ids are host parameter ids, so a saved map means the same in
//! the standalone app and the plugin.

use crate::audio::AudioCommand;
use crate::panel::Stage4PanelState;
use nord_core::organ::RotarySpeed;

/// One bindable control.
pub struct Target {
    /// Host parameter id.
    pub id: &'static str,
    /// Name in the list of bindings.
    pub name: &'static str,
    /// What the control's own widget would send for a normalized position.
    pub command: fn(f32) -> AudioCommand,
    /// Moves the on-screen control to match.
    pub show: fn(&mut Stage4PanelState, f32),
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
            command: AudioCommand::$command,
            show: |state, v| state.$field = v,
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
    level!("rotary_drive", "Rotary drive", SetRotaryDrive, rotary_drive),
    Target {
        id: "rotary_speed_fast",
        name: "Rotary speed",
        command: |v| AudioCommand::SetRotarySpeed(speed(v)),
        show: |state, v| state.rotary_speed = speed(v),
    },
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
    fn the_shown_control_matches_the_command_sent() {
        let mut state = Stage4PanelState::default();
        for target in TARGETS {
            (target.show)(&mut state, 1.0);
        }
        assert_eq!(state.synth_c_level, 1.0);
        assert_eq!(state.rotary_speed, RotarySpeed::Fast);
        assert!(matches!(
            (TARGETS[0].command)(0.25),
            AudioCommand::SetMasterVolume(v) if v == 0.25
        ));
    }
}

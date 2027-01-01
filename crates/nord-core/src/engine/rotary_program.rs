//! Opt-in (`--leslie-program-fields on`): the rotary of a loaded program starts as the program
//! stores it (speed and stop mode from the bits the firmware reads, mic distance, stop preset).
//! Without it only the obsolete speed field is loaded
//! (`docs/research/leslie-program-fields.md`).

use super::Stage4Engine;
use crate::cbin::organ_preset::OrganPresetDecoded;
use crate::organ::{OrganLayer, RotarySpeed, STOP_ANGLE_COUNT};

/// The rotary state the switch moves between.
#[derive(Debug, Clone, Copy, PartialEq)]
struct State {
    speed: RotarySpeed,
    stop_mode: bool,
    close_mic: bool,
    stop_angle: u8,
}

/// The switch and the stored fields of the loaded program.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct RotaryProgram {
    on: bool,
    /// `(state without the switch, state with it)`.
    loaded: Option<(State, State)>,
}

/// The two states of `org`. A preset above the six positions (7 is the menu's `All`, not
/// modelled) reads as `Free`.
fn states(org: &OrganPresetDecoded) -> (State, State) {
    let off = State {
        speed: org.rotary_speed,
        stop_mode: false,
        close_mic: false,
        stop_angle: 0,
    };
    let (speed, stop_mode) = org.firmware_rotary();
    let preset = org.rotary_stop_preset;
    let on = State {
        speed,
        stop_mode,
        close_mic: org.rotary_mic_distance,
        stop_angle: if preset <= STOP_ANGLE_COUNT {
            preset
        } else {
            0
        },
    };
    (off, on)
}

/// Moves each field of `organ` that still holds the `from` value to the `to` value.
fn retarget(organ: &mut OrganLayer, from: State, to: State) {
    if organ.rotary_speed == from.speed {
        organ.rotary_speed = to.speed;
    }
    if organ.rotary_stop_mode == from.stop_mode {
        organ.rotary_stop_mode = to.stop_mode;
    }
    if organ.rotary_close_mic == from.close_mic {
        organ.rotary_close_mic = to.close_mic;
    }
    if organ.rotary_stop_angle == from.stop_angle {
        organ.rotary_stop_angle = to.stop_angle;
    }
}

impl RotaryProgram {
    /// The switch.
    pub(super) fn on(&self) -> bool {
        self.on
    }
}

impl Stage4Engine {
    /// Switches the program's rotary fields, for the loaded program and every later one. A field
    /// changed after the load keeps its value.
    pub fn set_rotary_program_fields(&mut self, on: bool) {
        if self.rotary_program.on == on {
            return;
        }
        self.rotary_program.on = on;
        let Some((stored, firmware)) = self.rotary_program.loaded else {
            return;
        };
        let (from, to) = if on {
            (stored, firmware)
        } else {
            (firmware, stored)
        };
        for organ in [&mut self.organ_a, &mut self.organ_b] {
            retarget(organ, from, to);
        }
    }

    /// Records the fields of `org` and, with the switch on, applies them over what the program
    /// load just wrote.
    pub(super) fn load_rotary_program(&mut self, org: &OrganPresetDecoded) {
        let loaded = states(org);
        self.rotary_program.loaded = Some(loaded);
        if !self.rotary_program.on {
            return;
        }
        let to = loaded.1;
        for organ in [&mut self.organ_a, &mut self.organ_b] {
            organ.rotary_speed = to.speed;
            organ.rotary_stop_mode = to.stop_mode;
            organ.rotary_close_mic = to.close_mic;
            organ.rotary_stop_angle = to.stop_angle;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[allow(clippy::field_reassign_with_default)] // the payload field is private
    fn program() -> OrganPresetDecoded {
        let mut p = OrganPresetDecoded::default();
        p.rotary_speed = RotarySpeed::Fast;
        p.rotary_stop_mode = true;
        p.rotary_mic_distance = true;
        p.rotary_stop_preset = 5;
        p
    }

    fn rotary(e: &Stage4Engine) -> [State; 2] {
        [&e.organ_a, &e.organ_b].map(|o| State {
            speed: o.rotary_speed,
            stop_mode: o.rotary_stop_mode,
            close_mic: o.rotary_close_mic,
            stop_angle: o.rotary_stop_angle,
        })
    }

    #[test]
    fn a_load_takes_only_the_obsolete_speed_unless_the_switch_is_on() {
        let (off, on) = states(&program());
        let mut e = Stage4Engine::new(48_000.0);
        e.apply_organ_section(&program());
        assert_eq!(rotary(&e), [off; 2]);
        e.set_rotary_program_fields(true);
        assert_eq!(rotary(&e), [on; 2]);
        e.apply_organ_section(&program());
        assert_eq!(rotary(&e), [on; 2]);
        e.set_rotary_program_fields(false);
        assert_eq!(rotary(&e), [off; 2]);
        assert_eq!(
            on,
            State {
                speed: RotarySpeed::Slow,
                stop_mode: true,
                close_mic: true,
                stop_angle: 5
            }
        );
    }

    #[test]
    fn a_field_changed_after_the_load_survives_the_switch() {
        let mut e = Stage4Engine::new(48_000.0);
        e.apply_organ_section(&program());
        e.organ_a.rotary_speed = RotarySpeed::Stop;
        e.set_rotary_program_fields(true);
        assert_eq!(e.organ_a.rotary_speed, RotarySpeed::Stop);
        assert!(e.organ_a.rotary_stop_mode);
    }

    #[test]
    fn the_all_preset_reads_as_free() {
        let mut org = program();
        org.rotary_stop_preset = 7;
        assert_eq!(states(&org).1.stop_angle, 0);
    }

    /// Loads `base`, sets the speed as the panel does, stores, and returns what was saved as
    /// `(obsolete speed, stop mode bit, fast bit)`.
    fn stored(
        base: (RotarySpeed, bool, bool),
        switch: bool,
        edit: Option<RotarySpeed>,
    ) -> (RotarySpeed, bool, bool) {
        let mut prog = crate::cbin::ProgramDecoded::default();
        prog.organ.rotary_speed = base.0;
        prog.organ.rotary_stop_mode = base.1;
        prog.organ.rotary_fast = base.2;
        let mut e = Stage4Engine::new(48_000.0);
        e.set_rotary_program_fields(switch);
        e.apply_program(&prog);
        if let Some(speed) = edit {
            for o in [&mut e.organ_a, &mut e.organ_b] {
                o.rotary_speed = speed;
                o.rotary_stop_mode = false;
            }
        }
        let out = e.export_program(&prog).organ;
        (out.rotary_speed, out.rotary_stop_mode, out.rotary_fast)
    }

    #[test]
    fn a_store_keeps_an_unedited_speed_and_writes_an_edited_one() {
        use RotarySpeed::{Fast, Slow, Stop};
        // the two readings disagree (factory `Momentum Whl`)
        let odd = (Fast, false, false);
        for switch in [false, true] {
            assert_eq!(stored(odd, switch, None), odd, "switch {switch}");
        }
        // the switch off loaded Fast: choosing Slow, which the bits already say, is saved
        assert_eq!(stored(odd, false, Some(Slow)), (Slow, false, false));
        // the switch on loaded Slow: choosing Fast sets the bit the firmware reads
        assert_eq!(stored(odd, true, Some(Fast)), (Fast, false, true));
        let slow = (Slow, false, false);
        assert_eq!(stored(slow, false, Some(Fast)), (Fast, false, true));
        assert_eq!(stored(slow, false, Some(Stop)), (Stop, true, false));
        let stopped = (Stop, true, false);
        assert_eq!(stored(stopped, false, None), stopped);
        assert_eq!(stored(stopped, false, Some(Slow)), slow);
    }
}

//! The rotary speed and stop mode of an organ block as the firmware recalls them
//! (`docs/research/leslie-program-fields.md`).
//!
//! VERIFIED: the ARM takes the speed from the stop mode bit and the fast bit and ignores the
//! obsolete speed field `rotary_speed` (`tools/arm_leslie_fields.py`).

use super::organ_preset::OrganPresetDecoded;
use crate::organ::RotarySpeed;

impl OrganPresetDecoded {
    /// `(speed, stop mode)` as the engine takes them: stop mode brakes the rotors unless the
    /// speed is fast.
    pub fn firmware_rotary(&self) -> (RotarySpeed, bool) {
        let speed = if self.rotary_fast {
            RotarySpeed::Fast
        } else {
            RotarySpeed::Slow
        };
        (speed, self.rotary_stop_mode && !self.rotary_fast)
    }

    /// Stores the engine's rotary state in the obsolete field and in the firmware's two bits.
    /// A state equal to the reading that was loaded (`from_firmware`: [`Self::firmware_rotary`],
    /// else the obsolete speed) is unedited and leaves the block untouched.
    pub fn set_rotary(&mut self, speed: RotarySpeed, stop_mode: bool, from_firmware: bool) {
        let loaded = if from_firmware {
            self.firmware_rotary()
        } else {
            (self.rotary_speed, false)
        };
        if (speed, stop_mode) == loaded {
            return;
        }
        let fast = speed == RotarySpeed::Fast;
        if !fast {
            self.rotary_stop_mode = stop_mode || speed == RotarySpeed::Stop;
        }
        self.rotary_fast = fast;
        self.rotary_speed = if !fast && self.rotary_stop_mode {
            RotarySpeed::Stop
        } else {
            speed
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[allow(clippy::field_reassign_with_default)] // the payload field is private
    fn block(speed: RotarySpeed, stop: bool, fast: bool) -> OrganPresetDecoded {
        let mut p = OrganPresetDecoded::default();
        p.rotary_speed = speed;
        p.rotary_stop_mode = stop;
        p.rotary_fast = fast;
        p
    }

    #[test]
    fn the_firmware_reading_takes_stop_mode_and_fast_not_the_obsolete_speed() {
        let read = |stop, fast| block(RotarySpeed::Fast, stop, fast).firmware_rotary();
        assert_eq!(read(false, false), (RotarySpeed::Slow, false));
        assert_eq!(read(false, true), (RotarySpeed::Fast, false));
        assert_eq!(read(true, false), (RotarySpeed::Slow, true));
        assert_eq!(read(true, true), (RotarySpeed::Fast, false));
    }

    #[test]
    fn storing_the_loaded_reading_keeps_every_field() {
        // the two readings disagree (factory `Momentum Whl`)
        let base = block(RotarySpeed::Fast, false, false);
        for (speed, from_firmware) in [(RotarySpeed::Fast, false), (RotarySpeed::Slow, true)] {
            let mut p = base.clone();
            p.set_rotary(speed, false, from_firmware);
            assert_eq!(p, base);
        }
    }

    #[test]
    fn storing_the_other_reading_is_an_edit() {
        let mut p = block(RotarySpeed::Fast, false, false);
        p.set_rotary(RotarySpeed::Slow, false, false);
        assert_eq!(p.rotary_speed, RotarySpeed::Slow);
        let mut p = block(RotarySpeed::Fast, false, false);
        p.set_rotary(RotarySpeed::Fast, false, true);
        assert!(p.rotary_fast);
    }

    #[test]
    fn storing_a_changed_speed_sets_the_bits_the_firmware_reads() {
        let mut p = block(RotarySpeed::Slow, false, false);
        p.set_rotary(RotarySpeed::Fast, false, false);
        assert_eq!(p.firmware_rotary(), (RotarySpeed::Fast, false));
        assert_eq!(p.rotary_speed, RotarySpeed::Fast);
        p.set_rotary(RotarySpeed::Stop, false, false);
        assert_eq!(p.firmware_rotary(), (RotarySpeed::Slow, true));
        assert_eq!(p.rotary_speed, RotarySpeed::Stop);
        p.set_rotary(RotarySpeed::Slow, false, false);
        assert_eq!(p.firmware_rotary(), (RotarySpeed::Slow, false));
        assert_eq!(p.rotary_speed, RotarySpeed::Slow);
    }

    #[test]
    fn fast_keeps_the_stored_stop_mode() {
        let mut p = block(RotarySpeed::Stop, true, false);
        p.set_rotary(RotarySpeed::Fast, false, false);
        assert!(p.rotary_stop_mode && p.rotary_fast);
    }
}

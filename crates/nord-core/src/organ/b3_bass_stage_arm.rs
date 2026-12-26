//! The B3 stage's key events through the ARM's own key routines ([`B3Alloc`],
//! `--b3-voice-alloc on`) instead of the captured voice records and replayed window words.
//!
//! Spec: `docs/specs/organ-engine.md` section 3.1.9.

use super::B3BassStage;

impl B3BassStage {
    /// Chooses the ARM's key routines (B3 stage only) instead of the captured voice records.
    /// A change releases the held keys.
    pub(in crate::organ) fn set_arm_keys(&mut self, on: bool) {
        let on = on && self.key_alloc.is_some();
        if on != self.arm_keys {
            self.release_all();
            self.arm_keys = on;
        }
    }

    /// Whether key events go through the ARM's key routines.
    pub(in crate::organ) fn arm_keys(&self) -> bool {
        self.arm_keys
    }

    /// Drawbars and percussion of the key routines.
    pub(super) fn arm_registration(&mut self, drawbars: &[u8; 9], third: bool) {
        let (machine, percussion) = (&mut self.machine, self.percussion.0);
        if let Some(a) = self.key_alloc.as_mut() {
            a.set_registration(drawbars, percussion, third, &mut |at, v| machine.wr(at, v));
        }
    }

    pub(super) fn arm_key_on(&mut self, note: usize, key: i32, now: u64) {
        let machine = &mut self.machine;
        if let Some(a) = self.key_alloc.as_mut() {
            a.key_on(key as usize, now, &mut |at, v| machine.wr(at, v));
            self.keys[note] = key as i16;
            self.cooldown = u32::MAX;
        }
    }

    /// Key-up of `key`, already taken out of the held notes.
    pub(super) fn arm_key_off(&mut self, key: i16, now: u64) {
        // two notes can reach one key (an octave shift): it is up with the last of them
        if self.keys.contains(&key) {
            return;
        }
        let machine = &mut self.machine;
        if let Some(a) = self.key_alloc.as_mut() {
            a.key_off(key as usize, now, &mut |at, v| machine.wr(at, v));
        }
    }

    /// Frees the voices of a stage that stops.
    pub(super) fn arm_silence(&mut self) {
        if !self.arm_keys {
            return;
        }
        let machine = &mut self.machine;
        if let Some(a) = self.key_alloc.as_mut() {
            a.silence(&mut |at, v| machine.wr(at, v));
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::organ::b3_bass_fw::synthetic_image;
    use crate::organ::OrganLayer;

    /// The switch reaches a stage built later, and a key through the ARM's routines writes its
    /// voice words instead of a captured record; switching back releases the key.
    #[test]
    fn the_voice_alloc_choice_reaches_the_stage_and_drives_its_keys() {
        let mut o = OrganLayer::new(48_000.0);
        assert!(!o.b3_voice_alloc_on());
        o.set_b3_voice_alloc(true);
        o.set_b3_processor_with(true, Some(&synthetic_image()));
        let stage = o.b3_fw.as_mut().unwrap();
        assert!(stage.arm_keys());
        stage.note_on(60, 60);
        // the first voice of the pool is on the drawbar bus
        assert_eq!(stage.machine().rd(0x9_54E6 + 8), 0xB_45AE);
        stage.note_off(60);
        stage.set_arm_keys(false);
        assert!(!stage.arm_keys());
        let bus = stage.machine().rd(0x9_54E6 + 8);
        assert_eq!(bus, 0xB_33C2, "the voice is idle");
        let mut new = OrganLayer::new(48_000.0);
        new.swap_engine_owned(&mut o);
        assert!(new.b3_voice_alloc_on(), "the choice stays with the engine");
    }
}

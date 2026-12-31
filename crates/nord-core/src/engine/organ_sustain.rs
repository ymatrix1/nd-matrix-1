//! Organ SUSTPED from the program: layer A and B follow the stored bits
//! (`docs/research/organ-sustped.md`, D2026), and the hold itself is the pedal code of
//! `pedals.rs` / `sustain_hold.rs`.
//!
//! VERIFIED: organ bits `160` / `408` reach `Edt_Org_kSustainEnable` (`0x164`) of layer A / B
//! through a program recall, and a layer holds its keys on the pedal exactly with its bit set
//! (`tools/arm_organ_sustped.py` on the ARM, `tools/lle_organ_sustped.py` on the LLE).

use super::*;

const ORGANS: [LayerId; 2] = [LayerId::OrganA, LayerId::OrganB];

impl Stage4Engine {
    /// Switches the organ layers between the loaded program's SUSTPED bits and released
    /// (`--legacy-organ-sustain-pedal`). Without a program the firmware default (off) applies.
    /// Applying the option the engine already has touches nothing: the options are applied again
    /// on any firmware switch change, and SUSTPED may have been set on the panel since.
    pub(crate) fn set_organ_sustain_program(&mut self, on: bool) {
        if self.organ_sustain_program == on {
            return;
        }
        self.organ_sustain_program = on;
        let routing = self.program_routing();
        let flags = if on && routing.loaded {
            routing.organ_sustain
        } else {
            [false; 2]
        };
        self.pedals.sustped[..2].copy_from_slice(&flags);
        self.release_unsustained_organ_notes();
    }

    /// Applies the bits of the program that just loaded.
    pub(super) fn load_organ_sustain(&mut self) {
        if self.organ_sustain_program {
            let flags = self.program_routing().organ_sustain;
            self.pedals.sustped[..2].copy_from_slice(&flags);
            self.release_unsustained_organ_notes();
        }
    }

    /// Exchanges the organ SUSTPED switches with a stored program state. Moves only.
    pub(super) fn swap_organ_sustain(&mut self, stored: &mut [bool; 2]) {
        if self.organ_sustain_program {
            for (live, stored) in self.pedals.sustped[..2].iter_mut().zip(stored) {
                std::mem::swap(live, stored);
            }
            self.release_unsustained_organ_notes();
        }
    }

    fn release_unsustained_organ_notes(&mut self) {
        for layer in ORGANS {
            self.drop_sostenuto_without_sustped(layer);
            if !self.sustain_holds(layer) {
                self.release_held(layer);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cbin::{CbinFile, ProgramDecoded};

    fn program(a: bool, b: bool) -> ProgramDecoded {
        let mut p = ProgramDecoded::default();
        p.organ.sustain_enable_a = a;
        p.organ.sustain_enable_b = b;
        p
    }

    fn loaded(p: &ProgramDecoded) -> Stage4Engine {
        let mut e = Stage4Engine::new(48_000.0);
        e.apply_program(p);
        e
    }

    fn sustped(e: &Stage4Engine) -> [bool; 2] {
        [e.pedals.sustped[0], e.pedals.sustped[1]]
    }

    #[test]
    fn a_load_takes_each_layer_bit_and_the_opt_out_releases_both() {
        for bits in [[false, false], [true, false], [false, true], [true, true]] {
            let p = program(bits[0], bits[1]);
            let mut e = loaded(&p);
            assert_eq!(sustped(&e), bits);
            e.set_organ_sustain_program(false);
            assert_eq!(sustped(&e), [false; 2]);
            e.apply_program(&p);
            assert_eq!(sustped(&e), [false; 2], "the load keeps the opt-out");
            e.set_organ_sustain_program(true);
            assert_eq!(sustped(&e), bits);
        }
    }

    #[test]
    fn the_pedal_holds_an_organ_key_exactly_with_its_bit() {
        for bit in [false, true] {
            let mut e = loaded(&program(bit, false));
            e.set_sustain_pedal(PedalSource::Global, 127);
            assert_eq!(e.holds_release(LayerId::OrganA, 60), bit);
            assert!(!e.holds_release(LayerId::OrganB, 60));
        }
    }

    #[test]
    fn a_store_keeps_the_stored_bits_and_writes_an_edited_one() {
        for switch in [true, false] {
            let p = program(true, false);
            let mut e = Stage4Engine::new(48_000.0);
            e.set_organ_sustain_program(switch);
            e.apply_program(&p);
            let out = e.export_program(&p).organ;
            assert!(out.sustain_enable_a && !out.sustain_enable_b, "{switch}");
            e.pedals.sustped[1] = true;
            let out = e.export_program(&p).organ;
            assert!(out.sustain_enable_a && out.sustain_enable_b, "{switch}");
        }
    }

    #[test]
    fn a_live_slot_keeps_its_own_organ_switches() {
        let mut e = loaded(&program(true, false));
        let mut stored = e.capture_state();
        e.apply_program(&program(false, true));
        e.apply_state(std::mem::replace(&mut stored, e.capture_state()));
        assert_eq!(sustped(&e), [true, false]);
        e.apply_state(stored);
        assert_eq!(sustped(&e), [false, true]);
    }

    #[test]
    fn the_bits_survive_the_file_round_trip() {
        let p = program(false, true);
        let file = p.to_cbin_file(0, 0).unwrap();
        let back = ProgramDecoded::from_cbin_file(&CbinFile::parse(&file.to_bytes()).unwrap());
        assert_eq!(sustped(&loaded(&back.unwrap())), [false, true]);
    }

    #[test]
    fn the_option_parses_applies_and_is_part_of_legacy_all() {
        use crate::render_opts::FirmwareOptions;
        assert!(!FirmwareOptions::default().legacy_organ_sustain_pedal);
        assert!(FirmwareOptions::legacy_all().legacy_organ_sustain_pedal);
        let args = ["--legacy-organ-sustain-pedal".to_string()];
        let off = FirmwareOptions::from_args(&args).unwrap();
        assert!(off.summary().contains("legacy-organ-sustain-pedal"));
        let mut e = loaded(&program(true, true));
        off.apply_to(&mut e);
        assert_eq!(sustped(&e), [false; 2]);
        FirmwareOptions::default().apply_exact(&mut e);
        assert_eq!(sustped(&e), [true; 2]);
    }

    #[test]
    fn reapplying_the_options_keeps_a_panel_edit() {
        use crate::render_opts::FirmwareOptions;
        let off = ["--legacy-organ-sustain-pedal".to_string()];
        let off = FirmwareOptions::from_args(&off).unwrap();
        for options in [FirmwareOptions::default(), off] {
            for loaded_program in [false, true] {
                let mut e = Stage4Engine::new(48_000.0);
                options.apply_exact(&mut e);
                if loaded_program {
                    e.apply_program(&program(false, false));
                }
                e.pedals.sustped[1] = true;
                options.apply_exact(&mut e);
                options.apply_to(&mut e);
                assert_eq!(sustped(&e), [false, true], "program {loaded_program}");
            }
        }
    }
}

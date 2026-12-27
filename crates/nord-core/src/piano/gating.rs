//! Piano features the manual switches off for some piano types (opt-in
//! `PianoLayer::type_gating`, `--piano-type-gating`).
//!
//! EMPIRICAL (Nord Stage 4 manual p.25-26, not checked on hardware or firmware):
//! * String Res is off for `Sml` pianos and for the Electric type;
//! * Soft Release does not apply to the Clav type (Clavinet and Harpsichord).
//!
//! Type and size come from the `.npno` header (`category.rs`, `label.rs`). A sound without them
//! (synthetic, SFZ) is not gated. The stored program settings are never changed, only what sounds.
//! Not gated here: Dyn Comp and Soft Release by the sound's own data, which are the opt-ins of
//! `fw_laws.rs` (D1293).

use super::label::PianoSize;
use super::{PianoCategory, PianoLayer};

impl PianoLayer {
    /// `(category, size)` of the loaded sound while gating is on.
    fn gating_facts(&self) -> (Option<PianoCategory>, Option<PianoSize>) {
        match (&self.sound, self.type_gating) {
            (Some(sound), true) => (sound.category, sound.size),
            _ => (None, None),
        }
    }

    /// `string_resonance_enabled` as it sounds on the loaded piano.
    pub(super) fn effective_string_res(&self) -> bool {
        let (category, size) = self.gating_facts();
        self.string_resonance_enabled
            && category != Some(PianoCategory::Electric)
            && size != Some(PianoSize::Small)
    }

    /// Whether the extra voice may take the damper-down stroke: always, unless
    /// `firmware_string_res` lets the layer's String Res decide, or `firmware_half_pedal` finds
    /// the pedal half down at the strike.
    ///
    /// VERIFIED (ARM run, `docs/research/piano-half-pedal.md` s2): with CC64 = 64 before the
    /// note-on the extra voice is the second normal stroke, and the key-up starts from it. Check:
    /// `tools/arm_piano_keyup.py --scenario half --soft-release --velocity 90 --skip-spin`
    /// (Velvet Grand, key-up `F15` 0.517632).
    pub(super) fn extra_voice_string_res(&self) -> bool {
        if self.firmware_half_pedal && self.damper_half {
            return false;
        }
        !self.firmware_string_res || self.effective_string_res()
    }

    /// Keeps the String Res state `note` is struck with: the key-up starts from the voice the
    /// strike built, whatever the switch says at release.
    pub(super) fn remember_strike_string_res(&mut self, note: u8) {
        let bit = 1u128 << note.min(127);
        if self.extra_voice_string_res() {
            self.struck_without_string_res &= !bit;
        } else {
            self.struck_without_string_res |= bit;
        }
    }

    /// [`Self::extra_voice_string_res`] as it was at the last strike of `note`.
    pub(super) fn struck_string_res(&self, note: u8) -> bool {
        self.struck_without_string_res & (1u128 << note.min(127)) == 0
    }

    /// Whether the 12 modal resonators run. `firmware_string_res` silences them: the
    /// firmware's String Res picks a recorded stroke instead.
    pub(super) fn modal_resonance_active(&self) -> bool {
        !self.firmware_string_res
            && !self.resonance_voices_active()
            && self.effective_string_res()
            && self.sound_takes_string_res()
    }

    /// `false` only under `firmware_string_res_gate` for a sound whose file byte `0x54B` is 0
    /// (`npno_level/fw_facts.rs`, D1373). The extra voice's stroke does not depend on the byte.
    fn sound_takes_string_res(&self) -> bool {
        !self.firmware_string_res_gate
            || self
                .sound
                .as_ref()
                .and_then(|s| s.firmware_level.as_ref())
                .is_none_or(|m| m.has_string_res())
    }

    /// `soft_release` as it sounds on the loaded piano.
    pub(super) fn effective_soft_release(&self) -> bool {
        // Under `firmware_soft_release` a sound without the data, or with a shaped release, keeps
        // its normal release time (`fw_laws.rs`).
        let data_allows = !self.firmware_soft_release
            || self
                .sound
                .as_ref()
                .and_then(|s| s.firmware_level.as_ref())
                .is_none_or(|m| m.has_soft_release() && !m.release_is_shaped());
        self.soft_release && self.gating_facts().0 != Some(PianoCategory::Clav) && data_allows
    }
}

#[cfg(test)]
mod tests {
    use super::super::NpnoSound;
    use super::*;
    use std::sync::Arc;

    fn layer(category: Option<PianoCategory>, size: Option<PianoSize>, on: bool) -> PianoLayer {
        let mut sound = NpnoSound::new_synthetic("g", 60, &[0.2; 48_000], 48_000.0);
        sound.category = category;
        sound.size = size;
        let mut piano = PianoLayer::new(48_000.0);
        piano.set_sound(Some(Arc::new(sound)));
        piano.type_gating = on;
        piano.soft_release = true;
        piano
    }

    #[test]
    fn firmware_string_res_moves_the_switch_to_the_extra_voice() {
        let mut p = layer(None, None, true);
        assert!(p.extra_voice_string_res() && p.modal_resonance_active());
        p.string_resonance_enabled = false;
        assert!(
            p.extra_voice_string_res(),
            "default: the stroke ignores String Res"
        );
        p.firmware_string_res = true;
        assert!(!p.extra_voice_string_res() && !p.modal_resonance_active());
        p.string_resonance_enabled = true;
        assert!(p.extra_voice_string_res() && !p.modal_resonance_active());
    }

    /// The program counts of `docs/research/piano-dyncomp-soft-release.md` s4. Returns early
    /// without the factory bank (D20).
    #[test]
    fn factory_program_census_of_the_string_res_gate() {
        let path = std::env::var_os("NS4_FACTORY_BACKUP")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| {
                std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../../.reference/Nord Stage 4 Factory Restore RevK v1.66.ns4b")
            });
        if !path.is_file() {
            nord_testskip::skip("factory bank not found (.reference/ or NS4_FACTORY_BACKUP)");
            return;
        }
        let archive = crate::cbin::Ns4BackupArchive::open(&path).unwrap();
        let mut file = std::fs::File::open(&path).unwrap();
        let names: Vec<String> = archive.entries().iter().map(|e| e.name.clone()).collect();
        let mut silent = std::collections::BTreeSet::new();
        for name in names.iter().filter(|n| n.ends_with(".npno")) {
            let bytes = archive.read_entry(&mut file, name).unwrap();
            let model = super::super::npno_level::NpnoLevel::parse(&bytes).unwrap();
            if !model.has_string_res() {
                silent.insert(name.clone());
            }
        }
        let (mut layers, mut programs) = (0, 0);
        for name in names.iter().filter(|n| n.ends_with(".ns4p")) {
            let bytes = archive.read_entry(&mut file, name).unwrap();
            let prog = crate::cbin::CbinFile::parse(&bytes)
                .unwrap()
                .decode_program()
                .unwrap();
            let refs = archive.resolve_program_sounds(&prog);
            let mask = prog.global.scene_1_mask | prog.global.scene_2_mask;
            let hits = [
                (&prog.piano.layer_a, &refs.piano_a, 2u8),
                (&prog.piano.layer_b, &refs.piano_b, 3),
            ]
            .into_iter()
            .filter(|(layer, sound, bit)| {
                (layer.enabled || mask & (1 << bit) != 0)
                    && layer.string_res
                    && sound.as_ref().is_some_and(|s| silent.contains(s.as_str()))
            })
            .count();
            layers += hits;
            programs += usize::from(hits > 0);
        }
        assert_eq!((silent.len(), layers, programs), (21, 52, 48));
    }

    #[test]
    fn a_held_note_keeps_the_string_res_it_was_struck_with() {
        let mut p = layer(None, None, false);
        p.firmware_string_res = true;
        p.note_on(60, 100);
        p.string_resonance_enabled = false;
        assert!(p.struck_string_res(60));
        p.note_on(64, 100);
        p.string_resonance_enabled = true;
        assert!(!p.struck_string_res(64) && p.struck_string_res(60));
        p.note_on(64, 100);
        assert!(p.struck_string_res(64), "the latest strike counts");
    }

    #[test]
    fn the_string_res_gate_follows_the_sound_byte() {
        use super::super::npno_level::{test_image, NpnoLevel};
        let with_byte = |byte: u8, gate: bool| {
            let mut image = test_image(60, &[(0, 0, 0)], 0);
            image[0x54B] = byte;
            let mut sound = NpnoSound::new_synthetic("g", 60, &[0.2; 16], 48_000.0);
            sound.firmware_level = NpnoLevel::parse(&image).map(Arc::new);
            let mut p = PianoLayer::new(48_000.0);
            p.set_sound(Some(Arc::new(sound)));
            p.firmware_string_res_gate = gate;
            (p.modal_resonance_active(), p.extra_voice_string_res())
        };
        assert_eq!(with_byte(0, false), (true, true), "off by default");
        assert_eq!(with_byte(0, true), (false, true));
        assert_eq!(with_byte(1, true), (true, true));
        let mut bare = layer(None, None, false);
        bare.firmware_string_res_gate = true;
        assert!(bare.modal_resonance_active(), "no level data: not gated");
    }

    #[test]
    fn electric_and_small_pianos_have_no_string_resonance() {
        use PianoCategory::{Electric, Grand};
        assert!(!layer(Some(Electric), None, true).effective_string_res());
        assert!(!layer(Some(Grand), Some(PianoSize::Small), true).effective_string_res());
        assert!(layer(Some(Grand), Some(PianoSize::Large), true).effective_string_res());
        assert!(layer(None, None, true).effective_string_res());
        assert!(layer(Some(Electric), None, false).effective_string_res());
    }

    #[test]
    fn clav_type_ignores_soft_release() {
        use PianoCategory::{Clav, Grand};
        assert!(!layer(Some(Clav), None, true).effective_soft_release());
        assert!(layer(Some(Grand), None, true).effective_soft_release());
        assert!(layer(Some(Clav), None, false).effective_soft_release());
    }

    #[test]
    fn gated_render_differs_only_for_a_gated_piano() {
        let render = |category, on| {
            let mut piano = layer(Some(category), None, on);
            piano.note_on(60, 100);
            piano.set_damper_pedal(true, 64);
            let mut out = Vec::new();
            for frame in 0..9_600 {
                if frame == 2_400 {
                    piano.set_damper_pedal(false, 64);
                    piano.note_off(60);
                }
                let [l, r] = piano.render_frame();
                out.push((l.to_bits(), r.to_bits()));
            }
            out
        };
        let grand = PianoCategory::Grand;
        assert!(render(grand, true) == render(grand, false));
        let electric = PianoCategory::Electric;
        assert!(render(electric, true) != render(electric, false));
    }
}

//! The engine field behind each slot of `SynthMorphSet`: read, write and inverse.

use super::{active, lfo_norm_to_hz, SynthMorphSet, ARP_RANGE_SLOT};
use crate::morph::MorphControllers;
use crate::synth::{ArpMode, SynthLayer};

impl SynthMorphSet {
    /// The Range slot (last, outside the write-back loop): its base is the panel value and the
    /// result goes to `arp_range_morphed`, so neither a live edit nor a saved program sees it.
    pub(super) fn apply_arp_range(&mut self, ctrl: &MorphControllers, synth: &mut SynthLayer) {
        synth.arp_range_morphed = None;
        let on = synth.arm_range_scale() && synth.arp_mode != ArpMode::Gate;
        if on && active(&self.arp_range) {
            self.arp_range.base = field(synth, ARP_RANGE_SLOT);
            let norm = self.arp_range.evaluate(ctrl);
            write_field(synth, ARP_RANGE_SLOT, norm, self.pulse_base);
        }
    }
}

/// Engine field a slot drives, read back to spot live edits. Osc Ctrl is read through the
/// supersaw detune; an edit of only the FM amount or the pulse width is not seen.
pub(super) fn field(synth: &SynthLayer, k: usize) -> f32 {
    match k {
        0 => synth.supersaw_detune,
        1 => synth.resonance,
        2 => synth.lfo_rate_hz,
        3 => synth.lfo_amount,
        4 => synth.filter_env_amount,
        5 => synth.osc_env_amount,
        // The panel value: the morph never writes it (`SynthLayer::arp_range_morphed`).
        _ => synth.panel_range_raw() / 127.0,
    }
}

/// Writes knob position `norm` (`0..=1`) of slot `k` into the engine fields.
pub(super) fn write_field(synth: &mut SynthLayer, k: usize, norm: f32, pulse_base: f32) {
    match k {
        0 => crate::synth_params::set_osc_ctrl(synth, norm, pulse_base),
        // VERIFIED: position law `128 knob / 127` (`synth-res-position.csv`, 6/6 knobs, max err
        // 0.0005), stored 7-bit field == recalled knob (`synth-res-recall.csv`, 111/111 rows,
        // 37 programs x 3 layers, 0 mismatches), and edit-store morph additivity of
        // `Edt_Syn_kFltRes` in knob units (`morph-fw-law.csv`, 165/165 rows across 3 stores,
        // max err 0.00005). Check: `tools/verify_synth_arp_ptype_morph.py`.
        // ASSUMED: no morphed SHARC DSP resonance word was captured.
        1 => synth.resonance = norm,
        2 => {
            synth.lfo_rate_hz = lfo_norm_to_hz(norm);
            // a synced LFO takes its division from the same knob
            if synth.lfo_clock_bin.is_some() {
                let raw = (norm.clamp(0.0, 1.0) * 127.0).round() as u8;
                synth.lfo_clock_bin = Some(crate::synth::clock_bin(raw));
            }
        }
        3 => synth.lfo_amount = norm,
        4 => synth.filter_env_amount = norm,
        // VERIFIED (wheel morph): setter word = `steps / 60` (`synth-knob-laws.md`),
        // `steps = 120 norm - 60`; `morph-fw-osc-env.csv` matches `law == dispatch` on 27/27 rows
        // and `law == dsp_steps` on 21/27 rows (all 14 wheel-only rows plus 7 `at:127` rows with
        // zero AT depth; the 6 nonzero-AT rows diverge in `dsp_steps`, aftertouch scaling
        // separate). Check: `tools/verify_synth_arp_ptype_morph.py`.
        5 => synth.osc_env_amount = norm * 2.0 - 1.0,
        // VERIFIED (ARM run, `morph-census.md` s6): a fraction of a step rounds half up
        // (`7.0, 7.25 -> 7`, `7.5, 7.75 -> 8`). Check: `tools/verify_synth_arp_ptype_morph.py`.
        _ => synth.arp_range_morphed = Some((norm.clamp(0.0, 1.0) * 127.0).round() as u8),
    }
}

/// Knob position of an engine field value (inverse of [`write_field`]).
pub(super) fn field_to_norm(k: usize, value: f32) -> f32 {
    match k {
        0 | 3 | 4 | 6 => value.clamp(0.0, 1.0),
        5 => ((value.clamp(-1.0, 1.0) + 1.0) * 0.5).clamp(0.0, 1.0),
        1 => value.clamp(0.0, 1.0),
        _ => {
            // LFO rate: bisection on the monotonic table interpolation.
            let (mut lo, mut hi) = (0.0_f32, 1.0_f32);
            for _ in 0..24 {
                let mid = 0.5 * (lo + hi);
                if lfo_norm_to_hz(mid) < value {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            0.5 * (lo + hi)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_written_slot_reads_back_as_its_norm() {
        let mut synth = SynthLayer::new(48_000.0);
        for k in [1, 3, 4] {
            let norm = 64.0 / 127.0;
            write_field(&mut synth, k, norm, 0.5);
            assert!(
                (field_to_norm(k, field(&synth, k)) - norm).abs() < 1e-6,
                "slot {k}"
            );
        }
    }

    #[test]
    fn a_rate_morph_picks_the_division_of_a_synced_lfo() {
        let mut synth = SynthLayer::new(48_000.0);
        synth.lfo_clock_bin = Some(0);
        write_field(&mut synth, 2, 64.0 / 127.0, 0.5);
        assert_eq!(synth.lfo_clock_bin, Some(8));
        write_field(&mut synth, 2, 1.0, 0.5);
        assert_eq!(synth.lfo_clock_bin, Some(16));
        // a free LFO stays free
        synth.lfo_clock_bin = None;
        write_field(&mut synth, 2, 1.0, 0.5);
        assert_eq!(synth.lfo_clock_bin, None);
    }

    #[test]
    fn a_written_range_leaves_the_panel_alone() {
        let mut synth = SynthLayer::new(48_000.0);
        write_field(&mut synth, 6, 64.0 / 127.0, 0.5);
        assert_eq!(synth.arp_range_morphed, Some(64));
        assert_eq!(field(&synth, 6), 0.0);
    }
}

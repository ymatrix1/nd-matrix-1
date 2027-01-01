//! Per-wheel weights of the B3 path (`ToneWheelSource::B3Wheels`): `A[wheel] * W(key, footage)`
//! summed over held keys and drawbars, ramped, and the dry sum of the processor `0x121E2B`.
//!
//! Spec: `docs/specs/organ-engine.md` section 3.1.6. The processor forms
//! `s = sum over ring notes n of W[n] * ring[n]` with `ring[n] = A[n] * wheel table(phase_n)`
//! and adds `s * DM(0xB44C0)` to the stream (`docs/research/b3-generator.md` section 4). The
//! tables `A` and `W` are the captured key-down values ([`super::b3_keys`]); neither depends on
//! velocity, so held keys have no velocity gain on this path. Real-time safe: fixed arrays.

use super::b3_key_taper::B3KeyTaper;
use super::b3_keys::{
    fold_wheel, footage_column, key_footage_weights, upper_footage_ratio, wheel_gain_table,
    LEGACY_TOP_WHEEL, TOP_WHEEL, WHEEL_GAIN,
};
use super::b3_perc_weights::B3PercWeights;
use super::b3_wheel_law::B3WheelLaw;
use super::drawbar::{drawbar_gain_law, DrawbarLaw, DRAWBAR_OFFSETS};
use super::types::NUM_TONEWHEELS;
use super::{OrganLayer, OrganModel, ToneWheelSource};
use crate::engine::TonewheelMode;
use std::sync::Arc;

/// Dry gain of the B3 processor, `DM(0xB44C0)`.
///
/// VERIFIED: 1.0 = the value the ARM boot writes (PNO core 1, three times, int sender
/// `0xC001FF18`; `tools/arm_bulk_tables.py capture`, then the rows of `0xb44c0` in
/// `boot_log.jsonl`; `docs/research/arm-boot-state.md` section 2). The other writer is the
/// percussion setting: 0.7 on, 1.0 off (`b3_perc_fw.rs`), which the engine applies as the dry dip.
/// The oracle output at 1.0 equals `A * W * wheel` times the processor tail's frequency response
/// `G(f)` (`b3_tail.rs`, applied in the wheel tables), so the tail table is only valid for this
/// value.
pub const DRY_GAIN: f32 = 1.0;

/// ASSUMED: weights ramp to their targets in 2 ms (the firmware weight writes are instantaneous;
/// the ramp only avoids a click, as in the Vox source).
const RAMP_SECONDS: f32 = 0.002;

/// Weight state of one B3 layer.
#[derive(Debug, Clone)]
pub(super) struct B3Weights {
    target: [f32; NUM_TONEWHEELS],
    current: [f32; NUM_TONEWHEELS],
    delta: [f32; NUM_TONEWHEELS],
    remaining: u32,
    ramp_samples: u32,
    seen_drawbars: [u8; 9],
    seen_octave: i8,
    seen_law: DrawbarLaw,
    dirty: bool,
    /// A key event is pending, and whether it lands as a step (`OrganLayer`, D1979).
    key_event: bool,
    key_step: bool,
    /// [`WHEEL_GAIN_FW`](super::b3_keys::WHEEL_GAIN_FW) in place of the default amplitudes.
    fw_gain: bool,
    /// Firmware wheel law (`b3_wheel_law.rs`, needs an OS update file) and the Sound-menu options it follows.
    wheel_law: Option<Arc<B3WheelLaw>>,
    wheel_options: (TonewheelMode, bool),
    /// Firmware key taper (`b3_key_taper.rs`), on by default with an OS update file (D1158).
    key_taper: Option<Arc<B3KeyTaper>>,
    /// Firmware percussion key weights (`b3_perc_weights.rs`), on by default with an OS update file
    /// (D1314a).
    perc_weights: Option<Arc<B3PercWeights>>,
    /// Highest wheel a partial folds to ([`TOP_WHEEL`], or [`LEGACY_TOP_WHEEL`]).
    top_wheel: i32,
}

impl B3Weights {
    /// Silent state for engine rate `fs`.
    pub(super) fn new(fs: f32) -> Self {
        Self {
            target: [0.0; NUM_TONEWHEELS],
            current: [0.0; NUM_TONEWHEELS],
            delta: [0.0; NUM_TONEWHEELS],
            remaining: 0,
            ramp_samples: Self::ramp_for(fs),
            seen_drawbars: [0; 9],
            seen_octave: 0,
            seen_law: DrawbarLaw::Firmware,
            dirty: false,
            key_event: false,
            key_step: false,
            fw_gain: false,
            wheel_law: None,
            wheel_options: (TonewheelMode::Vintage1, false),
            key_taper: None,
            perc_weights: None,
            top_wheel: TOP_WHEEL,
        }
    }

    /// Exchanges the firmware tables of the two states (moves only) and retargets both.
    pub(super) fn exchange_tables(&mut self, other: &mut Self) {
        let changed = self.wheel_law.is_some()
            || other.wheel_law.is_some()
            || self.key_taper.is_some()
            || other.key_taper.is_some();
        std::mem::swap(&mut self.wheel_law, &mut other.wheel_law);
        std::mem::swap(&mut self.key_taper, &mut other.key_taper);
        std::mem::swap(&mut self.perc_weights, &mut other.perc_weights);
        // Exchanging tables that were never installed must not wake an idle bank.
        self.dirty |= changed;
        other.dirty |= changed;
    }

    /// Where the top partials fold (`false`: the earlier rule).
    pub(super) fn set_top_fold(&mut self, on: bool) {
        let top = if on { TOP_WHEEL } else { LEGACY_TOP_WHEEL };
        self.dirty |= top != self.top_wheel;
        self.top_wheel = top;
    }

    pub(super) fn top_fold(&self) -> bool {
        self.top_wheel == TOP_WHEEL
    }

    pub(super) fn set_taper(&mut self, taper: Option<Arc<B3KeyTaper>>) {
        // Removing a table that was never installed must not wake an idle bank.
        self.dirty |= self.key_taper.is_some() || taper.is_some();
        self.key_taper = taper;
    }

    pub(super) fn taper(&self) -> Option<Arc<B3KeyTaper>> {
        self.key_taper.clone()
    }

    /// No `dirty`: the table only scales the percussion partial, which is summed per sample.
    pub(super) fn set_perc_weights(&mut self, table: Option<Arc<B3PercWeights>>) {
        self.perc_weights = table;
    }

    pub(super) fn perc_weights(&self) -> Option<&Arc<B3PercWeights>> {
        self.perc_weights.as_ref()
    }

    pub(super) fn set_law(&mut self, law: Option<Arc<B3WheelLaw>>) {
        // Removing a law that was never installed must not wake an idle bank.
        self.dirty |= self.wheel_law.is_some() || law.is_some();
        self.wheel_law = law;
    }

    #[cfg(test)]
    pub(super) fn law(&self) -> Option<Arc<B3WheelLaw>> {
        self.wheel_law.clone()
    }

    pub(super) fn has_law(&self) -> bool {
        self.wheel_law.is_some()
    }

    fn set_law_options(&mut self, mode: TonewheelMode, high: bool) {
        if self.wheel_law.is_some() && self.wheel_options != (mode, high) {
            self.wheel_options = (mode, high);
            self.dirty = true;
        }
    }

    fn ramp_for(fs: f32) -> u32 {
        (RAMP_SECONDS * fs.max(8000.0)).round().max(1.0) as u32
    }

    /// A key went down or up.
    pub(super) fn mark(&mut self) {
        self.dirty = true;
        self.key_event = true;
    }

    /// Whether a key event writes all weights in one sample instead of ramping (opt-in, D1979).
    /// ASSUMED: one sample for all partials; the ARM staggers them with contact delays
    /// (`docs/research/organ-b3-voice-alloc.md`), which this path does not have.
    pub(super) fn set_key_step(&mut self, on: bool) {
        self.key_step = on;
    }

    /// Selects the per-wheel amplitudes (`--b3-wheel-gain-fw`) and retargets on a change.
    pub(super) fn set_fw_gain(&mut self, on: bool) {
        self.dirty |= on != self.fw_gain;
        self.fw_gain = on;
    }

    /// `true` while a wheel weight is still moving.
    /// Drops the ramp at once (All Sound Off).
    pub(super) fn cut(&mut self) {
        self.target.fill(0.0);
        self.current.fill(0.0);
        self.delta.fill(0.0);
        self.remaining = 0;
        self.dirty = false;
        self.key_event = false;
    }

    pub(super) fn active(&self) -> bool {
        self.dirty || self.remaining > 0
    }

    /// Targets `A * W` of every wheel for the held keys, drawbars and octave shift. `gains` is
    /// the per-key layer gain of `note_on_with_gain` (the split crossfade, 1.0 outside it); there
    /// is no velocity on this path.
    #[cfg(test)]
    pub(super) fn targets(
        held: &[bool; 128],
        gains: &[f32; 128],
        drawbars: &[u8; 9],
        octave_shift: i32,
        law: DrawbarLaw,
    ) -> [f32; NUM_TONEWHEELS] {
        Self::targets_with(
            &WHEEL_GAIN,
            None,
            TOP_WHEEL,
            held,
            gains,
            drawbars,
            octave_shift,
            law,
        )
    }

    /// [`Self::targets`] with the firmware key taper in place of the captured rows.
    #[allow(clippy::too_many_arguments)]
    fn targets_with(
        amp: &[f32; 80],
        taper: Option<&B3KeyTaper>,
        top: i32,
        held: &[bool; 128],
        gains: &[f32; 128],
        drawbars: &[u8; 9],
        octave_shift: i32,
        law: DrawbarLaw,
    ) -> [f32; NUM_TONEWHEELS] {
        let mut t = [0.0f32; NUM_TONEWHEELS];
        for (note, _) in held.iter().enumerate().filter(|(_, &h)| h) {
            let key = note as i32 + octave_shift;
            let w = key_footage_weights(key);
            let key_gain = gains[note];
            for (j, (&level, &off)) in drawbars.iter().zip(DRAWBAR_OFFSETS.iter()).enumerate() {
                if level == 0 {
                    continue;
                }
                let wheel = fold_wheel(key - 24 + off, top);
                // the default product keeps its order: a regroup would move the last bit
                let weighted = match taper {
                    Some(table) => key_gain * amp[wheel - 12] * table.weight(key, j),
                    None => {
                        key_gain * amp[wheel - 12] * w[footage_column(j)] * upper_footage_ratio(j)
                    }
                };
                t[wheel] += weighted * drawbar_gain_law(level, law);
            }
        }
        t
    }

    /// Advances the ramp by one sample (retargeting first if keys, drawbars, octave or law
    /// changed) and returns the current weights.
    pub(super) fn step(
        &mut self,
        held: &[bool; 128],
        gains: &[f32; 128],
        drawbars: &[u8; 9],
        octave_shift: i32,
        law: DrawbarLaw,
    ) -> &[f32; NUM_TONEWHEELS] {
        let octave = octave_shift as i8;
        if self.dirty
            || *drawbars != self.seen_drawbars
            || octave != self.seen_octave
            || law != self.seen_law
        {
            self.dirty = false;
            self.seen_drawbars = *drawbars;
            self.seen_octave = octave;
            self.seen_law = law;
            let taper = self.key_taper.as_deref();
            let amp = wheel_gain_table(self.fw_gain);
            self.target = Self::targets_with(
                amp,
                taper,
                self.top_wheel,
                held,
                gains,
                drawbars,
                octave_shift,
                law,
            );
            if let Some(l) = &self.wheel_law {
                let (mode, high) = self.wheel_options;
                l.apply_with(amp, &mut self.target, mode, high);
            }
            let ramp = if self.key_event && self.key_step {
                1
            } else {
                self.ramp_samples
            };
            self.key_event = false;
            let n = ramp as f32;
            for ((d, &t), &c) in self.delta.iter_mut().zip(&self.target).zip(&self.current) {
                *d = (t - c) / n;
            }
            self.remaining = ramp;
        }
        if self.remaining > 0 {
            self.remaining -= 1;
            if self.remaining == 0 {
                self.current = self.target;
            } else {
                for (c, &d) in self.current.iter_mut().zip(&self.delta) {
                    *c += d;
                }
            }
        }
        &self.current
    }

    /// Recomputes the ramp length for a new engine rate.
    pub(super) fn set_rate(&mut self, fs: f32) {
        self.ramp_samples = Self::ramp_for(fs);
    }
}

impl OrganLayer {
    /// `true` when the B3 per-key weight path is the tone source in force (`B3Wheels` on the B3
    /// model, not B3 Bass mode, which is a different processor).
    pub(super) fn b3_weights_active(&self) -> bool {
        self.model == OrganModel::B3
            && !self.b3_bass_mode
            && self.effective_tone_source() == ToneWheelSource::B3Wheels
    }

    /// Dry sum of the B3 weight path over the wheel bus `bus`, including the percussion partial
    /// (4' or 2 2/3' of the held keys with the `A * W(4')` weight, level relative to a full 4'
    /// drawbar as in the legacy percussion gains, ASSUMED). With the percussion key weights on (the
    /// default with an OS update file, D1314a) the processor's partial is used instead, outside the
    /// dry dip (`b3_perc_response.rs`).
    pub(super) fn sum_b3_weights(&mut self, bus: &[f32; NUM_TONEWHEELS]) -> f32 {
        let shift = i32::from(self.octave_steps()) * 12;
        self.b3_weights.set_rate(self.sample_rate);
        self.b3_weights
            .set_key_step(self.key_click_enabled && self.b3_weight_step);
        self.b3_weights.set_fw_gain(self.b3_wheel_gain_fw);
        self.b3_weights
            .set_law_options(self.globals.tonewheel_mode, self.globals.click_high);
        let drawbars = *self.active_drawbars();
        let w = *self.b3_weights.step(
            &self.held_notes,
            &self.note_gains,
            &drawbars,
            shift,
            self.drawbar_law,
        );
        let mut sum: f32 = w.iter().zip(bus.iter()).map(|(w, x)| w * x).sum();
        let drawbar_sum = sum;
        if self.b3_weights.perc_weights().is_none() && self.percussion_env > 1e-4 {
            let off = if self.percussion_third_harmonic {
                19
            } else {
                12
            };
            let gain = self.percussion_level() / 0.08;
            for (note, _) in self.held_notes.iter().enumerate().filter(|(_, &h)| h) {
                let key = note as i32 + shift;
                let wheel = fold_wheel(key - 24 + off, self.b3_weights.top_wheel);
                let a = WHEEL_GAIN[wheel - 12] * key_footage_weights(key)[3];
                sum += self.note_gains[note] * self.perc_env_for(note) * gain * a * bus[wheel];
            }
        }
        // the scanner takes the drawbars only: the processor adds percussion after it
        if self.b3_scan_type().is_some() {
            sum = self.b3_scan(drawbar_sum) + (sum - drawbar_sum);
        }
        let dip = self.percussion_dip();
        let level = DRY_GAIN * self.level_law().bus_gain() * self.b3_chain_swell_gain();
        let out = level * dip * sum;
        match self.b3_weights.perc_weights() {
            Some(table) if self.percussion_env > 1e-4 => {
                let partial = self.sum_b3_perc_partial(table, shift, bus);
                out + level * partial
            }
            _ => out,
        }
    }
}

impl OrganLayer {
    /// Folds the top drawbar and percussion partials as the ARM does (the default of a new
    /// layer): wheels up to 90 and a percussion word for every key. `false`
    /// (`--legacy-b3-top-fold`) folds the drawbars at wheel 88 and leaves percussion keys outside
    /// the window silent. Both the weight path and the processor stage follow it.
    pub fn set_b3_top_fold(&mut self, on: bool) {
        self.b3_weights.set_top_fold(on);
    }

    /// Whether [`Self::set_b3_top_fold`] is on.
    pub fn b3_top_fold_on(&self) -> bool {
        self.b3_weights.top_fold()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const D888: [u8; 9] = [8, 8, 8, 0, 0, 0, 0, 0, 0];
    const ONES: [f32; 128] = [1.0; 128];

    fn held(notes: &[usize]) -> [bool; 128] {
        let mut h = [false; 128];
        for &n in notes {
            h[n] = true;
        }
        h
    }

    /// Key 106 on the 5 1/3' drawbar: the ARM keeps wheel 89, the earlier rule took 77.
    #[test]
    fn the_top_fold_switch_moves_the_top_partials_an_octave() {
        let mut bars = [0u8; 9];
        bars[1] = 8;
        let settled = |on| {
            let mut o = OrganLayer::new(48_000.0);
            o.set_b3_top_fold(on);
            assert_eq!(o.b3_top_fold_on(), on);
            let mut t = [0.0; NUM_TONEWHEELS];
            for _ in 0..200 {
                t = *o
                    .b3_weights
                    .step(&held(&[106]), &ONES, &bars, 0, DrawbarLaw::Firmware);
            }
            t
        };
        let (new, old) = (settled(true), settled(false));
        assert!(new[89] > 0.0 && new[77] == 0.0);
        assert!(old[77] > 0.0 && old[89] == 0.0);
    }

    /// The dry gain word of the B3 install state the ARM leaves (`b3-fw-install-delta.csv` over
    /// the DM image of the OS update file) is the constant. Needs that file.
    #[test]
    fn the_dry_gain_is_the_installed_word() {
        use crate::organ::b3_bass_fw::{real_image, Machine, B3_INSTALL_DELTA};
        let Some(image) = real_image() else { return };
        let mut m = Machine::new();
        m.load_image(&image.csv);
        assert_eq!(m.rd(0xB_44C0), 0, "the Bass image has no dry gain");
        m.load_image(B3_INSTALL_DELTA);
        assert_eq!(m.rd(0xB_44C0), DRY_GAIN.to_bits());
    }

    #[test]
    fn clearing_an_absent_wheel_law_leaves_a_new_bank_idle() {
        let mut w = B3Weights::new(48_000.0);
        let before = w.dirty;
        w.set_law(None);
        assert_eq!(w.dirty, before);
    }

    #[test]
    fn single_key_weights_are_a_times_w_on_the_footage_wheels() {
        // key 60, 16' 5 1/3' 8': wheels 24 (16'), 43, 36 with the captured A and W
        let t = B3Weights::targets(&held(&[60]), &ONES, &D888, 0, DrawbarLaw::Firmware);
        let want = |wheel: usize, w: f32| WHEEL_GAIN[wheel - 12] * w;
        assert!((t[24] - want(24, 0.031733)).abs() < 1e-7);
        assert!((t[43] - want(43, 0.036577)).abs() < 1e-7);
        assert!((t[36] - want(36, 0.032944)).abs() < 1e-7);
        assert_eq!(t.iter().filter(|&&x| x != 0.0).count(), 3);
        // the 8' amplitude of C4: 0.294 * 0.032944 = 0.0097
        assert!((t[36] - 0.009_685).abs() < 2e-5, "{}", t[36]);
    }

    #[test]
    fn chords_add_on_shared_wheels_and_drawbar_levels_scale_by_the_curve() {
        // C4 5 1/3' (note 67) and G4 8' (note 67) share wheel 43
        let one = B3Weights::targets(&held(&[60]), &ONES, &D888, 0, DrawbarLaw::Firmware);
        let two = B3Weights::targets(&held(&[60, 67]), &ONES, &D888, 0, DrawbarLaw::Firmware);
        let g = B3Weights::targets(&held(&[67]), &ONES, &D888, 0, DrawbarLaw::Firmware);
        assert!((two[43] - one[43] - g[43]).abs() < 1e-7);
        // drawbar 4 of the 8' bar: curve 22 / 127
        let half = B3Weights::targets(
            &held(&[60]),
            &ONES,
            &[0, 0, 4, 0, 0, 0, 0, 0, 0],
            0,
            DrawbarLaw::Firmware,
        );
        let full = B3Weights::targets(
            &held(&[60]),
            &ONES,
            &[0, 0, 8, 0, 0, 0, 0, 0, 0],
            0,
            DrawbarLaw::Firmware,
        );
        assert!((half[36] / full[36] - 22.0 / 127.0).abs() < 1e-5);
    }

    #[test]
    fn keyboard_ends_fold_footages_onto_wheels_12_to_90() {
        let t = B3Weights::targets(&held(&[24]), &ONES, &[8; 9], 0, DrawbarLaw::Firmware);
        assert!(t[..12].iter().all(|&x| x == 0.0));
        assert!(t[91..].iter().all(|&x| x == 0.0));
        assert!(t[12] > 0.0);
    }

    #[test]
    fn ramp_reaches_the_target_in_two_milliseconds_and_releases_to_zero() {
        let fs = 48_000.0;
        let mut b = B3Weights::new(fs);
        let mut h = held(&[60]);
        b.mark();
        let first = b.step(&h, &ONES, &D888, 0, DrawbarLaw::Firmware)[36];
        let tgt = B3Weights::targets(&h, &ONES, &D888, 0, DrawbarLaw::Firmware)[36];
        assert!(first > 0.0 && first < tgt / 50.0);
        for _ in 0..200 {
            b.step(&h, &ONES, &D888, 0, DrawbarLaw::Firmware);
        }
        assert_eq!(b.current[36], tgt);
        assert!(!b.active());
        h[60] = false;
        b.mark();
        for _ in 0..200 {
            b.step(&h, &ONES, &D888, 0, DrawbarLaw::Firmware);
        }
        assert_eq!(b.current, [0.0; NUM_TONEWHEELS]);
        assert!(!b.active());
    }

    /// D225: the split crossfade gain of `note_on_with_gain` scales the key's weights and its
    /// percussion partial (the B3Wheels default must not play fading notes at full level).
    #[test]
    fn the_key_gain_scales_the_weights_and_is_not_a_velocity() {
        let mut g = ONES;
        g[60] = 0.25;
        let full = B3Weights::targets(&held(&[60]), &ONES, &D888, 0, DrawbarLaw::Firmware);
        let fade = B3Weights::targets(&held(&[60]), &g, &D888, 0, DrawbarLaw::Firmware);
        for w in [24, 36, 43] {
            assert!((fade[w] - 0.25 * full[w]).abs() < 1e-9, "wheel {w}");
        }
        let mut o = crate::organ::OrganLayer::new(48_000.0);
        o.drawbars = [0, 0, 8, 0, 0, 0, 0, 0, 0];
        o.percussion_enabled = false;
        o.rotary_enabled = false;
        o.key_click_enabled = false;
        let level = |gain: f32| {
            let mut o = o.clone();
            o.note_on_with_gain(60, gain);
            let mut e = 0.0f32;
            for _ in 0..9600 {
                let [l, _] = o.render_frame();
                e += l * l;
            }
            e
        };
        let ratio = (level(0.25) / level(1.0)).sqrt();
        assert!((ratio - 0.25).abs() < 0.02, "amplitude ratio {ratio}");
    }

    #[test]
    fn the_firmware_amplitudes_reach_the_weights_only_when_on() {
        // one key per changed wheel pair: 16' of keys 113 and 74 sounds wheels 89 and 50
        let bus = [1.0; NUM_TONEWHEELS];
        let sum = |on: bool, note: u8| {
            let mut o = OrganLayer::new(48_000.0);
            o.tonewheel_source = crate::organ::ToneWheelSource::B3Wheels;
            o.percussion_enabled = false;
            o.b3_wheel_gain_fw = on;
            o.note_on(note);
            (0..512).map(|_| o.sum_b3_weights(&bus)).last().unwrap()
        };
        // C4 reaches captured wheels only, which both tables hold alike
        assert_eq!(sum(true, 60).to_bits(), sum(false, 60).to_bits());
        assert_ne!(sum(true, 74), sum(false, 74));
    }
}

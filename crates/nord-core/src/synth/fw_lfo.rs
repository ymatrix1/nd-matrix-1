//! `SynthLayer::fw_lfo_gen`: the firmware's LFO wave routines, one-pole smoother, S&H generator
//! and Master Clock divisions. Spec: `docs/specs/synth-engine.md` section 4.10; evidence
//! `docs/research/synth-lfo-law.md`, probe `tools/synth_lfo_law.py`.

use super::gain_dezip::SY_FRAME_RATE_HZ;
use super::{LfoShape, SynthLayer};
use crate::phase_wrap::wrap_pos;
use std::f32::consts::TAU;

/// VERIFIED: S&H multiplier and increment of the PNO core 1 pass, the noise stage's generator.
/// Checked by `lfo_and_glide_words_are_the_image_words` (PNO core 1 immediates `0x242432`,
/// `0x242438`) and `tests::each_layer_draws_first_from_its_image_word`.
const SH_MULT: u32 = 0x0BB3_8435;
const SH_INC: u32 = 0x3619_636B;
/// VERIFIED (image words `DM(0xB0110)`, `DM(0xB0112)`, `DM(0xB0114)`, checked by
/// `tools/synth_lfo_law.py dsp`): the S&H state of the three layers before their first draw.
pub const SH_SEEDS: [u32; 3] = [0x1267, 0x1269, 0x126B];
/// VERIFIED (image word, record word 4 of the ORG core 2 LFO pass): the smoothing coefficient.
/// Checked by `lfo_and_glide_words_are_the_image_words` (`DM(0xC13AA)` of ORG core 2).
const SMOOTH_COEF: u32 = 0x3F7D_A3C2;
/// VERIFIED: the smoother of the ORG core 2 LFO pass runs once per two SY frames, for both lanes of
/// all three layers (LLE, `tools/lle_lfo_smoother_rate.py`: 21,700 stores per second against
/// 21,701.2, `docs/research/synth-lfo-smoother-rate.md`).
const PASS_RATE_HZ: f32 = SY_FRAME_RATE_HZ / 2.0;
/// VERIFIED: Master Clock phase multiplier of the 17 divisions `4/1` to `1/64`
/// (`tools/synth_lfo_law.py clock`, all 128 stored rate values).
const CLOCK_MULTIPLIERS: [u16; 17] = [
    2, 3, 4, 6, 8, 12, 16, 24, 32, 48, 64, 96, 128, 192, 256, 384, 512,
];

/// VERIFIED: ARM harness (`tools/arm_lfo_reset.py`): every program load, also of the same program,
/// writes `0x4000_0000` to the phase word of each layer. A key press writes nothing.
const LOAD_PHASE_CYCLES: f32 = 0.25;

/// Generator state of one layer's LFO.
#[derive(Debug, Clone, Copy)]
pub(super) struct FwLfoState {
    sh: u32,
    last_phase: f32,
    smoothed: f32,
    /// Master Clock phase in cycles of [`CLOCK_BEATS`] quarter-note beats, `0..1`.
    clock: f64,
}

impl Default for FwLfoState {
    fn default() -> Self {
        Self {
            sh: SH_SEEDS[0],
            // above any phase, so the first sample draws, as the first pass does
            last_phase: 1.0,
            smoothed: 0.0,
            clock: 0.0,
        }
    }
}

/// The wave of a phase `t` in cycles `0..1` and an S&H state, before smoothing. VERIFIED against
/// the five routines `0x12538C..0x1253BA` of ORG core 2.
/// Checked by `tests::waves_follow_the_firmware_phases`.
#[inline]
fn wave(shape: LfoShape, t: f32, sh: u32) -> f32 {
    match shape {
        // `2 |signed(phase + 1/4)| - 1`: starts at zero and rises
        LfoShape::Triangle => 2.0 * (2.0 * (t + 0.75).fract() - 1.0).abs() - 1.0,
        LfoShape::SawDown => 1.0 - 2.0 * t,
        LfoShape::Saw => 2.0 * t - 1.0,
        LfoShape::Square => {
            if t < 0.5 {
                1.0
            } else {
                -1.0
            }
        }
        LfoShape::SampleAndHold => sh as i32 as f32 * (1.0 / 2_147_483_648.0),
    }
}

/// The division `0..=16` of a stored rate value `0..=127` while Master Clock sync is on.
#[inline]
pub fn clock_bin(raw: u8) -> u8 {
    (17 * u32::from(raw.min(127)) / 128) as u8
}

/// LFO rate in Hz of a Master Clock division at `bpm`: `32 / M` quarter-note beats per cycle.
#[inline]
pub fn clock_hz(bin: u8, bpm: f32) -> f32 {
    bpm * f32::from(multiplier(bin)) / (60.0 * CLOCK_BEATS as f32)
}

/// ASSUMED: one Master Clock cycle before the multiplier is 32 quarter-note beats. Inferred from
/// the ARM's label array `4/1 .. 1/64`, whose ratios match the multipliers; the clock phase word
/// itself was not timed (`docs/research/synth-lfo-law.md` s3).
const CLOCK_BEATS: f64 = 32.0;

fn multiplier(bin: u8) -> u16 {
    CLOCK_MULTIPLIERS[usize::from(bin).min(CLOCK_MULTIPLIERS.len() - 1)]
}

impl SynthLayer {
    /// This layer with the firmware's S&H seed of layer `index` (`0..3`).
    pub fn with_fw_lfo_seed(mut self, index: usize) -> Self {
        self.fw_lfo_state.sh = SH_SEEDS[index % SH_SEEDS.len()];
        self
    }

    /// Takes over the generator state of the layer this one replaces.
    pub fn keep_fw_lfo_state(&mut self, old: &Self) {
        self.fw_lfo_state = old.fw_lfo_state;
    }

    /// A program load puts the free-running phase a quarter cycle in. Nothing changes without
    /// `fw_lfo_gen`. A synced LFO keeps taking its phase from the clock.
    pub(crate) fn restart_lfo_on_load(&mut self) {
        if self.fw_lfo_gen {
            self.lfo_phase = TAU * LOAD_PHASE_CYCLES;
        }
    }

    /// Switches the firmware generator. Turning it on puts the phase where a program load does,
    /// as tools and the plugin load a program first and set their options afterwards. Turning it
    /// off puts the engine's LFO back at phase 0, where its layers started before D1678a.
    pub(crate) fn set_fw_lfo_gen(&mut self, on: bool) {
        let was = std::mem::replace(&mut self.fw_lfo_gen, on);
        if !was {
            self.restart_lfo_on_load();
        } else if !on {
            self.lfo_phase = 0.0;
        }
    }

    /// The LFO phase in radians, for the engine's clock reset test.
    #[cfg(test)]
    pub(crate) fn lfo_radians(&self) -> f32 {
        self.lfo_phase
    }

    /// The generator state as text, for the engine's Layer Init test.
    #[cfg(test)]
    pub(crate) fn fw_lfo_dump(&self) -> String {
        format!("{:?}", self.fw_lfo_state)
    }

    /// Advances `lfo_phase` by one sample.
    ///
    /// VERIFIED: a program's synced LFO takes its phase from the Master Clock, `clock phase *
    /// multiplier` mod one cycle (`docs/research/synth-lfo-law.md` s1), so a new division lands
    /// on the clock grid at once. ASSUMED: the layer counts that clock itself from the last clock
    /// start, as the engine shares no clock phase between layers.
    /// Checked by `tests::a_new_division_lands_on_the_clock_grid`.
    #[inline]
    pub(super) fn advance_lfo_phase(&mut self, hz: f32, inv_fs: f32) {
        if self.fw_lfo_gen {
            let bpm = self.perf.master_bpm.clamp(30.0, 300.0);
            let step = f64::from(bpm) * f64::from(inv_fs) / (60.0 * CLOCK_BEATS);
            self.fw_lfo_state.clock = (self.fw_lfo_state.clock + step).fract();
        }
        match self.program_lfo_division() {
            // the host control still wins; without the generator only the rate follows the clock
            Some(bin) if self.fw_lfo_gen && !self.perf.lfo_clock_sync => {
                let turns = self.fw_lfo_state.clock * f64::from(multiplier(bin));
                self.lfo_phase = turns.fract() as f32 * TAU;
            }
            _ => self.lfo_phase = wrap_pos(self.lfo_phase + TAU * hz * inv_fs, TAU),
        }
    }

    /// Restarts the LFO at a Master Clock start.
    pub(super) fn reset_lfo_clock(&mut self) {
        self.lfo_phase = 0.0;
        self.fw_lfo_state.clock = 0.0;
    }

    /// A Master Clock reset asked for by any layer: this layer's clock count restarts too, and a
    /// synced LFO with it. Nothing changes without `fw_lfo_gen`.
    pub(crate) fn follow_clock_reset(&mut self) {
        if !self.fw_lfo_gen {
            return;
        }
        if self.lfo_is_synced() {
            self.reset_lfo_clock();
        } else {
            self.fw_lfo_state.clock = 0.0;
        }
    }

    /// The smoothed LFO value of this sample from the advanced `lfo_phase`.
    #[inline]
    pub(super) fn fw_lfo_value(&mut self, inv_fs: f32) -> f32 {
        let t = self.lfo_phase / TAU;
        let state = &mut self.fw_lfo_state;
        if t < state.last_phase {
            state.sh = state.sh.wrapping_mul(SH_MULT).wrapping_add(SH_INC);
        }
        state.last_phase = t;
        let x = wave(self.lfo_shape, t, state.sh);
        let coef = f32::from_bits(SMOOTH_COEF).powf(PASS_RATE_HZ * inv_fs);
        state.smoothed = x + coef * (state.smoothed - x);
        state.smoothed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-5
    }

    #[test]
    fn waves_follow_the_firmware_phases() {
        let at = |shape, t| wave(shape, t, 0);
        for (t, tri) in [(0.0, 0.0), (0.25, 1.0), (0.5, 0.0), (0.75, -1.0)] {
            assert!(close(at(LfoShape::Triangle, t), tri), "{t}");
        }
        assert_eq!(
            (at(LfoShape::SawDown, 0.0), at(LfoShape::Saw, 0.0)),
            (1.0, -1.0)
        );
        assert_eq!(
            (at(LfoShape::Square, 0.1), at(LfoShape::Square, 0.6)),
            (1.0, -1.0)
        );
        assert_eq!(wave(LfoShape::SampleAndHold, 0.3, 0x4000_0000), 0.5);
        assert_eq!(wave(LfoShape::SampleAndHold, 0.3, 0x8000_0000), -1.0);
    }

    #[test]
    fn the_divisions_run_from_four_bars_to_a_sixty_fourth() {
        assert_eq!(
            [0, 7, 8, 64, 127].map(clock_bin),
            [0, 0, 1, 8, 16],
            "17 equal bins"
        );
        // 120 BPM: 4/1 is 16 beats, 1/4 one beat, 1/64 a sixteenth of a beat
        assert!(close(clock_hz(0, 120.0), 0.125));
        assert!(close(clock_hz(8, 120.0), 2.0));
        assert!(close(clock_hz(9, 120.0), 3.0));
        assert!(close(clock_hz(16, 120.0), 32.0));
    }

    #[test]
    fn s_and_h_draws_once_per_cycle_from_the_layer_seed() {
        let mut s = SynthLayer::new(48_000.0);
        s.lfo_shape = LfoShape::SampleAndHold;
        s = s.with_fw_lfo_seed(1);
        let draw = |x: u32| x.wrapping_mul(SH_MULT).wrapping_add(SH_INC);
        for (phase, state) in [
            (0.1, draw(SH_SEEDS[1])),
            (3.0, draw(SH_SEEDS[1])),
            (0.2, draw(draw(SH_SEEDS[1]))),
        ] {
            s.lfo_phase = phase;
            s.fw_lfo_value(1.0 / 48_000.0);
            assert_eq!(s.fw_lfo_state.sh, state, "{phase}");
        }
    }

    #[test]
    fn a_synced_program_runs_its_division_only_with_the_switch() {
        let mut s = SynthLayer::new(48_000.0);
        s.fw_lfo_gen = false;
        s.lfo_rate_hz = 5.0;
        s.lfo_clock_bin = Some(8);
        s.perf.master_bpm = 90.0;
        assert_eq!(s.lfo_hz(), 5.0);
        s.fw_lfo_gen = true;
        assert!(close(s.lfo_hz(), 1.5), "one cycle per beat: {}", s.lfo_hz());
        // the host control still wins
        s.perf.lfo_clock_sync = true;
        assert!(close(s.lfo_hz(), 90.0 / 30.0));
    }

    #[test]
    fn each_layer_draws_first_from_its_image_word() {
        // the states the whole-pass oracle holds after the first pass, lane x of the three LFOs
        for (layer, first) in [0x8A9F_4EBE_u32, 0xA206_5728, 0xB96D_5F92]
            .into_iter()
            .enumerate()
        {
            let mut s = SynthLayer::new(48_000.0).with_fw_lfo_seed(layer);
            s.lfo_phase = 0.1;
            s.fw_lfo_value(1.0 / 48_000.0);
            assert_eq!(s.fw_lfo_state.sh, first, "layer {layer}");
        }
    }

    #[test]
    fn kb_sync_restarts_a_program_synced_lfo_and_asks_for_the_clock() {
        let run = |on: bool| {
            let mut s = SynthLayer::new(48_000.0);
            s.fw_lfo_gen = on;
            s.lfo_program_clock = on;
            s.lfo_clock_bin = Some(8);
            s.perf.kb_sync = true;
            s.lfo_phase = 2.0;
            s.fw_lfo_state.clock = 0.4;
            s.note_on(48, 100);
            (s.lfo_phase, s.fw_lfo_state.clock, s.take_clock_reset())
        };
        assert_eq!(run(true), (0.0, 0.0, true));
        // without the switch the program's sync is not loaded, so nothing restarts
        assert_eq!(run(false), (2.0, 0.4, false));
    }

    #[test]
    fn a_new_division_lands_on_the_clock_grid() {
        let fs = 48_000.0;
        let run = |bins: &[(u8, usize)]| {
            let mut s = SynthLayer::new(fs);
            s.fw_lfo_gen = true;
            s.perf.master_bpm = 120.0;
            for &(bin, n) in bins {
                s.lfo_clock_bin = Some(bin);
                for _ in 0..n {
                    let hz = s.lfo_hz();
                    s.advance_lfo_phase(hz, 1.0 / fs);
                }
            }
            s.lfo_phase
        };
        // 1/4 for 0.3 s, then 1/8: the phase is that of a layer on 1/8 all along
        let moved = run(&[(8, 14_400), (10, 100)]);
        let steady = run(&[(10, 14_500)]);
        assert!(close(moved, steady), "{moved} {steady}");
        // 120 BPM, 1/4: half a cycle after a quarter of a second
        assert!(close(run(&[(8, 12_000)]), std::f32::consts::PI));
    }

    #[test]
    fn switching_the_generator_off_starts_the_engine_lfo_at_zero() {
        let mut s = SynthLayer::new(48_000.0);
        s.set_fw_lfo_gen(false);
        assert_eq!(s.lfo_phase, 0.0);
        assert_eq!(SynthLayer::legacy(48_000.0).lfo_phase, 0.0);
    }

    #[test]
    fn a_new_layer_runs_the_firmware_generator_unless_switched_off() {
        let render = |on: bool| {
            let mut s = SynthLayer::new(48_000.0);
            assert!(s.fw_lfo_gen && close(s.lfo_phase, std::f32::consts::FRAC_PI_2));
            s.fw_lfo_gen = on;
            s.lfo_dest = crate::synth::LfoDestination::FilterCutoff;
            s.lfo_amount = 1.0;
            s.lfo_rate_hz = 7.0;
            s.note_on(48, 100);
            (0..4_800).map(|_| s.render_frame()[0]).collect::<Vec<_>>()
        };
        assert_ne!(render(true), render(false));
    }

    #[test]
    fn the_smoother_runs_once_per_two_sy_frames() {
        // the measured rate, `tools/lle_lfo_smoother_rate.py`
        assert!((PASS_RATE_HZ - 21_701.17).abs() < 0.01, "{PASS_RATE_HZ}");
    }

    #[test]
    fn the_smoother_has_the_pass_time_constant() {
        let mut s = SynthLayer::new(48_000.0);
        s.lfo_shape = LfoShape::Square;
        s.lfo_phase = 0.1;
        // the passes of one second-hundredth at 48 kHz
        let y = (0..480).fold(0.0, |_, _| s.fw_lfo_value(1.0 / 48_000.0));
        let passes = 0.01 * PASS_RATE_HZ;
        let want = 1.0 - f32::from_bits(SMOOTH_COEF).powf(passes);
        assert!((y - want).abs() < 1e-3, "{y} {want}");
        assert!(y > 0.8 && y < 0.9, "about two time constants: {y}");
    }

    #[test]
    fn a_synced_program_runs_its_division_without_the_generator() {
        let cycles = |program_clock: bool| {
            let fs = 48_000.0;
            let mut s = SynthLayer::new(fs);
            assert!(!s.lfo_program_clock);
            s.fw_lfo_gen = false;
            s.lfo_program_clock = program_clock;
            s.perf.master_bpm = 120.0;
            s.lfo_rate_hz = 4.8;
            // stored raw 66: division 8, one cycle per quarter note
            s.lfo_clock_bin = Some(clock_bin(66));
            s.lfo_hz()
        };
        assert_eq!(cycles(true), 2.0);
        assert_eq!(cycles(false), 4.8);
    }

    #[test]
    fn legacy_layers_keep_the_free_rate() {
        assert!(!SynthLayer::legacy(48_000.0).lfo_program_clock);
    }
}

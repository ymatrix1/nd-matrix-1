//! Master bus: optional firmware IIR and compressor, then the DAC reconstruction stage.

use super::fw_params::{compressor_for_amount, set_compressor_amount};
use super::output_limiter::OutputLimiter;
use super::{fw_stage, master_iir, FwCompressor};

/// VERIFIED: the clip constant of the firmware DAC loop, 0.999 (`0x3F7FBE77`), in DAC fraction
/// (`master-stage-clamp.md` s1; v1.66 `core1_sram.bin` `0x242644` 16-bit hi/lo immediate,
/// `tools/verify_fx_delay_master.py`). ASSUMED: the engine unit is the DAC fraction (D338).
///
/// Check: `the_clip_is_the_immediate_of_the_dac_loop`, `tools/verify_fx_delay_master.py`.
pub const FIRMWARE_CLIP: f32 = f32::from_bits(0x3F7F_BE77);

/// Global Master Compressor and Burr-Brown `PCM1791A` + JRC `NJM4580M` output reconstruction stage.
#[derive(Debug, Clone, Copy)]
pub struct MasterBus {
    pub compressor_amount: f32,
    /// Run the summed bus through the firmware 2x interpolation filter (`master_iir`) after the
    /// compressor. Default `false`.
    pub master_iir_enabled: bool,
    /// The firmware's end of the output path (D1081, `--firmware-master-stage`): the interpolation
    /// filter, no engine compressor, no DAC one-pole, hard clip at [`FIRMWARE_CLIP`]. Default
    /// `false`. ASSUMED (from reading the decoded firmware, no check) that the firmware has no gain computer between the bus sum and the
    /// DAC (`docs/research/master-stage-clamp.md` s6).
    pub firmware_output: bool,
    /// `--firmware-master-compressor` (D1081): `compressor_amount` drives the firmware gain
    /// computer with the row words, following later changes. Default `false`. The row words match
    /// `docs/research/data/fx-compressor-row.csv` (VERIFIED at amounts 32/64/127: `level_delta_db`
    /// 0.0 dB, null -101.9..-108.2 dB, `tools/verify_fx_delay_master.py`); a compressor on the
    /// master bus is the engine's own control (ASSUMED).
    firmware_amount: Option<f32>,
    iir: master_iir::MasterIir,
    /// Opt-in firmware compressor gain computer (`fw_compressor`), 4-frame latency; replaces the
    /// peak-envelope compressor while set. Default `None`.
    fw_compressor: Option<fw_stage::FwCompressorStage>,
    env: f32,
    recon_lp_l: f32,
    recon_lp_r: f32,
    /// Frames whose summed bus exceeded plus or minus 1.0 before the hard clamp below (a counter
    /// only: the output is unchanged). The GUI meter reports it, because the clamp sits before
    /// the output meter and its over-0-dBFS count cannot see it. It counts the frames that would
    /// clip without the limiter (Main, Sub and trim boosts), whether or not the limiter is on.
    pub clamped_frames: u64,
    /// The output safety limiter ([`super::output_limiter`], `--legacy-output-limiter` turns it
    /// off). Default on. Never runs under [`Self::firmware_output`].
    pub limiter: bool,
    main_limiter: OutputLimiter,
    sub_limiter: OutputLimiter,
    /// The current frame is already in `clamped_frames` (Main counted it, Sub must not again).
    counted: bool,
}

impl Default for MasterBus {
    /// At 48 kHz; the engine uses [`MasterBus::new`].
    fn default() -> Self {
        Self::new(48_000.0)
    }
}

impl MasterBus {
    /// The bus of an engine running at `sample_rate` (the limiter's hold and release times).
    pub fn new(sample_rate: f32) -> Self {
        Self {
            compressor_amount: 0.25,
            master_iir_enabled: false,
            firmware_output: false,
            firmware_amount: None,
            iir: master_iir::MasterIir::new(),
            fw_compressor: None,
            env: 0.0,
            recon_lp_l: 0.0,
            recon_lp_r: 0.0,
            clamped_frames: 0,
            limiter: true,
            main_limiter: OutputLimiter::new(sample_rate),
            sub_limiter: OutputLimiter::new(sample_rate),
            counted: false,
        }
    }

    /// Replaces the peak-envelope compressor by the firmware gain computer (`None` restores it).
    ///
    /// Adds a latency of 4 frames and restarts the stage. The compressor context is ASSUMED apart
    /// from the algorithm (VERIFIED, see `fw_compressor`); `compressor_amount` is not used.
    ///
    /// Check: `matches_the_oracle_golden_vector_over_six_blocks`.
    pub fn set_fw_compressor(&mut self, comp: Option<FwCompressor>) {
        self.fw_compressor = comp.map(fw_stage::FwCompressorStage::new);
    }

    /// Switches to the firmware compressor with the `kCmpAmt` words for `compressor_amount`
    /// (`0..=1`, the preset field `raw7 / 127`): threshold `-36 v / 127`, makeup
    /// `1 + 5.72 (v / 127)^2`, captured attack and release pairs (`fw_map`, `fw_params`).
    /// Restarts the stage, latency 4 frames. Roles EMPIRICAL, slope ASSUMED.
    pub fn use_fw_compressor_amount(&mut self) {
        let ui = super::fw_map::unit_to_ui(self.compressor_amount);
        self.set_fw_compressor(Some(compressor_for_amount(ui)));
    }

    /// [`Self::use_fw_compressor_amount`] with the firmware row's gain-law words
    /// ([`super::fw_params::compressor_for_amount_row`], D187, default).
    pub fn use_fw_compressor_amount_row(&mut self) {
        let ui = super::fw_map::unit_to_ui(self.compressor_amount);
        self.set_fw_compressor(Some(super::fw_params::compressor_for_amount_row(ui)));
    }

    /// Turns the firmware master compressor on or off (`--firmware-master-compressor`).
    pub fn set_firmware_compressor_follow(&mut self, on: bool) {
        if !on {
            if self.firmware_amount.take().is_some() {
                self.fw_compressor = None;
            }
            return;
        }
        self.use_fw_compressor_amount_row();
        self.firmware_amount = Some(self.compressor_amount);
    }

    /// Processes the summed 7-layer stereo signal through the Master Compressor and DAC stage.
    pub fn process_frame(&mut self, frame: [f32; 2]) -> [f32; 2] {
        self.process_frame_trimmed(frame, [1.0; 2])
    }

    /// [`Self::process_frame`] for a pair whose outputs are multiplied by `trim` afterwards (the
    /// output trim, not applied here): the limiter keeps the trimmed result within full scale.
    pub fn process_frame_trimmed(&mut self, frame: [f32; 2], trim: [f32; 2]) -> [f32; 2] {
        let [l, r] = self.compress(frame);
        let [l, r] = if self.master_iir_enabled || self.firmware_output {
            self.iir.process_frame([l, r])
        } else {
            [l, r]
        };
        if self.firmware_output {
            self.counted = l.abs() > FIRMWARE_CLIP || r.abs() > FIRMWARE_CLIP;
            self.clamped_frames += u64::from(self.counted);
            return [l, r].map(|x| Self::hard_clip(x).clamp(-FIRMWARE_CLIP, FIRMWARE_CLIP));
        }
        self.clamp_and_reconstruct(l, r, trim.map(|t| t.max(1.0)))
    }

    /// The Sub pair (outputs 3-4), trimmed: its own limiter, or the hard clip before the trim when
    /// the limiter is off or under the firmware output. Call it after the Main pair of the frame.
    #[inline]
    pub fn sub_frame(&mut self, frame: [f32; 2], trim: [f32; 2]) -> [f32; 2] {
        let headroom = trim.map(|t| t.max(1.0));
        let limit = if self.firmware_output {
            FIRMWARE_CLIP
        } else {
            1.0
        };
        let over = frame[0].abs() * headroom[0] > limit || frame[1].abs() * headroom[1] > limit;
        if over && !self.counted {
            self.clamped_frames += 1;
        }
        let frame = if self.limiter && !self.firmware_output {
            // as `hard_clip`: a non-finite sample becomes 0
            let finite = frame.map(|x| if x.is_finite() { x } else { 0.0 });
            self.sub_limiter.process(finite, headroom)
        } else {
            self.sub_limiter.reset();
            frame
        };
        let out = frame.map(|x| self.sub_clip(x));
        [out[0] * trim[0], out[1] * trim[1]]
    }

    /// The compressor stage: the firmware gain computer when set, else the engine's peak
    /// compressor, which the firmware output path does not have.
    #[inline]
    fn compress(&mut self, [l, r]: [f32; 2]) -> [f32; 2] {
        if let Some(stage) = &mut self.fw_compressor {
            // a knob move glides through the stage's own smoother, as on the DSP
            if self
                .firmware_amount
                .is_some_and(|a| a != self.compressor_amount)
            {
                self.firmware_amount = Some(self.compressor_amount);
                let ui = super::fw_map::unit_to_ui(self.compressor_amount);
                set_compressor_amount(stage.compressor_mut(), ui, false);
            }
            return stage.process_frame([l, r]);
        }
        if self.firmware_output {
            return [l, r];
        }
        let peak = l.abs().max(r.abs());
        self.env = 0.99 * self.env + 0.01 * peak;

        let amt = self.compressor_amount.clamp(0.0, 1.0);
        let gain = if self.env > 0.5 {
            1.0 / (1.0 + amt * (self.env - 0.5) * 2.0)
        } else {
            1.0 + 0.15 * amt
        };
        [l * gain, r * gain]
    }

    /// Counts a frame that would clip (on either setting), limits it (when on), then the hard
    /// clamp at plus or minus 1.0 and the DAC stage. `headroom` is the trim boost per channel.
    #[inline]
    fn clamp_and_reconstruct(&mut self, l: f32, r: f32, headroom: [f32; 2]) -> [f32; 2] {
        self.counted = l.abs() * headroom[0] > 1.0 || r.abs() * headroom[1] > 1.0;
        self.clamped_frames += u64::from(self.counted);
        let [l, r] = if self.limiter {
            self.main_limiter.process([l, r], headroom)
        } else {
            self.main_limiter.reset();
            [l, r]
        };
        let out = self.reconstruct([l.clamp(-1.0, 1.0), r.clamp(-1.0, 1.0)]);
        if !self.limiter {
            return out;
        }
        // the DAC one-pole still carries samples from before a trim was raised
        [0, 1].map(|i| out[i].clamp(-1.0 / headroom[i], 1.0 / headroom[i]))
    }

    /// The Sub pairs' clip: [`Self::hard_clip`], at [`FIRMWARE_CLIP`] under the firmware output.
    #[inline]
    pub fn sub_clip(&self, x: f32) -> f32 {
        let limit = if self.firmware_output {
            FIRMWARE_CLIP
        } else {
            1.0
        };
        Self::hard_clip(x).clamp(-limit, limit)
    }

    /// Hard clip of the Sub pairs (outputs 3-4) at plus or minus 1.0, like the Main pair.
    ///
    /// VERIFIED: the firmware master stage (FX core 1 `0x12284C`) multiplies and `CLIP`s all eight
    /// output words `0xC04D8..0xC04E6` (four stereo pairs) and the DAC loop (`0x121321`, `LCNTR = 4`)
    /// clips all four pairs at 0.999, checked on the v1.68 image by `sharc-disasm` and
    /// `tools/fx_input_path.py dac --level 4.0` (`0x7FDF3B80`), see `docs/research/master-stage-clamp.md`.
    /// The constant 1.0 against 0.999 and the position of the trim are ASSUMED (D338).
    #[inline]
    pub fn hard_clip(x: f32) -> f32 {
        // The firmware FX input maps NaN and Inf to 0 before the master stage (D39).
        if x.is_finite() {
            x.clamp(-1.0, 1.0)
        } else {
            0.0
        }
    }

    /// Post-DAC Burr-Brown PCM1791A + NJM4580M stage:
    /// The hardware PCM1791A features a flat passband within +/-0.002 dB up to 21.8 kHz.
    /// A gentle 0.985 alpha preserves crisp treble (<0.15 dB roll-off at 20 kHz) without in-band damping.
    #[inline]
    fn reconstruct(&mut self, [cl, cr]: [f32; 2]) -> [f32; 2] {
        self.recon_lp_l += 0.985 * (cl - self.recon_lp_l);
        self.recon_lp_r += 0.985 * (cr - self.recon_lp_r);
        [self.recon_lp_l, self.recon_lp_r]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hard_clip_limits_to_full_scale_and_passes_the_rest() {
        assert_eq!(MasterBus::hard_clip(3.0), 1.0);
        assert_eq!(MasterBus::hard_clip(-2.5), -1.0);
        assert_eq!(MasterBus::hard_clip(0.25), 0.25);
        assert_eq!(MasterBus::hard_clip(f32::NAN), 0.0);
        assert_eq!(MasterBus::hard_clip(f32::INFINITY), 0.0);
    }

    fn drive(bus: &mut MasterBus) -> Vec<[f32; 2]> {
        (0..64)
            .map(|n| {
                let x = (n as f32 * 0.07).sin() * 0.4;
                bus.process_frame([x, -x])
            })
            .collect()
    }

    #[test]
    fn frames_over_full_scale_are_clamped_and_counted_without_changing_the_output() {
        let mut bus = MasterBus::default();
        let quiet = bus.process_frame([0.2, -0.2]);
        assert_eq!(bus.clamped_frames, 0);
        assert!(quiet[0].abs() < 1.0);
        // A sustained +3.0 / -2.0 bus: every frame is clamped (and counted), the output stays inside.
        let mut peak = 0.0f32;
        for _ in 0..200 {
            let [l, r] = bus.process_frame([3.0, -2.0]);
            peak = peak.max(l.abs()).max(r.abs());
        }
        assert_eq!(bus.clamped_frames, 200);
        assert!(peak <= 1.0 && peak > 0.9, "{peak}");
        // Fw compressor path counts too.
        let mut fw = MasterBus::default();
        fw.set_fw_compressor(Some(FwCompressor::new()));
        for _ in 0..64 {
            fw.process_frame([5.0, 5.0]);
        }
        assert!(fw.clamped_frames > 0);
    }

    #[test]
    fn default_master_bus_passes_finite_audio() {
        let mut bus = MasterBus::default();
        for n in 0..512 {
            let x = (n as f32 * 0.03).sin() * 0.5;
            let [l, r] = bus.process_frame([x, x]);
            assert!(l.is_finite() && r.is_finite());
        }
    }

    #[test]
    fn firmware_compressor_is_opt_in_delays_four_frames_and_none_restores_the_default() {
        let mut plain = MasterBus::default();
        let reference = drive(&mut plain);
        let mut toggled = MasterBus::default();
        toggled.set_fw_compressor(Some(FwCompressor::new()));
        toggled.set_fw_compressor(None);
        assert_eq!(
            drive(&mut toggled),
            reference,
            "None restores the default path"
        );
        let mut fw = MasterBus::default();
        fw.set_fw_compressor(Some(FwCompressor::new()));
        let out = drive(&mut fw);
        assert!(out.iter().all(|f| f[0].is_finite() && f[1].is_finite()));
        assert!(
            out[..4].iter().all(|f| f[0].abs() < 1e-3),
            "first block is silent"
        );
        assert!(
            out[20][0].abs() > 0.01,
            "audio passes after the first block"
        );
    }

    #[test]
    fn amount_wiring_is_finite_silent_for_silence_and_stable_at_full_scale() {
        for amount in [0.0, 0.25, 0.75, 1.0] {
            let mut bus = MasterBus {
                compressor_amount: amount,
                ..MasterBus::default()
            };
            bus.use_fw_compressor_amount();
            for _ in 0..2000 {
                let [l, r] = bus.process_frame([0.0, 0.0]);
                assert!(l == 0.0 && r == 0.0, "silence in, silence out");
            }
            for n in 0..48_000 {
                let x = (n as f32 * 0.05).sin() * if n % 9000 < 4500 { 1.0 } else { 0.01 };
                let [l, r] = bus.process_frame([x, -x]);
                assert!(l.is_finite() && r.is_finite() && l.abs() <= 1.0 && r.abs() <= 1.0);
                assert!(l == 0.0 || l.abs() > 1e-30, "no denormals at {n}");
            }
        }
    }

    #[test]
    fn amount_zero_is_transparent_apart_from_the_block_delay_and_dac_filter() {
        let mut bus = MasterBus {
            compressor_amount: 0.0,
            ..MasterBus::default()
        };
        bus.use_fw_compressor_amount();
        let out = drive(&mut bus);
        let mut plain = MasterBus {
            compressor_amount: 0.0,
            ..MasterBus::default()
        };
        let reference = drive(&mut plain);
        for (n, (got, want)) in out[8..60].iter().zip(&reference[4..56]).enumerate() {
            assert!(
                (got[0] - want[0]).abs() < 2e-3,
                "frame {}: {} vs {}",
                n + 8,
                got[0],
                want[0]
            );
        }
    }

    fn sine(bus: &mut MasterBus, level: f32) -> Vec<[f32; 2]> {
        (0..4000)
            .map(|n| {
                let x = (n as f32 * 0.07).sin() * level;
                bus.process_frame([x, -x])
            })
            .collect()
    }

    fn peak(out: &[[f32; 2]]) -> f32 {
        out[2000..].iter().fold(0.0, |m, f| m.max(f[0].abs()))
    }

    #[test]
    fn firmware_output_has_no_engine_compressor_and_clips_at_0999() {
        let mut fw = MasterBus {
            compressor_amount: 1.0,
            firmware_output: true,
            ..MasterBus::default()
        };
        let mut plain = MasterBus {
            compressor_amount: 1.0,
            ..MasterBus::default()
        };
        // below the knee the default lifts by 1.15, the firmware path is unity
        assert!((peak(&sine(&mut fw, 0.4)) - 0.4).abs() < 0.004);
        assert!(peak(&sine(&mut plain, 0.4)) > 0.45);
        assert_eq!(peak(&sine(&mut fw, 3.0)), FIRMWARE_CLIP);
        assert!(fw.clamped_frames > 0);
        assert_eq!(fw.sub_clip(3.0), FIRMWARE_CLIP);
        assert_eq!(MasterBus::default().sub_clip(3.0), 1.0);
        assert_eq!(fw.sub_clip(f32::NAN), 0.0);
    }

    #[test]
    fn firmware_compressor_follows_the_amount_and_off_restores_the_default() {
        // limiter off: the compressor makeup goes over full scale and its release would linger
        let mut bus = MasterBus {
            compressor_amount: 0.0,
            limiter: false,
            ..MasterBus::default()
        };
        bus.set_firmware_compressor_follow(true);
        let open = peak(&sine(&mut bus, 0.5));
        bus.compressor_amount = 1.0;
        sine(&mut bus, 0.5);
        let shut = peak(&sine(&mut bus, 0.5));
        assert!(shut < 0.8 * open, "{shut} vs {open}");
        bus.set_firmware_compressor_follow(false);
        let mut plain = MasterBus {
            compressor_amount: 1.0,
            ..MasterBus::default()
        };
        assert!((peak(&sine(&mut bus, 0.3)) - peak(&sine(&mut plain, 0.3))).abs() < 1e-3);
    }

    fn program(n: usize, level: f32) -> [f32; 2] {
        let x = (n as f32 * 0.031).sin() * level;
        [x, -0.7 * x]
    }

    #[test]
    fn limiter_is_bit_identical_to_the_hard_clamp_below_full_scale() {
        let (mut on, mut off) = (MasterBus::default(), MasterBus::default());
        off.limiter = false;
        // loud, never over: the compressor's 1.15 lift stays under 1.0
        for n in 0..48_000 {
            let f = program(n, 0.8);
            assert_eq!(
                on.process_frame(f).map(f32::to_bits),
                off.process_frame(f).map(f32::to_bits),
                "frame {n}"
            );
            let sub = [f[0] * 1.2, f[1]];
            assert_eq!(on.sub_frame(sub, [1.0; 2]), off.sub_frame(sub, [1.0; 2]));
        }
        assert_eq!(on.clamped_frames, 0);
    }

    #[test]
    fn limiter_never_exceeds_full_scale_and_counts_like_the_clamp() {
        let (mut on, mut off) = (MasterBus::default(), MasterBus::default());
        off.limiter = false;
        for n in 0..48_000 {
            let f = program(n, 3.0);
            let [l, r] = on.process_frame(f);
            off.process_frame(f);
            assert!(l.abs() <= 1.0 && r.abs() <= 1.0, "frame {n}");
            let [a, b] = on.sub_frame([4.0 * f[0], f32::NAN], [1.0; 2]);
            off.sub_frame([4.0 * f[0], f32::NAN], [1.0; 2]);
            assert!(a.abs() <= 1.0 && b == 0.0, "sub frame {n}");
        }
        assert!(on.clamped_frames > 1000);
        assert_eq!(
            on.clamped_frames, off.clamped_frames,
            "the cause stays visible"
        );
    }

    #[test]
    fn a_trim_boost_stays_within_full_scale() {
        let trim = [4.0, 1.0];
        let mut bus = MasterBus::default();
        for n in 0..48_000 {
            let f = program(n, 0.6);
            let [l, r] = bus.process_frame_trimmed(f, trim);
            assert!((l * trim[0]).abs() <= 1.000_001 && (r * trim[1]).abs() <= 1.0);
            let sub = bus.sub_frame(f, trim);
            assert!(
                sub[0].abs() <= 1.0 && sub[1].abs() <= 1.0,
                "frame {n}: {sub:?}"
            );
        }
        assert!(bus.clamped_frames > 0);
    }

    #[test]
    fn the_firmware_output_ignores_the_limiter() {
        let new = |limiter| MasterBus {
            firmware_output: true,
            limiter,
            ..MasterBus::default()
        };
        let (mut on, mut off) = (new(true), new(false));
        for n in 0..4800 {
            let f = program(n, 3.0);
            assert_eq!(on.process_frame(f), off.process_frame(f));
            assert_eq!(on.sub_frame(f, [1.0; 2]), off.sub_frame(f, [1.0; 2]));
        }
        assert_eq!(
            on.sub_frame([3.0, -3.0], [1.0; 2]),
            [FIRMWARE_CLIP, -FIRMWARE_CLIP]
        );
    }

    #[test]
    fn a_trim_raised_during_audio_stays_within_full_scale() {
        let mut bus = MasterBus {
            compressor_amount: 0.0,
            ..MasterBus::default()
        };
        for _ in 0..64 {
            bus.process_frame([0.8, 0.8]);
        }
        let trim = [3.981, 1.0];
        let [l, r] = bus.process_frame_trimmed([0.8, 0.8], trim);
        assert!(l * trim[0] <= 1.000_001, "{}", l * trim[0]);
        assert!(
            r > 0.7,
            "the shared gain only starts to fall, no clamp on this side: {r}"
        );
    }

    #[test]
    fn a_trim_boost_is_counted_with_the_limiter_on_or_off() {
        for limiter in [false, true] {
            let mut bus = MasterBus {
                compressor_amount: 0.0,
                limiter,
                ..MasterBus::default()
            };
            bus.process_frame_trimmed([0.4, 0.4], [3.981, 3.981]);
            bus.sub_frame([0.4, 0.4], [3.981, 3.981]);
            assert_eq!(bus.clamped_frames, 1, "limiter {limiter}: one frame, once");
            bus.process_frame([0.1, 0.1]);
            bus.sub_frame([0.4, 0.0], [3.981, 1.0]);
            assert_eq!(
                bus.clamped_frames, 2,
                "limiter {limiter}: the Sub pair alone"
            );
        }
    }

    #[test]
    fn switching_the_limiter_back_on_does_not_revive_an_old_peak() {
        let mut bus = MasterBus::default();
        for _ in 0..480 {
            bus.process_frame([4.0, 4.0]);
            bus.sub_frame([4.0, 4.0], [1.0; 2]);
        }
        bus.limiter = false;
        bus.process_frame([0.1, 0.1]);
        bus.sub_frame([0.1, 0.1], [1.0; 2]);
        bus.limiter = true;
        assert_eq!(bus.sub_frame([0.5, 0.5], [1.0; 2]), [0.5, 0.5]);
        let mut fresh = MasterBus {
            limiter: false,
            ..bus
        };
        assert_eq!(
            bus.process_frame([0.5, 0.5]),
            fresh.process_frame([0.5, 0.5])
        );
    }
    #[test]
    fn the_clip_is_the_immediate_of_the_dac_loop() {
        let want = super::super::fw_params::fx_verified_words::word("master_clip");
        assert_eq!(FIRMWARE_CLIP.to_bits(), want);
    }
}

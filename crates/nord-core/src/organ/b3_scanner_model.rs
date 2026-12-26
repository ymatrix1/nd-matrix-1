//! The firmware vibrato / chorus scanner on the default B3 sum, without the processor stage
//! (opt-in, `--b3-scanner-only on`, D22).
//!
//! Spec: `docs/specs/organ-engine.md` section 3.1.9, research
//! `docs/research/organ-b3-scanner-only.md`.
//!
//! The default B3 drawbar sum already carries the processor's time invariant response (the B3
//! tail table); what it lacks is the time variant part, the scanner. This runs only the scanner
//! sections of processor `0x121E2B` (`b3_bass_fw::native::scanner_only`: LFO rows, lattice line,
//! taps, biquads, crossfade), with the words of the program's type from the user's OS update file
//! ([`super::b3_scanner`], D128), and feeds them the drawbar sum in place of the processor's ring
//! sum. Percussion and key click stay outside, as in the processor. With vibrato off the model is
//! not run and the output is the default B3.
//!
//! The sections run at the DSP frame rate; another host rate is converted both ways by cubic
//! Hermite, `2 + 2 r` DSP samples late (`r` = DSP rate / host rate; about 0.1 ms).
//!
//! ASSUMED: the order. The instrument runs the scanner before the time invariant part; here it
//! runs after it. The response is smooth against the scanner's few Hz of pitch swing.
//!
//! Real-time safety: built at setup; `process` allocates nothing and reads no file.

use super::b3_bass_fw::{BassImage, Machine, ScanPtr, B3_INSTALL_DELTA};
use super::b3_bass_stage::cubic;
use super::b3_scanner::{self, ScannerTables};
use super::farfisa_wheels::DSP_FRAME_RATE;
use super::{OrganLayer, OrganModel};

/// Host samples kept for the input conversion (a power of two, enough for `r >= 0.25`).
const INPUT: usize = 64;

/// The scanner sections, their words and the two rate converters.
#[derive(Debug, Clone)]
pub(super) struct B3ScanModel {
    machine: Machine,
    ptr: ScanPtr,
    tables: ScannerTables,
    /// Vibrato type the words are written for.
    kind: Option<u8>,
    /// Frames since setup: the LFO rows advance once per two (one processor call).
    frames: u64,
    rate: Converter,
}

impl B3ScanModel {
    /// The model of the image (setup time: allocates). `None`: the image's routines are not the
    /// ones the sections were written from.
    pub(super) fn new(image: &BassImage) -> Option<Self> {
        let mut machine = Machine::new();
        machine.load_image(&image.csv);
        machine.load_image(B3_INSTALL_DELTA);
        machine.set_programs(Some(&image.gen), &image.b3);
        machine.enable_native();
        machine.set_native_fast(true);
        let ptr = machine.scan_setup()?;
        Some(Self {
            machine,
            ptr,
            tables: image.scanner.clone(),
            kind: None,
            frames: 0,
            rate: Converter::default(),
        })
    }

    /// A model on an empty machine, for tests of where the model goes (it is never run).
    #[cfg(test)]
    pub(super) fn synthetic() -> Self {
        Self {
            machine: Machine::new(),
            ptr: ScanPtr::default(),
            tables: ScannerTables::synthetic(),
            kind: None,
            frames: 0,
            rate: Converter::default(),
        }
    }

    /// Writes the words of vibrato type `kind` (`0..=5`); cheap when nothing changed.
    fn set_type(&mut self, kind: u8) {
        if self.kind != Some(kind) {
            self.kind = Some(kind);
            b3_scanner::write_words(&mut self.machine, &self.tables, Some(kind));
        }
    }

    /// One sample at the host rate.
    pub(super) fn process(&mut self, x: f32, kind: u8, sample_rate: f32) -> f32 {
        self.set_type(kind);
        let ratio = DSP_FRAME_RATE / f64::from(sample_rate);
        if (ratio - 1.0).abs() < 1e-6 {
            return self.frame(x);
        }
        let (rate, frames, machine, ptr) = (
            &mut self.rate,
            &mut self.frames,
            &mut self.machine,
            self.ptr,
        );
        rate.process(x, ratio, |u| step(machine, ptr, frames, u))
    }

    /// One frame at the DSP rate.
    fn frame(&mut self, x: f32) -> f32 {
        step(&mut self.machine, self.ptr, &mut self.frames, x)
    }
}

/// One scanner frame; the LFO rows advance once per two (one processor call).
fn step(machine: &mut Machine, ptr: ScanPtr, frames: &mut u64, x: f32) -> f32 {
    if (*frames).is_multiple_of(2) {
        machine.scan_lfo();
    }
    *frames += 1;
    machine.scan_frame(ptr, x)
}

/// Host rate to DSP rate and back around a per sample function, both ways cubic Hermite.
#[derive(Debug, Clone)]
struct Converter {
    input: [f32; INPUT],
    /// Host samples taken.
    taken: u64,
    /// DSP samples made.
    made: u64,
    out: [f32; 4],
}

impl Default for Converter {
    fn default() -> Self {
        Self {
            input: [0.0; INPUT],
            taken: 0,
            made: 0,
            out: [0.0; 4],
        }
    }
}

impl Converter {
    /// Takes one host sample and returns one; `ratio` is DSP rate over host rate, `inner` runs
    /// once per DSP sample.
    fn process(&mut self, x: f32, ratio: f64, mut inner: impl FnMut(f32) -> f32) -> f32 {
        self.input[self.taken as usize % INPUT] = x;
        let now = self.taken as f64 * ratio - (2.0 + 2.0 * ratio);
        self.taken += 1;
        if now < 0.0 {
            return 0.0;
        }
        while self.made <= now as u64 + 2 {
            let at = self.made as f64 / ratio;
            let i = at as u64;
            // sample -1 is the silence before the first one
            let h: [f32; 4] = std::array::from_fn(|k| {
                (i + k as u64)
                    .checked_sub(1)
                    .map_or(0.0, |j| self.input[j as usize % INPUT])
            });
            let y = inner(cubic(&h, (at - i as f64) as f32));
            self.out = [self.out[1], self.out[2], self.out[3], y];
            self.made += 1;
        }
        cubic(&self.out, now.fract() as f32)
    }
}

impl OrganLayer {
    /// Switches the firmware scanner on the default B3 sum (setup time: builds the model on first
    /// use). Needs the user's OS update file (`NS4_WAVE_TABLES` or the saved app setting, D128);
    /// without it the native scanner model keeps playing.
    pub fn set_b3_scanner_only(&mut self, on: bool) {
        if on && self.b3_scan.is_none() {
            self.b3_scan = self.parts.b3_scan.take();
        }
        let image = if on && self.b3_scan.is_none() && self.parts.may_load() {
            super::b3_bass_fw::from_env().ok().flatten()
        } else {
            None
        };
        self.set_b3_scanner_only_with(on, image.as_deref());
    }

    /// [`Self::set_b3_scanner_only`] with an explicit image (`None`: no OS update file).
    pub(super) fn set_b3_scanner_only_with(&mut self, on: bool, image: Option<&BassImage>) {
        self.b3_scanner_only = on;
        if on && self.b3_scan.is_none() {
            self.b3_scan = image.and_then(B3ScanModel::new).map(Box::new);
        }
    }

    /// Whether the scanner-only model is chosen (`--b3-scanner-only on`).
    pub fn b3_scanner_only_on(&self) -> bool {
        self.b3_scanner_only
    }

    /// The type the model runs for, when it stands in for the native scanner: the switch on, the
    /// model built, a B3 drawbar sum without the processor stage, and vibrato on.
    pub(super) fn b3_scan_type(&self) -> Option<u8> {
        let wanted = self.b3_scanner_only
            && self.b3_scan.is_some()
            && self.model == OrganModel::B3
            && self.b3_weights_active()
            && !self.b3_fw_active();
        if wanted {
            b3_scanner::type_of(self.scanner_mode)
        } else {
            None
        }
    }

    /// The drawbar sum `x` through the model (`x` itself when it does not stand in).
    pub(super) fn b3_scan(&mut self, x: f32) -> f32 {
        let (Some(kind), fs) = (self.b3_scan_type(), self.sample_rate) else {
            return x;
        };
        self.b3_scan.as_mut().map_or(x, |m| m.process(x, kind, fs))
    }
}

#[cfg(test)]
#[path = "b3_scanner_model_tests.rs"]
mod tests;

#[cfg(test)]
mod converter_tests {
    use super::*;

    #[test]
    fn a_pass_through_keeps_a_tone_within_a_tenth_of_a_db_and_runs_at_the_dsp_rate() {
        for rate in [44_100.0f64, 48_000.0, 96_000.0, 192_000.0] {
            let ratio = DSP_FRAME_RATE / rate;
            let (mut c, mut runs) = (Converter::default(), 0u64);
            let n = rate as usize;
            let tone = |t: f64| (std::f64::consts::TAU * 1_000.0 * t).sin() as f32;
            let y: Vec<f32> = (0..n)
                .map(|k| {
                    c.process(tone(k as f64 / rate), ratio, |u| {
                        runs += 1;
                        u
                    })
                })
                .collect();
            let rms = |x: &[f32]| (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt();
            let gain = 20.0 * (rms(&y[n / 2..]) / std::f32::consts::FRAC_1_SQRT_2).log10();
            assert!(gain.abs() < 0.1, "{rate}: {gain} dB");
            assert!((runs as f64 / DSP_FRAME_RATE - 1.0).abs() < 0.001, "{runs}");
        }
    }
}

//! Firmware WAVE bank (kOscBank 3, Core2 stage `0x1247B6`) as an opt-in model.
//!
//! Spec: `docs/specs/synth-engine.md` section 4.3; evidence `docs/research/synth-stage-models-13.md`;
//! bit-exact Python model `tools/synth_stage_wave.py` (320 of 320 oracle words).
//!
//! The stage is the two-oscillator sibling of SUPER 2..4 ([`super::fw_super2`]): the same band
//! row, 6-word buffer, 512-phase 8-tap FIR, `a a b b` hold and three-biquad output, with two
//! oscillators instead of four voices. It reads the table at `DM(0xC15A5)`; the ARM fills that
//! slot with the selected wave of the 46-record registry in the OS image (table id = wave id).
//! The P words (ratios, weights, gain) come from the LLE per Unison setting (`fw_wave_words.rs`,
//! VERIFIED). The table selection and content stay open (OQ22): the LLE table of a program is 7 to
//! 15 times longer than the registry record of the same wave id (`docs/research/wave-lle-p-words.md`).

mod rate;

pub use rate::wave_bank_sample;

use super::fw_stages::fade;
use std::sync::OnceLock;

use super::fw_super2::{band_index, prepare, tables, voice_value, Super24Tables};
use super::fw_wave_words::WaveWords;

/// VERIFIED (listing `0x248F6C..0x248F7A`): the pitch word is clipped to this before use,
/// checked by `the_pitch_clip_is_the_listing_word`.
const PITCH_CLIP: f32 = 0.5;

/// State of one WAVE bank voice oscillator (no heap).
#[derive(Debug, Clone, Copy, Default)]
pub struct WaveBankState {
    /// Oscillator phases (2^32 = one cycle).
    pub phase: [u32; 2],
    /// Lane y oscillator phases (the cross weights mix them into lane x).
    pub phase_y: [u32; 2],
    /// The mixed value held for two output samples.
    pub held: f32,
    /// Second sample of the hold.
    pub second: bool,
    /// Biquad states `s1, s2` of the three sections.
    pub bq: [f32; 6],
    /// Lane y of the held value.
    pub held_y: f32,
    /// Lane y biquad states.
    pub bq_y: [f32; 6],
    /// Resampler to the host rate ([`wave_bank_sample`]): the last two stage samples.
    pub out: [[f32; 2]; 2],
    /// Resampler position between `out[0]` and `out[1]`, in stage samples.
    pub pos: f32,
}

/// Parses the tables before the first rendered sample (allocation outside the audio thread).
pub fn prepare_wave_bank() {
    prepare();
}

static WAVES: OnceLock<Vec<Super24Tables>> = OnceLock::new();

/// Installs the 46 tables read from the user's OS image (`fw_wave_tables`); once per process.
pub fn install_wave_tables(t: Vec<Super24Tables>) -> bool {
    WAVES.set(t).is_ok()
}

/// Whether the user's tables are installed (`install_wave_tables` ran): the plugin enables the
/// WAVE stage only then, so a host without the OS image keeps the placeholder path.
pub fn wave_tables_installed() -> bool {
    WAVES.get().is_some()
}

/// The table of wave id `id`: the installed one, else the boot table (wave id 0, `Second`).
pub fn wave_table(id: usize) -> &'static Super24Tables {
    WAVES.get().and_then(|t| t.get(id)).unwrap_or_else(tables)
}

/// One sample of the stage at its own rate: `dt` is in cycles per stage sample, `i_sy` in cycles
/// per SY frame.
fn wave_stage_sample(
    st: &mut WaveBankState,
    t: &Super24Tables,
    w: &WaveWords,
    dt: f32,
    i_sy: f32,
) -> [f32; 2] {
    if !st.second {
        let f = (2.0 * i_sy).min(PITCH_CLIP);
        let idx = band_index(f).min(t.rows.len() / 4 - 1);
        let (offset, count) = (t.rows[4 * idx] as usize, t.rows[4 * idx + 1] as usize);
        let mut sum = [0.0f32; 2];
        // two output samples per held value: the phase advances by twice the sample step
        let adv = |ph: &mut u32, rho: f32| {
            let step = 2.0 * dt * rho;
            *ph = ph.wrapping_add((step.fract() as f64 * 4_294_967_296.0) as u64 as u32);
            voice_value(t, *ph, offset, count)
        };
        for j in 0..2 {
            let x = adv(&mut st.phase[j], w.ratios[j][0]);
            let y = adv(&mut st.phase_y[j], w.ratios[j][1]);
            sum[0] += w.own[j] * x + w.cross[j] * y;
            sum[1] += w.own_y[j] * y + w.cross_y[j] * x;
        }
        let g = w.gain * fade(2.0 * i_sy);
        (st.held, st.held_y) = (sum[0] * g, sum[1] * g);
    }
    st.second = !st.second;
    [
        biquads(&t.lattice, &mut st.bq, st.held),
        biquads(&t.lattice, &mut st.bq_y, st.held_y),
    ]
}

/// The three output biquads of one lane.
#[inline]
fn biquads(c: &[f32; 5], state: &mut [f32; 6], mut x: f32) -> f32 {
    for n in 0..3 {
        let (s1, s2) = (state[2 * n], state[2 * n + 1]);
        let y = c[0] * x + s1;
        state[2 * n] = c[1] * x + s2 - c[3] * y;
        state[2 * n + 1] = c[2] * x - c[4] * y;
        x = y;
    }
    x
}

#[cfg(test)]
mod tests {
    use super::super::fw_wave_words::WAVE_WORDS;
    use super::*;

    fn run(dt: f32, i_sy: f32, n: usize) -> Vec<f32> {
        prepare_wave_bank();
        let mut st = WaveBankState::default();
        (0..n)
            .map(|_| wave_bank_sample(&mut st, tables(), &WAVE_WORDS[0], dt, i_sy)[0])
            .collect()
    }

    #[test]
    fn the_installed_flag_answers_without_installing() {
        // The process-wide `OnceLock` may already hold tables from another test: the flag only
        // reports, and `wave_table` always answers.
        let _ = wave_tables_installed();
        assert!(wave_table(0).rows.len() >= 4);
    }

    #[test]
    fn the_stage_is_finite_bounded_deterministic_and_pitched() {
        let (dt, i_sy) = (220.0 / 48_000.0, 220.0 / 43_402.34);
        let a = run(dt, i_sy, 4000);
        let b = run(dt, i_sy, 4000);
        assert!(a.iter().all(|x| x.is_finite() && x.abs() < 8.0));
        assert_eq!(
            a.iter().map(|x| x.to_bits()).collect::<Vec<_>>(),
            b.iter().map(|x| x.to_bits()).collect::<Vec<_>>()
        );
        let rms = (a.iter().map(|x| x * x).sum::<f32>() / a.len() as f32).sqrt();
        assert!(rms > 1e-3, "silent: {rms}");
        let crossings = a[1000..]
            .windows(2)
            .filter(|w| w[0] < 0.0 && w[1] >= 0.0)
            .count() as f32;
        let cycles = 3000.0 * 220.0 / 48_000.0;
        assert!(
            crossings >= 0.8 * cycles && crossings <= 2.3 * cycles,
            "{crossings}"
        );
    }

    #[test]
    fn the_output_holds_each_value_for_two_samples_before_the_biquads() {
        // with the biquads at rest the hold shows as equal increments of the input: the first two
        // outputs are `b0 x` and `b0 x + s1` of the same held value
        prepare_wave_bank();
        let mut st = WaveBankState::default();
        let _ = wave_stage_sample(&mut st, tables(), &WAVE_WORDS[0], 0.004, 0.005);
        let held = st.held;
        assert!(st.second);
        let _ = wave_stage_sample(&mut st, tables(), &WAVE_WORDS[0], 0.004, 0.005);
        assert_eq!(st.held.to_bits(), held.to_bits());
        assert!(!st.second);
    }

    #[test]
    fn the_phase_advances_by_two_samples_per_held_value() {
        prepare_wave_bank();
        let mut st = WaveBankState::default();
        let dt = 0.01;
        let _ = wave_stage_sample(&mut st, tables(), &WAVE_WORDS[0], dt, 0.005);
        let want = (2.0 * dt * 4_294_967_296.0) as u32;
        assert!(st.phase[0].abs_diff(want) <= 4_096, "{}", st.phase[0]);
        assert_eq!(st.phase[0], st.phase[1]);
    }

    #[test]
    fn the_flag_switches_wavetable_layers_to_the_stage() {
        use super::super::{SynthChain, SynthLayer, SynthOscMode};
        let render = |flag: bool| -> Vec<u32> {
            let mut s = SynthLayer::new(48_000.0);
            s.chain = SynthChain::FirmwareStrip;
            s.filter_on = false;
            s.osc_mode = SynthOscMode::Wavetable;
            s.wave_bank = flag;
            prepare_wave_bank();
            s.note_on(60, 127);
            (0..6000).map(|_| s.render_frame()[0].to_bits()).collect()
        };
        let (off, on) = (render(false), render(true));
        assert_ne!(off, on, "the flag must change the oscillator");
        assert_eq!(on, render(true), "deterministic");
        assert!(on.iter().any(|b| f32::from_bits(*b).abs() > 1e-4), "silent");
    }

    #[test]
    fn a_higher_pitch_changes_the_band_and_stays_bounded() {
        let lo = run(100.0 / 48_000.0, 100.0 / 43_402.34, 2000);
        let hi = run(3000.0 / 48_000.0, 3000.0 / 43_402.34, 2000);
        assert!(hi.iter().all(|x| x.is_finite() && x.abs() < 8.0));
        assert_ne!(lo[1500].to_bits(), hi[1500].to_bits());
    }

    #[test]
    fn the_pitch_clip_is_the_listing_word() {
        super::super::tests_image::for_each_image(|img| {
            assert_eq!(img.imm(0x248F70), PITCH_CLIP.to_bits());
            assert!(img.insn(0x248F76).contains("CLIP"));
        });
    }

    #[test]
    fn the_pitch_clip_is_the_immediate_of_the_stage() {
        // `R5 = 0x3F000000` at `0x248F70` of the PNO core 2 image, ahead of `F4 = CLIP F4 BY F5`
        // (`sharc-disasm IMAGE 0x248f6c 0x248f7a`). Runs only with the OS v1.66 update file.
        let Ok(path) = std::env::var("NS4_WAVE_TABLES") else {
            nord_testskip::skip("needs the OS update file (NS4_WAVE_TABLES)");
            return;
        };
        let path = std::path::Path::new(&path);
        let (code, os) = crate::dsp_image::bank0_code_and_version(path).unwrap();
        if os != Some(166) {
            nord_testskip::skip("NS4_WAVE_TABLES does not name the v1.66 update file");
            return;
        }
        let pno = crate::dsp_image::image_of(&code, crate::dsp_image::PNO).unwrap();
        let sram = crate::dsp_image::ldr::core_sram(pno, 1).unwrap();
        // the immediate follows the 16-bit opcode parcel: high half, then low half
        let parcel =
            |k: usize| u16::from_le_bytes([sram[0x24_8F70 + 2 * k], sram[0x24_8F71 + 2 * k]]);
        let imm = (u32::from(parcel(1)) << 16) | u32::from(parcel(2));
        assert_eq!(f32::from_bits(imm), PITCH_CLIP);
    }
}

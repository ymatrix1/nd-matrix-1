//! Hammond scanner vibrato / chorus and the shared interpolated ring-buffer read.
//!
//! Spec: `docs/specs/organ-engine.md` section 5. Rate, depths, chorus mix and delay line are
//! ASSUMED; this is our own model and the default. The firmware's B3 scanner is programmed per
//! type and runs in the processor stage with `--b3-scanner on` ([`super::b3_scanner`],
//! `docs/research/organ-scanner-firmware.md`). A recording of V1..C3 on the instrument is needed
//! before a default changes (`docs/research/organ-bleed-click.md`).

use super::types::SCANNER_BUFFER_SIZE;
use super::{OrganLayer, OrganModel, ScannerMode, ToneWheelSource, VibratoLink};
use crate::exact_round::floor;
use crate::phase_wrap::wrap_pos;
use std::f32::consts::TAU;

impl OrganLayer {
    /// Reads a linearly interpolated delayed sample from a circular ring buffer.
    #[inline]
    pub(super) fn read_ring_interpolated(buf: &[f32], write_idx: usize, delay_samples: f32) -> f32 {
        let cap = buf.len();
        let d = delay_samples.clamp(0.0, (cap - 2) as f32);
        let read_pos = wrap_pos(write_idx as f32 - d + cap as f32, cap as f32);
        let whole = floor(read_pos);
        let idx0 = (whole as usize) % cap;
        let idx1 = (idx0 + 1) % cap;
        let frac = read_pos - whole;
        buf[idx0] * (1.0 - frac) + buf[idx1] * frac
    }

    /// Processes Hammond 6.85 Hz LC Scanner Vibrato / Chorus (`V1..V3`, `C1..C3`).
    pub(super) fn process_scanner(&mut self, dry: f32, inv_fs: f32) -> f32 {
        if self.scanner_mode == ScannerMode::Off {
            return dry;
        }
        let (depth_ms, mix_wet) = match self.scanner_mode {
            ScannerMode::Off => (0.0, 0.0),
            ScannerMode::V1 => (0.75, 1.0),
            ScannerMode::V2 => (1.50, 1.0),
            ScannerMode::V3 => (2.50, 1.0),
            ScannerMode::C1 => (0.75, 0.5),
            ScannerMode::C2 => (1.50, 0.5),
            ScannerMode::C3 => (2.50, 0.5),
        };

        self.scanner_phase = wrap_pos(self.scanner_phase + TAU * 6.85 * inv_fs, TAU);
        let mod_delay_samples =
            (depth_ms * 0.001 * self.sample_rate) * (0.5 + 0.5 * self.scanner_phase.sin());

        self.scanner_buffer[self.scanner_write_idx] = dry;
        let delayed = Self::read_ring_interpolated(
            self.scanner_buffer.as_ref(),
            self.scanner_write_idx,
            mod_delay_samples,
        );
        self.scanner_write_idx = (self.scanner_write_idx + 1) % SCANNER_BUFFER_SIZE;

        (1.0 - mix_wet) * dry + mix_wet * delayed
    }
}

impl OrganLayer {
    /// Switches the firmware's Pipe vibrato / chorus (`--pipe-vibrato on`): a `Pipe` layer on the
    /// oscillator bank takes it from the bank's detuned copies only and skips our scanner model.
    pub fn set_pipe_vibrato(&mut self, on: bool) {
        self.pipe_vibrato = on;
    }

    /// Whether the switch of [`Self::set_pipe_vibrato`] is on.
    pub fn pipe_vibrato_on(&self) -> bool {
        self.pipe_vibrato
    }

    /// `true` when the bank is the whole Pipe vibrato / chorus of this layer.
    ///
    /// ASSUMED (listing read, no repeatable check): the organ apply passes the vibrato enable to the
    /// bank programming
    /// (`0xC022D9F0`, detuned copies) and the Pipe path has no stage behind the mix stage
    /// (`docs/research/pipe-video-gap.md`, "Post stage"). The scanner the default adds on top is
    /// ours (ASSUMED).
    pub(super) fn pipe_bank_vibrato(&self) -> bool {
        self.pipe_vibrato
            && matches!(self.model, OrganModel::Pipe1 | OrganModel::Pipe2)
            && self.effective_tone_source() == ToneWheelSource::Firmware
            && self.vibrato_link == VibratoLink::Firmware
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pipe_switch_drops_the_scanner_only_where_the_bank_does_the_vibrato() {
        let mut o = OrganLayer::new(48_000.0);
        o.model = OrganModel::Pipe1;
        assert!(!o.pipe_bank_vibrato(), "off by default");
        o.set_pipe_vibrato(true);
        assert!(o.pipe_bank_vibrato());
        o.vibrato_link = VibratoLink::Manual;
        assert!(!o.pipe_bank_vibrato(), "the manual link keeps the scanner");
        o.vibrato_link = VibratoLink::Firmware;
        o.tonewheel_source = ToneWheelSource::Legacy;
        assert!(!o.pipe_bank_vibrato(), "no bank");
        o.tonewheel_source = ToneWheelSource::ModelDefault;
        o.model = OrganModel::B3;
        assert!(!o.pipe_bank_vibrato());
    }

    #[test]
    fn a_pipe_chorus_without_the_scanner_still_beats() {
        let render = |pipe: bool, mode: ScannerMode| {
            let mut o = OrganLayer::new(48_000.0);
            o.model = OrganModel::Pipe1;
            o.scanner_mode = mode;
            o.rotary_enabled = false;
            o.key_click_enabled = false;
            o.set_pipe_vibrato(pipe);
            o.note_on(60);
            (0..24_000)
                .map(|_| o.render_frame()[0])
                .collect::<Vec<f32>>()
        };
        let bank = render(true, ScannerMode::C3);
        assert_ne!(bank, render(false, ScannerMode::C3), "no scanner");
        assert_ne!(bank, render(true, ScannerMode::Off), "detuned copies");
        assert_eq!(
            render(true, ScannerMode::Off),
            render(false, ScannerMode::Off)
        );
    }

    #[test]
    fn ring_read_interpolates_between_samples() {
        let mut buf = [0.0f32; 8];
        buf[3] = 1.0;
        buf[4] = 3.0;
        // write_idx 5, delay 1.5 -> position 3.5
        let v = OrganLayer::read_ring_interpolated(&buf, 5, 1.5);
        assert!((v - 2.0).abs() < 1e-6);
    }

    #[test]
    fn scanner_off_is_transparent_and_chorus_mixes() {
        let mut o = OrganLayer::new(48_000.0);
        assert_eq!(o.process_scanner(0.5, 1.0 / 48_000.0), 0.5);
        o.scanner_mode = ScannerMode::C3;
        let mut differs = false;
        for i in 0..SCANNER_BUFFER_SIZE {
            let dry = (i as f32 * 0.1).sin();
            let y = o.process_scanner(dry, 1.0 / 48_000.0);
            assert!(y.is_finite());
            differs |= (y - dry).abs() > 1e-4;
        }
        assert!(differs);
    }

    #[test]
    fn ring_read_equals_the_remainder_and_floor_form_bit_for_bit() {
        let buf: Vec<f32> = (0..SCANNER_BUFFER_SIZE)
            .map(|i| (i as f32 * 0.73).sin())
            .collect();
        let cap = buf.len();
        for write_idx in 0..cap {
            for step in 0..4 * cap + 8 {
                let delay = step as f32 * 0.251 - 1.0;
                let d = delay.clamp(0.0, (cap - 2) as f32);
                let pos = (write_idx as f32 - d + cap as f32) % (cap as f32);
                let (i0, frac) = ((pos.floor() as usize) % cap, pos - pos.floor());
                let want = buf[i0] * (1.0 - frac) + buf[(i0 + 1) % cap] * frac;
                let got = OrganLayer::read_ring_interpolated(&buf, write_idx, delay);
                assert_eq!(got.to_bits(), want.to_bits(), "{write_idx} {delay}");
            }
        }
    }
}

//! `SynthLayer::fw_cutoff` (`--synth-fw-cutoff`) as a voice render.

use super::*;
use crate::synth_types::FilterModel;

fn render(model: FilterModel, set: impl Fn(&mut SynthLayer)) -> Vec<f32> {
    let mut s = SynthLayer::new(48_000.0);
    s.chain = SynthChain::FirmwareStrip;
    s.waveform = VaWaveform::Saw;
    s.filter_model = model;
    s.attack_sec = 0.002;
    s.decay_sec = 0.3;
    s.sustain_level = 0.6;
    s.cutoff_hz = 440.0;
    s.cutoff_knob = Some(60);
    s.filter_env_amount = 0.3;
    // the fitted path, until a case picks another
    s.fw_cutoff = false;
    set(&mut s);
    s.note_on(64, 100);
    (0..4_800).map(|_| s.render_frame()[0]).collect()
}

fn models() -> [FilterModel; 5] {
    [
        FilterModel::Lp12,
        FilterModel::Lp24,
        FilterModel::Ladder24,
        FilterModel::BandPass,
        FilterModel::HighPass,
    ]
}

/// The switch is the knob word plus the semitone envelope with every fitted cutoff factor at 1,
/// on each filter type; the default path differs from it.
#[test]
fn fw_cutoff_is_the_firmware_path_without_the_fitted_factors() {
    for model in models() {
        let new = render(model, |s| s.fw_cutoff = true);
        let by_parts = render(model, |s| {
            s.knob_words = true;
            s.fw_env_law = true;
            s.fw_filter_law = Some(1.0);
        });
        assert_eq!(new, by_parts, "{model:?}");
        assert_ne!(new, render(model, |_| {}), "{model:?}");
        assert!(new.iter().all(|x| x.is_finite()));
    }
}

/// A cutoff LFO stays a semitone factor on the firmware corner: it is not fed back through the
/// display table, and it moves the output.
#[test]
fn fw_cutoff_keeps_the_lfo_on_top_of_the_word() {
    let lfo = |amount: f32| {
        render(FilterModel::Lp24, |s| {
            s.fw_cutoff = true;
            s.lfo_dest = LfoDestination::FilterCutoff;
            s.lfo_amount = amount;
        })
    };
    assert_ne!(lfo(0.0), lfo(0.5));
    assert!(lfo(1.0).iter().all(|x| x.is_finite()));
}

/// The limits apply after every term joined: an LFO trough under 14 Hz that key tracking lifts
/// back into range is not flattened first. 440 Hz, note 84 (+2 octaves), square LFO at its low
/// half: amounts 0.5 and 0.6 give about 44 Hz and 21 Hz, not the same clipped 56 Hz.
#[test]
fn fw_cutoff_does_not_clip_the_lfo_before_key_tracking() {
    let trough = |amount: f32| {
        let mut s = SynthLayer::new(48_000.0);
        s.chain = SynthChain::FirmwareStrip;
        s.waveform = VaWaveform::Saw;
        s.filter_model = FilterModel::Lp24;
        s.cutoff_hz = 440.0;
        s.cutoff_knob = Some(60);
        s.kb_track = 3;
        s.fw_cutoff = true;
        // the trough below the knob only exists with the centred LFO swing
        s.fw_lfo_unipolar = false;
        s.lfo_dest = LfoDestination::FilterCutoff;
        s.lfo_shape = LfoShape::Square;
        s.lfo_amount = amount;
        s.lfo_phase = 4.0; // past pi: the low half of the square
        s.note_on(84, 100);
        (0..2_000).map(|_| s.render_frame()[0]).collect::<Vec<_>>()
    };
    assert_ne!(trough(0.5), trough(0.6));
}

/// LLE readings of `R` at the image default (full key tracking, knob 52) for two programs: the
/// cutoff follows note plus 12 semitones per layer octave.
#[test]
fn lle_key_tracking_rows_follow_note_plus_layer_octave() {
    const LLE: &str =
        include_str!("../../../../docs/research/data/synth-fw-cutoff-keytrack-lle.csv");
    let base = 13.75 * (52.0f32 / 12.0).exp2();
    let mut n = 0;
    for line in LLE.lines().skip(1) {
        let f: Vec<&str> = line.split(',').collect();
        let (octave, note): (f32, f32) = (f[1].parse().unwrap(), f[2].parse().unwrap());
        let r = f32::from_bits(u32::from_str_radix(f[4].trim_start_matches("0x"), 16).unwrap());
        let want = base * ((note - 60.0 + 12.0 * octave) / 12.0).exp2();
        let cent = 1200.0 * (super::fw_hz_of_r(r) / want).log2();
        assert!(cent.abs() < 1.0, "{line}: {cent} cent");
        n += 1;
    }
    assert_eq!(n, 6);
}

/// The firmware voice word carries the layer octave, so key tracking follows the sounding note:
/// octave +1 on key 60 is the same pitch and the same cutoff as octave 0 on key 72.
#[test]
fn fw_cutoff_key_tracking_includes_the_layer_octave() {
    let play = |octave: i8, note: u8| {
        let mut s = SynthLayer::new(48_000.0);
        s.chain = SynthChain::FirmwareStrip;
        s.waveform = VaWaveform::Saw;
        s.filter_model = FilterModel::Lp24;
        s.cutoff_hz = 440.0;
        s.cutoff_knob = Some(60);
        s.kb_track = 3;
        s.fw_cutoff = true;
        s.octave_offset = octave;
        s.note_on(note, 100);
        (0..2_000).map(|_| s.render_frame()[0]).collect::<Vec<_>>()
    };
    assert_eq!(play(1, 60), play(0, 72));
}

/// OCTAVE SHIFT on a held note changes neither its pitch nor its key tracking.
#[test]
fn fw_cutoff_key_tracking_of_a_held_note_ignores_later_octave_edits() {
    let play = |edit: bool| {
        let mut s = SynthLayer::new(48_000.0);
        s.chain = SynthChain::FirmwareStrip;
        s.waveform = VaWaveform::Saw;
        s.filter_model = FilterModel::Lp24;
        s.cutoff_hz = 440.0;
        s.cutoff_knob = Some(60);
        s.kb_track = 3;
        s.fw_cutoff = true;
        s.note_on(60, 100);
        let mut out: Vec<f32> = (0..500).map(|_| s.render_frame()[0]).collect();
        if edit {
            s.octave_offset = 1;
        }
        out.extend((0..1_500).map(|_| s.render_frame()[0]));
        out
    };
    assert_eq!(play(true), play(false));
}

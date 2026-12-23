//! One program per ANALOG oscillator wave, for level, pitch and spectrum comparisons with the
//! firmware emulation (`synth_wave_variants`, `tools/synth_osc_level_lle.py`,
//! `docs/research/synth-osc-level-lle.md`).

use nord_core::cbin::{CbinFile, ProgramDecoded, ENV_ATTACK_MS_TABLE, ENV_DECAY_MS_TABLE};
use nord_core::synth::{FilterModel, LfoDestination, LfoShape, SynthOscMode, VaWaveform};

/// One wave: ANALOG category, wave and the Osc Ctrl knob `0..=127`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Wave {
    pub category: u8,
    pub wave: u8,
    pub osc_ctrl: u8,
}

impl Wave {
    /// Parses `category:wave` or `category:wave:osc_ctrl`.
    pub fn parse(text: &str) -> Result<Wave, String> {
        let bad = || format!("invalid wave '{text}' (category:wave[:osc_ctrl])");
        let v: Vec<u8> = text
            .split(':')
            .map(|x| x.parse().map_err(|_| bad()))
            .collect::<Result<_, _>>()?;
        match v[..] {
            [category, wave] => Ok(Wave {
                category,
                wave,
                osc_ctrl: 0,
            }),
            [category, wave, osc_ctrl] if osc_ctrl <= 127 => Ok(Wave {
                category,
                wave,
                osc_ctrl,
            }),
            _ => Err(bad()),
        }
    }

    /// File name stem, `w_<category>_<wave>_<osc_ctrl>`.
    pub fn slug(self) -> String {
        format!("w_{}_{}_{}", self.category, self.wave, self.osc_ctrl)
    }
}

/// What every program of a run shares.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Setup {
    /// Filter model and cutoff in Hz (resonance 0, no envelope, no tracking); `None` is off.
    pub filter: Option<(FilterModel, f32)>,
    /// LFO amount `0..=127` aimed at Osc Ctrl (triangle, 2 Hz); `None` leaves the LFO unused.
    pub lfo_to_osc_ctrl: Option<u8>,
    /// Layer octave shift `-2..=2`.
    pub octave: i8,
    /// Program Transpose in semitones; `0` leaves it off.
    pub transpose: i8,
}

/// Parses `lp24:500` style filter settings.
pub fn parse_filter(text: &str) -> Result<(FilterModel, f32), String> {
    let bad = || format!("invalid filter '{text}' (lp12|lp24|hp|bp|ladder:hz)");
    let (model, hz) = text.split_once(':').ok_or_else(bad)?;
    let model = match model {
        "lp12" => FilterModel::Lp12,
        "lp24" => FilterModel::Lp24,
        "hp" => FilterModel::HighPass,
        "bp" => FilterModel::BandPass,
        "ladder" => FilterModel::Ladder24,
        _ => return Err(bad()),
    };
    let hz: f32 = hz.parse().map_err(|_| bad())?;
    if !(hz > 0.0 && hz.is_finite()) {
        return Err(bad());
    }
    Ok((model, hz))
}

/// The `.ns4p` bytes of an init program that plays only synth layer A with `wave`: no envelopes,
/// drive, velocity or modulation beyond what `setup` asks for.
pub fn program_bytes(wave: Wave, setup: &Setup) -> Result<Vec<u8>, String> {
    let mut p = ProgramDecoded::default();
    // Section bits (`default_layer_a`): 4 organ, 2 piano, 1 synth.
    p.global.section_enable_i = 0b001;
    p.global.section_enable_ii = 0b001;
    p.organ.layer_a_enabled = false;
    p.organ.layer_b_enabled = false;
    p.piano.layer_a.enabled = false;
    p.piano.layer_b.enabled = false;
    p.synth.layer_a.enabled = true;
    p.synth.layer_b.enabled = false;
    p.synth.layer_c.enabled = false;
    p.global.transpose_enabled = setup.transpose != 0;
    p.global.transpose = setup.transpose.clamp(-6, 6);
    let l = &mut p.synth.layer_a;
    l.osc_mode = SynthOscMode::Analog;
    l.osc_type = 0;
    l.octave = setup.octave.clamp(-2, 2);
    l.osc_category = wave.category;
    l.osc_wave = wave.wave;
    l.detune = f32::from(wave.osc_ctrl) / 12.7;
    l.filter_on = setup.filter.is_some();
    if let Some((model, hz)) = setup.filter {
        l.filter_model = model;
        l.filter_cutoff_hz = hz;
    }
    l.filter_resonance = 0.0;
    l.filter_env_amount = 0.0;
    l.filter_drive = 0.0;
    l.filter_velocity = false;
    l.kb_track = 0;
    l.osc_env_amount = 0.0;
    l.amp_velocity = 0;
    // Shortest attack and Hold decay: the measured window must be a steady note.
    l.env_attack_ms = ENV_ATTACK_MS_TABLE[0];
    l.env_decay_ms = ENV_DECAY_MS_TABLE[127];
    l.vibrato_amount = 0.0;
    l.unison = 0;
    l.lfo_amount = 0.0;
    if let Some(a) = setup.lfo_to_osc_ctrl {
        l.lfo_dest = LfoDestination::OscCtrl;
        l.lfo_amount = f32::from(a.min(127)) / 127.0;
        l.lfo_shape = LfoShape::Triangle;
        l.lfo_rate_hz = 2.0;
        l.lfo_mst_clk = false;
    }
    // The writer keeps the stored category and wave only when the waveform agrees with them.
    for waveform in [
        VaWaveform::Sine,
        VaWaveform::Triangle,
        VaWaveform::Saw,
        VaWaveform::Pulse,
        VaWaveform::SuperSaw,
    ] {
        p.synth.layer_a.waveform = waveform;
        let bytes = p.to_cbin_file(0, 0).map_err(|e| e.to_string())?.to_bytes();
        let back = CbinFile::parse(&bytes)
            .and_then(|f| f.decode_program())
            .map_err(|e| e.to_string())?;
        let l = &back.synth.layer_a;
        if (l.osc_category, l.osc_wave) == (wave.category, wave.wave) {
            return Ok(bytes);
        }
    }
    Err(format!("{wave:?} has no waveform the writer keeps"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::full_census::sounding_mask;

    fn decode(bytes: &[u8]) -> ProgramDecoded {
        CbinFile::parse(bytes).unwrap().decode_program().unwrap()
    }

    #[test]
    fn a_program_plays_only_synth_a_with_the_asked_wave() {
        for text in ["0:2", "0:3", "2:6:64", "5:1", "6:0:127", "3:2"] {
            let w = Wave::parse(text).unwrap();
            let p = decode(&program_bytes(w, &Setup::default()).unwrap());
            let l = &p.synth.layer_a;
            assert_eq!((l.osc_category, l.osc_wave), (w.category, w.wave), "{text}");
            assert_eq!((l.detune * 12.7).round() as u8, w.osc_ctrl, "{text}");
            assert!(!l.filter_on);
            assert_eq!(sounding_mask(&p), 1 << 4, "{text}");
        }
    }

    #[test]
    fn filter_and_lfo_reach_the_program() {
        let setup = Setup {
            filter: Some(parse_filter("lp12:500").unwrap()),
            lfo_to_osc_ctrl: Some(127),
            octave: -1,
            transpose: 1,
        };
        let p = decode(&program_bytes(Wave::parse("2:6").unwrap(), &setup).unwrap());
        let l = &p.synth.layer_a;
        assert!(l.filter_on && l.filter_model == FilterModel::Lp12);
        assert!((l.filter_cutoff_hz / 500.0 - 1.0).abs() < 0.03);
        assert_eq!(l.lfo_dest, LfoDestination::OscCtrl);
        assert!((l.lfo_amount - 1.0).abs() < 1e-3);
        assert_eq!(l.octave, -1);
        assert!(p.global.transpose_enabled && p.global.transpose == 1);
    }

    #[test]
    fn specs_are_checked() {
        assert_eq!(Wave::parse("5:1:64").unwrap().slug(), "w_5_1_64");
        for bad in ["5", "5:1:200", "a:b", "1:2:3:4"] {
            assert!(Wave::parse(bad).is_err(), "{bad}");
        }
        for bad in ["lp24", "xx:500", "lp24:-1", "lp24:x"] {
            assert!(parse_filter(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn the_amp_envelope_holds_through_the_round_trip() {
        let wave = Wave {
            category: 0,
            wave: 2,
            osc_ctrl: 0,
        };
        let bytes = program_bytes(wave, &Setup::default()).unwrap();
        let back = CbinFile::parse(&bytes).unwrap().decode_program().unwrap();
        let l = back.synth.layer_a;
        assert_eq!(l.env_attack_ms, ENV_ATTACK_MS_TABLE[0]);
        assert_eq!(l.env_decay_ms, ENV_DECAY_MS_TABLE[127]);
    }
}

//! A `Wavetable` layer on the firmware stage must read the table of the firmware wave id, not of
//! its panel position, and ANALOG SUPER 2..4 must read registry tables 8, 24 and 25. Own test
//! binary: the installed tables are process-wide, so one test installs them.

use nord_core::synth::{
    boot_tables, install_wave_tables, prepare_wave_bank, stage_unison, type_of, FwStage,
    StageWords, Super24Tables, SynthChain, SynthLayer, SynthOscMode, WAVE_TABLES,
};

/// Peak of one note on the stage for the panel wave `panel`.
fn peak(panel: u8) -> f32 {
    let mut s = SynthLayer::new(48_000.0);
    s.chain = SynthChain::FirmwareStrip;
    s.filter_on = false;
    s.osc_mode = SynthOscMode::Wavetable;
    s.wave_bank = true;
    s.wavetable_index = panel;
    s.note_on(60, 127);
    (0..6000)
        .map(|_| s.render_frame()[0].abs())
        .fold(0.0, f32::max)
}

/// Peak of one note of ANALOG SUPER wave `wave`: with `words`, on the Unison word path.
fn super_peak(wave: u8, words: bool) -> f32 {
    let mut s = SynthLayer::new(48_000.0);
    // the Drive stage (default on) would compress the table levels compared here
    s.fw_filter_drive = false;
    s.chain = SynthChain::FirmwareStrip;
    s.filter_on = false;
    s.osc_mode = SynthOscMode::Analog;
    s.strip_stage = FwStage::from_category_wave(6, wave);
    if words {
        // the renderer takes the word path only with the P words of the wave
        s.stage_words = StageWords::for_wave(6, wave);
        s.stage_unison_words = stage_unison(type_of(6, wave).unwrap());
        s.stage_unison = true;
        s.unison = 1;
    }
    s.note_on(60, 127);
    (0..6000)
        .map(|_| s.render_frame()[0].abs())
        .fold(0.0, f32::max)
}

/// The boot samples of `wave` divided by `2^shift`.
fn scaled(wave: &[u32], shift: u32) -> Vec<u32> {
    let half = |h: u32| u32::from(((h as u16 as i16) >> shift) as u16);
    wave.iter()
        .map(|&w| half(w & 0xFFFF) | (half(w >> 16) << 16))
        .collect()
}

#[test]
fn the_stage_reads_the_table_of_the_firmware_wave_id() {
    prepare_wave_bank();
    // only the tables of the ids 40 (Bell), 18 (4th Spectra) and 8, 24, 25 (SUPER 2..4) hold
    // samples; the SUPER three at full, half and quarter amplitude
    let tables = (0..WAVE_TABLES)
        .map(|id| {
            let b = boot_tables();
            let mut t = Super24Tables {
                rows: b.rows.clone(),
                wave: b.wave.clone(),
                fir: b.fir.clone(),
                lattice: b.lattice,
            };
            match id {
                40 | 18 | 8 => {}
                24 => t.wave = scaled(&t.wave, 1),
                25 => t.wave = scaled(&t.wave, 2),
                _ => t.wave.iter_mut().for_each(|w| *w = 0),
            }
            t
        })
        .collect();
    assert!(install_wave_tables(tables));
    // panel 0 is Bell (id 40), panel 14 is 4th Spectra (id 18)
    assert!(peak(0) > 1e-3, "Bell must read table 40: {}", peak(0));
    assert!(
        peak(14) > 1e-3,
        "4th Spectra must read table 18: {}",
        peak(14)
    );
    // panel 40 is a Keys wave (id 33), whose table is silent here
    assert!(peak(40) < 1e-6, "Keys must not read table 40: {}", peak(40));

    // the boot table for every wave would give three equal peaks
    for words in [false, true] {
        let full = super_peak(2, words);
        assert!(full > 1e-3, "SUPER 2 must read table 8: {full}");
        for (wave, want) in [(3, 0.5), (4, 0.25)] {
            // the three waves have their own P words on the word path: compare each with itself
            // at full scale there, the sample path has one gain for all three
            let got = super_peak(wave, words) / full;
            assert!(
                (got - want).abs() < 0.3 * want,
                "SUPER {wave} (words: {words}) against SUPER 2: {got}, want about {want}"
            );
        }
    }
}

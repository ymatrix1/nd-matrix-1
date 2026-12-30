//! Knob mapping of the firmware Amp LP24 / HP24 port (D234): the engine fields the stage reads
//! (`eq_filter_res`, `eq_mid_freq_hz`) round trip to the file's Mid count and Mid Freq index, which
//! the booted firmware recalls unchanged (`tools/arm_program_amp_mid.py`, `fx-lp24-recall.csv`).

use super::fw_eq;
use super::fw_lp24::mid_counts_of_res;
use super::{eq_freq_hz_from_norm, EQ_GAIN_DB_PER_COUNT};
use crate::cbin::fx_preset::FxDecoded;

/// Every signed 7-bit Mid count the firmware accepts (`kAmpMid` -60..=60) survives the file value
/// -> `eq_mid_db` -> resonance knob -> counts path exactly.
#[test]
fn every_mid_count_round_trips_through_the_resonance_knob() {
    for count in -60i32..=60 {
        let mut fx = FxDecoded::default();
        fx.eq_mid_db = count as f32 * EQ_GAIN_DB_PER_COUNT;
        let back = mid_counts_of_res(fx.amp_filter_res());
        assert!(
            (back - count as f32).abs() < 1.0e-3 && back.round() as i32 == count,
            "count {count} came back as {back}"
        );
    }
}

/// Every Mid Freq index `0..=127` of the file reaches the stage unchanged: through the exact index
/// the program load keeps next to the Hz. Hz alone repeats display steps (65 / 66, 67 / 68, ...).
#[test]
fn every_mid_freq_index_reaches_the_stage_exactly() {
    let mut repeated = 0;
    for index in 0..=127u8 {
        let hz = eq_freq_hz_from_norm(f32::from(index) / 127.0);
        assert_eq!(fw_eq::freq_index(hz, Some(index)), f32::from(index));
        repeated += usize::from(fw_eq::freq_index_of_hz(hz) != f32::from(index));
    }
    assert!(
        repeated >= 10,
        "the Hz table repeats steps: {repeated} lossy indices"
    );
}

/// Decodes every factory program in `docs/research/data/fx-lp24-recall.csv` and checks that the
/// distinct `(amp_type_new & 0xF, mid_count, mid_freq_index)` tuples of its enabled LP24/HP24 FX
/// blocks equal the `recalled_type_mid_freq` column (and round-trips through `mid_counts_of_res` and
/// `eq_mid_freq_index`). Returns early without the factory backup (D20).
#[test]
fn factory_programs_decode_the_recalled_lp24_tuples() {
    use crate::cbin::CbinFile;
    use std::collections::BTreeSet;
    let Some((archive, mut file)) = crate::fw_image_v166::factory_bank() else {
        return;
    };
    let csv = include_str!("../../../../docs/research/data/fx-lp24-recall.csv");
    let mut rows = 0usize;
    for line in csv.lines().skip(1) {
        let cols: Vec<&str> = line.split(',').collect();
        let name = cols[0];
        let recalled = cols[2];
        assert_eq!(cols[3], "1", "ok flag: {line}");
        let bytes = archive.read_entry(&mut file, name).unwrap();
        let program = CbinFile::parse(&bytes).unwrap().decode_program().unwrap();
        let fxs = [
            &program.organ.fx,
            &program.piano.fx_a,
            &program.piano.fx_b,
            &program.synth.fx_a,
            &program.synth.fx_b,
            &program.synth.fx_c,
        ];
        // The recall lists the distinct tuples of a program, sorted
        // (`tools/arm_program_amp_mid.py`, `fmt`).
        let got: BTreeSet<(u16, i32, i32)> = fxs
            .into_iter()
            .filter(|fx| fx.amp_enabled && matches!(fx.amp_type_new & 0xF, 8 | 9))
            .map(|fx| {
                let kind = fx.amp_type_new & 0xF;
                let mid = (fx.eq_mid_db / EQ_GAIN_DB_PER_COUNT).round() as i32;
                let freq = (fx.eq_mid_freq_norm * 127.0).round() as i32;
                assert_eq!(mid_counts_of_res(fx.amp_filter_res()).round() as i32, mid);
                assert_eq!(i32::from(fx.eq_mid_freq_index()), freq);
                (kind, mid, freq)
            })
            .collect();
        let got: Vec<String> = got
            .iter()
            .map(|(kind, mid, freq)| format!("{kind}/{mid}/{freq}"))
            .collect();
        assert_eq!(got.join(";"), recalled, "{name}");
        rows += 1;
    }
    assert_eq!(rows, 26);
}

/// Always-run companion to `factory_programs_decode_the_recalled_lp24_tuples`: packs every tuple
/// from `docs/research/data/fx-lp24-recall.csv` into an `0x36` FX block and checks `unpack`
/// recovers the recalled `(type, mid_count, mid_freq_index)` and engine mappings.
#[test]
fn packed_lp24_tuples_decode_to_the_recalled_indices() {
    fn write_bits(buf: &mut [u8], pos: usize, width: usize, value: u32) {
        for i in 0..width {
            if (value >> (width - 1 - i)) & 1 == 1 {
                let b = pos + i;
                buf[b / 8] |= 0x80 >> (b % 8);
            }
        }
    }

    let csv = include_str!("../../../../docs/research/data/fx-lp24-recall.csv");
    let mut rows = 0usize;
    for line in csv.lines().skip(1) {
        let cols: Vec<&str> = line.split(',').collect();
        assert_eq!(cols[3], "1", "ok flag: {line}");
        for tuple in cols[2].split(';') {
            let parts: Vec<i32> = tuple.split('/').map(|s| s.parse().unwrap()).collect();
            let (kind, mid, freq) = (parts[0], parts[1], parts[2]);
            let mut raw = vec![0u8; FxDecoded::PAYLOAD_LEN];
            write_bits(&mut raw, 0, 8, u32::from(FxDecoded::BLOCK_TAG));
            write_bits(&mut raw, 143, 1, 1); // amp_enabled
            write_bits(&mut raw, 151, 7, (mid as u32) & 0x7F); // signed 7b eq_mid
            write_bits(&mut raw, 165, 7, freq as u32); // eq_mid_freq base
            write_bits(&mut raw, 408, 9, kind as u32); // amp_type_new
            let fx = FxDecoded::unpack(&raw).unwrap();
            assert!(fx.amp_enabled, "{line}");
            assert_eq!(fx.amp_type_new & 0xF, kind as u16, "{line}");
            assert_eq!(
                (fx.eq_mid_db / EQ_GAIN_DB_PER_COUNT).round() as i32,
                mid,
                "{line}"
            );
            assert_eq!(mid_counts_of_res(fx.amp_filter_res()).round() as i32, mid);
            assert_eq!((fx.eq_mid_freq_norm * 127.0).round() as i32, freq, "{line}");
            assert_eq!(i32::from(fx.eq_mid_freq_index()), freq);
        }
        rows += 1;
    }
    assert_eq!(rows, 26);
}

#[test]
fn a_stale_hint_is_ignored_when_the_hz_changed() {
    // GUI edit after a program load: Hz moved, the hint no longer names it.
    assert_eq!(
        fw_eq::freq_index(2000.0, Some(10)),
        fw_eq::freq_index_of_hz(2000.0)
    );
    assert_eq!(
        fw_eq::freq_index(1000.0, None),
        fw_eq::freq_index_of_hz(1000.0)
    );
    assert_eq!(
        fw_eq::freq_index(1000.0, Some(200)),
        fw_eq::freq_index_of_hz(1000.0)
    );
}

#[test]
fn the_program_load_keeps_the_exact_index() {
    let mut fx = FxDecoded::default();
    for index in [0u8, 39, 65, 66, 80, 127] {
        fx.eq_mid_freq_norm = f32::from(index) / 127.0;
        assert_eq!(fx.eq_mid_freq_index(), index);
        assert_eq!(
            fx.eq_mid_freq_hz(),
            eq_freq_hz_from_norm(f32::from(index) / 127.0)
        );
    }
}

#[test]
fn resonance_knob_ends_map_to_the_count_ends() {
    assert_eq!(mid_counts_of_res(0.0), -60.0);
    assert_eq!(mid_counts_of_res(5.0), 0.0);
    assert_eq!(mid_counts_of_res(10.0), 60.0);
    assert_eq!(mid_counts_of_res(99.0), 60.0);
}

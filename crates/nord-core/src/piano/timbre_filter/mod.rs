//! The piano timbre filter (`Edt_Pno_kEq`) as the firmware plays it: an eleven biquad cascade on
//! the layer's stereo sum, per timbre mode, opt-in (`--firmware-piano-timbre`, D22). It covers the
//! Clav rockers (modes below `0x10`) and the generic and Electric modes `0x10..=0x1A`, which also
//! have a per-note gain (`piano/timbre_gain.rs`).
//!
//! Evidence: `docs/research/piano-timbre-gain.md` section 7, spec `docs/specs/piano-engine.md`.
//! The ARM routine `0xC00B29E8` sends the 55 word row of the mode from a ROM table (at
//! `0xC02AE850`, v1.66) to the sample DSP, twice per layer (left, right), and clears the filter
//! state. The DSP's filter descriptors run twelve biquads of seven words (five coefficients, two
//! states) from the layer mix to the layer output; the first is unity in every run checked.
//!
//! | Fact | Tag |
//! |---|---|
//! | The sent words equal the ROM row of the mode, both copies (the eight Clav modes and `0x10..=0x1A`, four layers) | VERIFIED (`tools/arm_piano_timbre.py filter`, ARM run with the mode written into the request, v1.66) |
//! | Word order `b0, b1, a1, b2, a2`, `y = b0 x + b1 x1 + b2 x2 + a1 y1 + a2 y2` | ASSUMED: inferred by elimination (the only placement of the feedback words that is stable for all 96 non-unity sections of modes `0..=0x1A`), not compared with accelerator or hardware output |
//! | The cascade runs on the layer mix in the IIR accelerator | ASSUMED: read from the DSP data image (descriptors, buffer pointers) |
//! | The sample DSP runs at [`FIRMWARE_FRAME_RATE_HZ`] | ASSUMED (measured for the other DSP images) |
//!
//! The table is read at setup time from the user's own OS update file (`NS4_WAVE_TABLES`, D128);
//! nothing of it is stored here. Without the file the engine keeps its timbre contour (D22).

mod biquad;
mod layer;
#[cfg(test)]
mod support;
mod table;

use std::sync::Arc;

use crate::organ::FIRMWARE_FRAME_RATE_HZ;
use biquad::Biquad;
use table::SECTIONS;
pub(crate) use table::{apply, attach};
pub use table::{load, TimbreFilterTable};

/// `.npno` class byte (`+0x44`) of the Clavinet sounds (VERIFIED, `piano-timbre-gain.md` s4).
/// Checked by `tools/arm_piano_half_pedal.py` (class of the Clavinet D6).
pub const CLAV_CLASS: u8 = 4;
/// Firmware timbre mode of each `kEq` value `0..=7` on a class 4 sound.
///
/// ASSUMED: read from the disassembly of the handler `0xC011EC2C` / `0xC00B281C`; no run or test compares
/// these values with the image (the harness does not show the handler the file class). An ARM run of
/// the handler on a Clav that shows the stored mode per `kEq` would confirm them.
pub const CLAV_MODES: [u8; 8] = [0x0, 0x1, 0x4, 0x5, 0x8, 0x9, 0xC, 0xF];
/// The Clav TIMBRE rocker of each `kEq` bit: a value is the sum of the rockers that are down, so
/// `0` is none and `1..=7` are the seven combinations (manual p.26). Index [`CLAV_MODES`] with it.
///
/// VERIFIED: bit 0, 1, 2 light the panel LED that reads `Soft`, `Mid`, `Bright` on an acoustic
/// piano (`tools/arm_clav_rockers.py`, which reads `kEq` back on every step, firmware v1.66,
/// `piano-timbre-gain.md` s9; test
/// `every_keq_value_is_the_sum_of_its_rockers`).
/// EMPIRICAL: on a Clav the second and third LED are the `Treble` and `Brilliant` rockers (manual
/// p.26 order, the firmware's `..+Brill` names, the response of modes `0x4` and `0x8`); no panel
/// or hardware check.
pub const CLAV_SOFT: u8 = 1;
/// See [`CLAV_SOFT`].
pub const CLAV_TREBLE: u8 = 2;
/// See [`CLAV_SOFT`].
pub const CLAV_BRILLIANT: u8 = 4;

/// Filter of one piano layer. No allocation after [`Self::set_table`].
#[derive(Debug, Clone, Default)]
pub(super) struct TimbreFilter {
    table: Option<Arc<TimbreFilterTable>>,
    /// What the sections and states were built for ([`TimbreFilter::key`]).
    built_for: Option<(u8, u32, usize)>,
    sections: [Biquad; SECTIONS],
    /// Number of non-unity sections kept at the front of `sections`.
    used: usize,
    state: [[[f32; 2]; SECTIONS]; 2],
}

impl TimbreFilter {
    pub(super) fn set_table(&mut self, table: Option<Arc<TimbreFilterTable>>) {
        // the same table again (options re-sent during a held note) keeps the states
        if matches!((&self.table, &table), (Some(a), Some(b)) if Arc::ptr_eq(a, b)) {
            return;
        }
        self.table = table;
        self.built_for = None;
    }

    /// `(mode, sample rate bits, address of the installed table)`. The table is part of it, so
    /// a layer whose table is exchanged and then returned keeps its states.
    fn key(&self, mode: u8, sample_rate: f32) -> (u8, u32, usize) {
        let table = self.table.as_ref().map_or(0, |t| Arc::as_ptr(t) as usize);
        (mode, sample_rate.to_bits(), table)
    }

    fn build(&mut self, mode: u8, sample_rate: f32) {
        let Some(table) = &self.table else {
            return;
        };
        let r = f64::from(sample_rate) / FIRMWARE_FRAME_RATE_HZ;
        let k = (1.0 - r) / (1.0 + r);
        self.used = 0;
        let Some(row) = table.rows.get(usize::from(mode)) else {
            return;
        };
        for &words in row {
            if words != [1.0, 0.0, 0.0, 0.0, 0.0] {
                self.sections[self.used] = Biquad::retuned(words, k);
                self.used += 1;
            }
        }
        // the firmware clears the states with every new row
        self.state = [[[0.0; 2]; SECTIONS]; 2];
        self.built_for = Some(self.key(mode, sample_rate));
    }

    /// No filter played this frame: the next one starts from cleared states, as every row the
    /// firmware sends does.
    pub(super) fn idle(&mut self) {
        self.built_for = None;
    }

    pub(super) fn process(&mut self, mode: u8, sample_rate: f32, x: [f32; 2]) -> [f32; 2] {
        if self.built_for != Some(self.key(mode, sample_rate)) {
            self.build(mode, sample_rate);
        }
        let sections = &self.sections[..self.used];
        let mut out = x;
        for (y, states) in out.iter_mut().zip(&mut self.state) {
            for (section, state) in sections.iter().zip(states) {
                *y = section.run(*y, state);
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::support::*;
    use super::table::MODES;
    use super::*;
    use crate::piano::PianoTimbre;

    #[test]
    fn every_keq_value_is_the_sum_of_its_rockers() {
        #[derive(serde::Deserialize)]
        struct Row {
            keq: u8,
            rockers: Vec<String>,
        }
        #[derive(serde::Deserialize)]
        struct Run {
            clav: Vec<Row>,
        }
        let run: Run = serde_json::from_str(include_str!(
            "../../../../../docs/research/data/clav-rocker-leds.json"
        ))
        .unwrap();
        assert_eq!(run.clav.len(), CLAV_MODES.len());
        for row in run.clav {
            let sum: u8 = row
                .rockers
                .iter()
                .map(|r| match r.as_str() {
                    "soft" => CLAV_SOFT,
                    "treble" => CLAV_TREBLE,
                    "brilliant" => CLAV_BRILLIANT,
                    other => panic!("unknown rocker {other}"),
                })
                .sum();
            assert_eq!(sum, row.keq);
        }
    }

    /// The committed response of the firmware rows (dB at 50 Hz doubling to 12.8 kHz).
    fn response(mode: u8) -> Vec<f32> {
        include_str!("../../../../../docs/research/data/piano-timbre-filter-response.csv")
            .lines()
            .filter_map(|line| {
                let mut cells = line.split(',');
                (cells.next()?.parse::<u8>().ok()? == mode)
                    .then(|| cells.map(|c| c.parse().unwrap()).collect())
            })
            .next()
            .unwrap()
    }

    #[test]
    fn each_rocker_shapes_the_spectrum_as_named() {
        let of = |rocker: u8| response(CLAV_MODES[usize::from(rocker)]);
        let [soft, treble, brilliant] = [CLAV_SOFT, CLAV_TREBLE, CLAV_BRILLIANT].map(of);
        let peak = |r: &[f32]| (0..r.len()).max_by(|&a, &b| r[a].total_cmp(&r[b])).unwrap();
        // from mellow to brilliant: less bass (50 Hz) and a higher peak
        assert!(soft[0] > treble[0] && treble[0] > brilliant[0]);
        assert!(peak(&soft) < peak(&treble) && peak(&treble) < peak(&brilliant));
        // Soft alone takes the treble away
        assert!(soft[8] < soft[2] - 10.0);
        // no rocker is flat; the seven combinations all differ from it and from each other
        assert!(of(0).iter().all(|&db| db == 0.0));
        for a in 0..8 {
            for b in a + 1..8 {
                assert_ne!(of(a), of(b), "kEq {a} and {b}");
            }
        }
    }

    #[test]
    fn a_pass_through_off_drops_the_old_filter_state() {
        let mut rows = [[UNITY; SECTIONS]; MODES];
        rows[0x10][0] = [1.0, -1.0, 0.9, 0.0, 0.0];
        let table = Arc::new(TimbreFilterTable { rows });
        let mut l = layer(1, PianoTimbre::Soft);
        l.set_timbre_filter_table(Some(table));
        let first = played(&mut l);
        assert_ne!(played(&mut l), first, "the row has state");
        l.set_timbre(PianoTimbre::Off);
        played(&mut l);
        l.set_timbre(PianoTimbre::Soft);
        assert_eq!(played(&mut l), first);
    }

    #[test]
    fn the_same_table_again_keeps_the_filter_state() {
        let mut l = layer(CLAV_CLASS, PianoTimbre::Soft);
        let table = l.timbre_filter.table.clone();
        let first = l.process_timbre(1.0, 1.0, 1.0 / 48_000.0);
        l.set_timbre_filter_table(table);
        l.set_firmware_piano_timbre(true);
        let second = l.process_timbre(1.0, 1.0, 1.0 / 48_000.0);
        assert!(second[0] < first[0], "the high pass kept running");
        l.set_timbre_filter_table(Some(synthetic()));
        assert_eq!(l.process_timbre(1.0, 1.0, 1.0 / 48_000.0), first);
    }

    #[test]
    fn a_new_rocker_value_clears_the_filter_state() {
        let mut l = layer(CLAV_CLASS, PianoTimbre::Soft);
        let first = l.process_timbre(1.0, 1.0, 1.0 / 48_000.0);
        let second = l.process_timbre(1.0, 1.0, 1.0 / 48_000.0);
        assert!(second[0] < first[0], "high pass: {first:?} {second:?}");
        l.timbre = PianoTimbre::Off;
        assert_eq!(l.process_timbre(0.5, 0.5, 1.0 / 48_000.0), [0.5, 0.5]);
        l.timbre = PianoTimbre::Soft;
        assert_eq!(l.process_timbre(1.0, 1.0, 1.0 / 48_000.0), first);
    }

    /// The class byte (`0x44`) of the factory Clavinet D6 is [`CLAV_CLASS`]. Returns early without
    /// the factory backup (D20).
    #[test]
    fn the_factory_clavinet_has_the_clav_class() {
        let Some((archive, mut file)) = crate::fw_image_v166::factory_bank() else {
            return;
        };
        let bytes = archive
            .read_entry(&mut file, "Piano/Clavinet/Clavinet D6  6.1.npno")
            .unwrap();
        assert_eq!(bytes[0x44], CLAV_CLASS);
    }
}

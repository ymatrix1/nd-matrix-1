//! Farfisa key stage: the firmware processor `0x122B85` at the DSP rate (opt-in).
//!
//! Spec: `docs/specs/organ-engine.md` section 3.1.8. Research: `docs/research/organ-farfisa-bass.md`
//! s16. Opt-in (`OrganLayer::set_farfisa_processor`, `--farfisa-processor on`), only on the
//! `Farfisa` model with `ToneWheelSource::FarfisaWheels`.
//!
//! The stage runs the decoded routine ([`super::farfisa_fw`]: weighted sums over the ring, the
//! two lattice tables, the output gains, the DC blocker, 40 bit float) on a DM image of the
//! installed model 2. Its input ring is the divider of [`super::farfisa_wheels`] run at the DSP
//! frame rate (two frames per call: frame 0 at `DM 0xC2B52`, frame 1 at `0xC2BB4`); the key-down
//! writes what the ARM writes: each held key's weight, which falls as more keys are held, and the
//! shared bias words ([`super::farfisa_key_law`]). The
//! tab switches of the program write the ARM's 21 registration words ([`super::farfisa_tabs`]).
//! Two output samples per call are resampled to the host rate (cubic Hermite, as the Bass stage).
//!
//! Tags: the routine VERIFIED (bit exact against `sharc-chain` with the oracle's own ring, both
//! lattice tables), the key weights VERIFIED up to 63 held keys and ASSUMED above
//! ([`super::farfisa_key_law`]); the ring from `FarfisaWheels` is within its own golden bound
//! (2e-4, `farfisa_wheels.rs`), not bit exact; the lattice flag 0 (default), the held count per
//! layer, the hard key-up and the 0.46 s ring-down are ASSUMED. The vibrato is the generator's LFO
//! only with `--farfisa-vibrato on` ([`super::farfisa_lfo`]); an idle divider and its LFO are
//! frozen.
//! Check: `chord_lines_follow_the_oracle_goldens`.

use super::b3_bass_stage::cubic;
use super::farfisa_fw::{from_env, FarfisaFw, FarfisaImage, RING_LEN};
use super::farfisa_key_law::key_weight;
use super::farfisa_lfo::FarfisaLfo;
use super::farfisa_tabs::{tab_mask, FarfisaTabTables};
use super::farfisa_wheels::{FarfisaWheels, DSP_FRAME_RATE, OSCILLATORS, ROWS};
use super::{OrganLayer, OrganModel, ToneWheelSource};

/// Keys the stage takes.
///
/// ASSUMED: the bounds. Keys 24, 97, 98 and 108 write their words in the LLE; that nothing is
/// written outside `24..=108` is not probed (`lle_engine_run --probe` on keys 23 and 109 would
/// settle it). Which sums a key writes is in `farfisa_fw` (keys above 96 write two).
pub(in crate::organ) const MIN_KEY: i32 = 24;
const MAX_KEY: i32 = 108;
/// The processor's swell word, and its value with the pedal fully open.
///
/// VERIFIED: the model install image holds `1.5 * swell_word(100)`, bit for bit (the pedal at
/// boot); the LLE with CC 4 = 127 holds 1.5 (note 60, two factory programs,
/// `docs/research/organ-farfisa-tab-law.md` section 5).
/// Check: `the_install_image_holds_the_pedal_swell_word`.
pub(in crate::organ) const SWELL_AT: u32 = 0xC_2C40;
pub(in crate::organ) const SWELL_OPEN: f32 = 1.5;
/// ASSUMED: calls to keep running after the last key-up (about 0.46 s) before the stage idles.
const RING_DOWN_CALLS: u32 = 10_000;

/// State of the key stage: the firmware machine, the divider and the resampler.
#[derive(Debug, Clone)]
pub(super) struct FarfisaKeys {
    fw: FarfisaFw,
    wheels: FarfisaWheels,
    tabs: Option<FarfisaTabTables>,
    /// The tab switches the processor holds (`None`: the registration of the model install).
    mask: Option<u16>,
    /// The LFO setting of the layer and its phase.
    vibrato: Option<(u8, bool)>,
    lfo: FarfisaLfo,
    /// Fine tune the divider is tuned to (cents).
    tuned: f32,
    /// Transposed key registered by `note_on` of each note (`-1` = none).
    keys: [i16; 128],
    /// Crossfade gain of each held note.
    gains: [f32; 128],
    held: u32,
    /// Calls left to run after the last key-up (`u32::MAX` while a key is held).
    cooldown: u32,
    rows: [[f32; OSCILLATORS]; ROWS],
    ring: [f32; RING_LEN],
    queue: [f32; 2],
    pending: usize,
    hist: [f32; 4],
    pos: f64,
}

impl FarfisaKeys {
    /// All keys off on the image built from the user's OS update file (allocates the DM image;
    /// setup time only).
    pub(super) fn new(image: &FarfisaImage) -> Self {
        Self {
            fw: FarfisaFw::new(image),
            wheels: FarfisaWheels::new(),
            tabs: image.tabs.clone(),
            mask: None,
            vibrato: None,
            lfo: FarfisaLfo::default(),
            tuned: 0.0,
            keys: [-1; 128],
            gains: [0.0; 128],
            held: 0,
            cooldown: 0,
            rows: [[0.0; OSCILLATORS]; ROWS],
            ring: [0.0; RING_LEN],
            queue: [0.0; 2],
            pending: 0,
            hist: [0.0; 4],
            pos: 0.0,
        }
    }

    /// Writes the registration words of `drawbars` when the tab switches changed.
    pub(super) fn set_registration(&mut self, drawbars: &[u8; 9]) {
        let mask = tab_mask(drawbars);
        if self.mask == Some(mask) {
            return;
        }
        // the engine's pedal is neutral (open) on the level laws, not at the boot position
        self.fw.write(SWELL_AT, SWELL_OPEN.to_bits());
        if let Some(tabs) = &self.tabs {
            tabs.words(mask, |a, v| self.fw.write(a, v));
        }
        self.mask = Some(mask);
    }

    /// Writes the words of every held key for the number of keys down (`organ/farfisa_key_law.rs`).
    fn write_held(&mut self) {
        let weight = key_weight(self.held);
        for (note, &key) in self.keys.iter().enumerate() {
            if key >= 0 {
                self.fw.set_key(key as u32, weight * self.gains[note]);
            }
        }
        self.fw.set_bias(self.held);
    }

    /// Key-down of `note` at the transposed `key` with the crossfade gain `gain` (`0..=1`).
    pub(super) fn note_on(&mut self, note: usize, key: i32, gain: f32) {
        if !(MIN_KEY..=MAX_KEY).contains(&key) || self.keys[note] >= 0 {
            return;
        }
        self.keys[note] = key as i16;
        self.gains[note] = gain;
        self.held += 1;
        self.write_held();
        self.cooldown = u32::MAX;
    }

    /// Key-up of `note` (the key registered at its key-down).
    pub(super) fn note_off(&mut self, note: usize) {
        let key = self.keys[note];
        if key < 0 {
            return;
        }
        self.keys[note] = -1;
        self.fw.set_key(key as u32, 0.0);
        self.held -= 1;
        self.write_held();
        if self.held == 0 {
            self.cooldown = RING_DOWN_CALLS;
        }
    }

    /// Releases every key and drops the pending output (a stage handed to another layer).
    pub(super) fn release_all(&mut self) {
        for note in 0..self.keys.len() {
            self.note_off(note);
        }
        self.cooldown = 0;
        self.pending = 0;
        self.hist = [0.0; 4];
        self.pos = 0.0;
    }

    /// `true` while a key is held or the machine still rings down.
    pub(super) fn active(&self) -> bool {
        self.cooldown > 0 || self.pending > 0
    }

    /// Retunes the divider (`fine` cents; changes are rare, setup-time cost only).
    fn tune(&mut self, fine: f32) {
        if (fine - self.tuned).abs() > 1e-6 {
            self.wheels.retune(DSP_FRAME_RATE as f32, fine);
            self.tuned = fine;
        }
    }

    /// `(program type, vibrato on)` of the generator's LFO, `None` for the unmodulated divider.
    pub(super) fn set_vibrato(&mut self, setting: Option<(u8, bool)>) {
        if self.vibrato.is_some() && setting.is_none() {
            self.wheels.set_multiplier(super::farfisa_lfo::UNIT);
        }
        self.vibrato = setting;
    }

    /// Drops the modulated steps (the switch changed).
    pub(super) fn stop_vibrato(&mut self) {
        self.set_vibrato(None);
    }

    /// One call of the firmware: two divider frames in, two output samples out.
    fn call(&mut self) -> [f32; 2] {
        if self.cooldown != u32::MAX {
            self.cooldown = self.cooldown.saturating_sub(1);
        }
        if let Some((kind, on)) = self.vibrato {
            let k = self.lfo.advance(1.0, kind, on);
            self.wheels.set_multiplier(k);
        }
        for frame in 0..2 {
            self.wheels.advance_rows(&mut self.rows);
            // the ring index `12 r + n` is the flat index of `rows[r][n]`, and the `RING_LEN` words
            // are exactly the (row, oscillator) pairs the ladders have
            self.ring
                .copy_from_slice(&self.rows.as_flattened()[..RING_LEN]);
            self.fw.set_ring(frame, &self.ring);
        }
        self.fw.step()
    }

    /// Next output sample at the DSP rate.
    fn dsp_sample(&mut self) -> f32 {
        if self.pending == 0 {
            self.queue = self.call();
            self.pending = 2;
        }
        let v = self.queue[2 - self.pending];
        self.pending -= 1;
        v
    }

    /// One output sample (before the level law) at the host rate.
    pub(super) fn process(&mut self, sample_rate: f32, fine: f32) -> f32 {
        if !self.active() {
            return 0.0;
        }
        self.tune(fine);
        while self.pos >= 1.0 {
            self.hist = [self.hist[1], self.hist[2], self.hist[3], self.dsp_sample()];
            self.pos -= 1.0;
        }
        let y = cubic(&self.hist, self.pos as f32);
        self.pos += DSP_FRAME_RATE / f64::from(sample_rate);
        y
    }

    /// `n` raw output samples at the DSP rate (tests).
    #[cfg(test)]
    pub(super) fn dsp_block(&mut self, n: usize) -> Vec<f32> {
        (0..n).map(|_| self.dsp_sample()).collect()
    }
}

impl OrganLayer {
    /// Switches the Farfisa processor stage (setup time: allocates the stage on first use).
    ///
    /// The routine and its DM image come from the user's own OS update file, named by
    /// `NS4_WAVE_TABLES` or the saved app setting (D128, D129). Without a readable file the stage
    /// is not built: `farfisa_processor` stays as requested, [`Self::farfisa_firmware_loaded`] is
    /// `false` and the layer plays its non-firmware Farfisa model (D22).
    pub fn set_farfisa_processor(&mut self, on: bool) {
        if on && self.farfisa_keys.is_none() {
            self.farfisa_keys = self.parts.farfisa.take();
        }
        let image = if on && self.farfisa_keys.is_none() && self.parts.may_load() {
            from_env().ok().flatten()
        } else {
            None
        };
        self.set_farfisa_processor_with(on, image.as_deref());
    }

    /// [`Self::set_farfisa_processor`] with an explicit image (`None`: no OS update file).
    pub(super) fn set_farfisa_processor_with(&mut self, on: bool, image: Option<&FarfisaImage>) {
        self.farfisa_processor = on;
        if let (true, None, Some(image)) = (on, &self.farfisa_keys, image) {
            self.farfisa_keys = Some(Box::new(FarfisaKeys::new(image)));
        }
    }

    /// `true` when the firmware Farfisa stage exists (the OS update file was read); `false` when
    /// it was switched on without one and the non-firmware model plays.
    pub fn farfisa_firmware_loaded(&self) -> bool {
        self.farfisa_keys.is_some()
    }

    /// `true` when the Farfisa processor stage replaces the drawbar sum of this layer.
    pub(super) fn farfisa_keys_active(&self) -> bool {
        self.farfisa_processor
            && self.farfisa_keys.is_some()
            && self.model == OrganModel::Farfisa
            && self.effective_tone_source() == ToneWheelSource::FarfisaWheels
    }

    /// Key event hook of `note_on_with_gain` / `note_off`.
    pub(super) fn farfisa_key(&mut self, note: usize, down: bool, gain: f32) {
        let oct = i32::from(self.octave_steps()) * 12;
        if let Some(k) = self.farfisa_keys.as_mut() {
            if down {
                k.note_on(note, note as i32 + oct, gain);
            } else {
                k.note_off(note);
            }
        }
    }

    /// `true` while the stage still carries signal.
    pub(super) fn farfisa_keys_sounding(&self) -> bool {
        self.farfisa_keys_active() && self.farfisa_keys.as_ref().is_some_and(|k| k.active())
    }

    /// Output of the key stage (level law of the firmware paths, `L`).
    pub(super) fn sum_farfisa_keys(&mut self) -> f32 {
        let level = self.weight_level * self.level_law().bus_gain();
        let vibrato = self.farfisa_lfo_setting();
        let drawbars = *self.active_drawbars();
        if let Some(k) = self.farfisa_keys.as_mut() {
            k.set_vibrato(vibrato);
            k.set_registration(&drawbars);
        }
        let (fs, fine) = (
            self.sample_rate,
            super::vibrato_bank::clamp_fine_tune(self.effective_fine_cents()),
        );
        level
            * self
                .farfisa_keys
                .as_mut()
                .map_or(0.0, |k| k.process(fs, fine))
    }
}

#[cfg(test)]
mod tests {
    use super::super::farfisa_key_law::bias;
    use super::*;

    #[test]
    fn the_ring_is_the_flattened_row_table_without_the_missing_ninth_rows() {
        // `call` copies `rows.as_flattened()[..RING_LEN]` into the ring: the ring index `12 r + n`
        // of every (row, oscillator) pair a ladder has must be exactly `0..RING_LEN`, and the
        // pairs a ladder lacks (row 8 of oscillators 2 to 11) lie behind it
        use super::super::farfisa_wheels::rows_of;
        let pairs = |present: bool| -> Vec<usize> {
            (0..ROWS)
                .flat_map(|r| (0..OSCILLATORS).map(move |n| (r, n)))
                .filter(|&(r, n)| (r < rows_of(n)) == present)
                .map(|(r, n)| 12 * r + n)
                .collect()
        };
        assert_eq!(pairs(true), (0..RING_LEN).collect::<Vec<_>>());
        assert!(pairs(false).iter().all(|&k| k >= RING_LEN));
    }

    #[test]
    fn every_held_key_is_rewritten_for_the_number_of_keys_down() {
        let mut s = FarfisaKeys::new(&crate::organ::farfisa_fw::synthetic_image());
        let one_bias = {
            s.note_on(60, 60, 1.0);
            f32::from_bits(s.fw.key_and_bias_words(60).1)
        };
        let check = |s: &FarfisaKeys, keys: &[u32]| {
            let n = keys.len() as u32;
            for &k in keys {
                let (weight, bias_word) = s.fw.key_and_bias_words(k);
                assert_eq!(weight, key_weight(n).to_bits(), "key {k} of {n}");
                assert_eq!(bias_word, bias(one_bias, n).to_bits(), "bias of {n}");
            }
        };
        check(&s, &[60]);
        s.note_on(64, 64, 1.0);
        check(&s, &[60, 64]);
        s.note_on(67, 67, 1.0);
        check(&s, &[60, 64, 67]);
        s.note_off(60);
        check(&s, &[64, 67]);
        assert_eq!(s.fw.key_and_bias_words(60).0, 0);
        s.note_off(64);
        s.note_off(67);
        assert_eq!(s.fw.key_and_bias_words(67), (0, 0));
    }

    #[test]
    fn each_layer_counts_its_own_keys() {
        let image = crate::organ::farfisa_fw::synthetic_image();
        let (mut a, mut b) = (FarfisaKeys::new(&image), FarfisaKeys::new(&image));
        for note in [60, 64, 67] {
            a.note_on(note, note as i32, 1.0);
        }
        b.note_on(60, 60, 1.0);
        assert_eq!(a.fw.key_and_bias_words(60).0, key_weight(3).to_bits());
        assert_eq!(b.fw.key_and_bias_words(60).0, key_weight(1).to_bits());
    }

    #[test]
    fn idle_stage_is_silent_and_a_key_makes_it_active_until_the_ring_down_ends() {
        let mut s = FarfisaKeys::new(&crate::organ::farfisa_fw::synthetic_image());
        assert!(!s.active());
        assert_eq!(s.process(48_000.0, 0.0), 0.0);
        s.note_on(60, 60, 1.0);
        assert!(s.active());
        s.note_off(60);
        assert_eq!(s.cooldown, RING_DOWN_CALLS);
        for _ in 0..(2 * RING_DOWN_CALLS as usize + 4) {
            s.dsp_sample();
        }
        assert!(!s.active());
    }

    #[test]
    fn a_registration_reaches_the_processor_once_per_tab_change() {
        let mut image = crate::organ::farfisa_fw::synthetic_image();
        let mut s = FarfisaKeys::new(&image);
        s.set_registration(&[8; 9]);
        assert_eq!(
            s.mask,
            Some(0x1FF),
            "no tables: the install registration stays"
        );
        assert_eq!(
            (SWELL_OPEN * crate::organ::output_level::swell_word(100)).to_bits(),
            0x3F6E_0980,
            "the image word is the boot pedal's"
        );
        image.tabs = Some(crate::organ::farfisa_tabs::tests::synthetic_tables());
        let mut s = FarfisaKeys::new(&image);
        s.set_registration(&[8, 0, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(s.mask, Some(1));
        s.set_registration(&[4, 3, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(s.mask, Some(1), "the same switches");
    }

    #[test]
    fn fine_tune_retunes_the_divider_once() {
        let mut s = FarfisaKeys::new(&crate::organ::farfisa_fw::synthetic_image());
        s.note_on(60, 60, 1.0);
        s.process(48_000.0, 25.0);
        assert_eq!(s.tuned, 25.0);
    }
}

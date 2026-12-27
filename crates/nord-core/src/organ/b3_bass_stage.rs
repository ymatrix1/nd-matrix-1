//! B3 Bass stage: the firmware generator `0x121BBE` and processor `0x122296` at the DSP rate (opt-in).
//!
//! Spec: `docs/specs/organ-engine.md` section 3.1.9. Research: `docs/research/organ-farfisa-bass.md`
//! s15. Opt-in (`OrganLayer::set_b3_bass_processor`, `--b3-bass-processor on`), only on the `B3`
//! model in Bass mode and without a processor tail (the stage is the tail of this model).
//!
//! The layer hooks are in [`super::b3_bass_layer`].
//!
//! The stage runs the decoded firmware routines (`b3_bass_fw`: scanner, lattice sections, delay
//! taps, biquads, DC blocker, 40 bit float) on a DM image of the installed model 5, both built at
//! setup time from the user's own OS update file (D128, no file: no stage), and feeds them
//! the state the ARM would write. The Bass takes the ARM's own key routines
//! ([`super::b3_bass_alloc`]: windows, `G`, generator weights and envelope voices, on key-down and
//! key-up). The B3 stage writes the windows and `G` ([`super::b3_fw_keys`]), the generator weights
//! ([`super::b3_bass_gen`]) and the captured voice records ([`super::b3_bass_voice`]). Two output samples per call at the DSP frame rate
//! ([`super::farfisa_wheels::DSP_FRAME_RATE`]) are resampled to the host rate (cubic Hermite).
//!
//! Tags: routines VERIFIED (bit exact against `sharc-chain` for the recorded states); the Bass key
//! writes VERIFIED against the ARM (`b3_bass_alloc`); B3 stage drawbar and percussion harmonic
//! tables VERIFIED (ARM runs, D466), its voice record jitter, slot reuse, voice records of other
//! drawbar groups and the `G` resync after a key-up ASSUMED. ASSUMED: the voice clock counts
//! firmware calls and stands still while the stage idles.
//! Checks: `single_key_and_chord_lines_follow_the_oracle_goldens`, `a_mixed_registration_equals_the_arm_run`.

use super::b3_bass_alloc::BassAlloc;
use super::b3_bass_fw::{BassImage, Machine, B3_INSTALL_DELTA};
use super::b3_bass_gen::GenWeights;
use super::b3_bass_voice::{word_addr, VoiceTable, SLOTS};
use super::b3_fw_keys::B3Keys;
use super::b3_key_alloc::B3Alloc;
use super::b3_key_alloc::{GATE, GATE_RELEASED};
use super::b3_perc_fw::for_each_perc_word;
use super::b3_scanner::ScannerTables;
use super::b3_voice_pool::{GEN_BASE, G_WORD, WINDOW};
use super::farfisa_wheels::DSP_FRAME_RATE;
use crate::engine::TonewheelMode;

/// Keys `24..=108` carry key-down tables.
const MIN_KEY: i32 = 24;
const MAX_KEY: i32 = 108;
/// Window 1 / window 2 / generator weight / `G` words.
///
/// VERIFIED: the addresses of the ARM key routines, the same constants the ARM golden scripts of
/// `b3_bass_alloc` and `b3_key_alloc` hash; the generator weight of note 36 is wheel 24.
/// Check: `single_key_and_chord_lines_follow_the_oracle_goldens`.
const W1_ADDR: u32 = WINDOW[0];
const W2_ADDR: u32 = WINDOW[1];
const GEN_ADDR: u32 = GEN_BASE + 24;
const G_ADDR: u32 = G_WORD[0];
/// Generator weight wheels `36..=114`.
const GEN_NOTES: std::ops::RangeInclusive<usize> = 36..=114;
/// Percussion gate `DM 0xB44C2` of the B3 processor: the envelope recharges while it is positive.
/// VERIFIED: the ARM writes 0 while keys are held and this word after the last key-up (D465);
/// shared with `b3_key_alloc`, whose ARM golden hashes both.
/// Check: `percussion_settings_write_the_block_and_the_keys_drive_the_gate`.
const GATE_ADDR: u32 = GATE;
/// Percussion envelope `DM 0xB44B4`; its charge law has a fixed point above 1 and clamps there
/// (VERIFIED, `b3_bass_fw::perc_env_oracle`).
/// Checks: `the_envelope_word_follows_the_affine_law_of_the_block`,
/// `percussion_settings_write_the_block_and_the_keys_drive_the_gate`.
const ENV_ADDR: u32 = 0xB_44B4;
/// ASSUMED: calls to keep running after the last key-up (about 0.46 s) before the stage idles.
const RING_DOWN_CALLS: u32 = 10_000;

/// Ticks of the ARM counter `0x80001DC0` (24 kHz, D130) per firmware call (two DSP frames).
const TICKS_PER_CALL: f64 = 2.0 * 24_000.0 / DSP_FRAME_RATE;
/// Tick of a fresh stage: past the end of every never used voice.
const FIRST_TICK: u64 = 1 << 20;

/// Catmull-Rom interpolation between `h[1]` and `h[2]` at `mu` in `[0, 1)`.
pub(super) fn cubic(h: &[f32; 4], mu: f32) -> f32 {
    let (a, b, c, d) = (h[0], h[1], h[2], h[3]);
    let m1 = 0.5 * (c - a);
    let m2 = 0.5 * (d - b);
    let (mu2, mu3) = (mu * mu, mu * mu * mu);
    (2.0 * mu3 - 3.0 * mu2 + 1.0) * b
        + (mu3 - 2.0 * mu2 + mu) * m1
        + (-2.0 * mu3 + 3.0 * mu2) * c
        + (mu3 - mu2) * m2
}

#[path = "b3_bass_stage_arm.rs"]
mod arm;

/// State of the stage: the firmware machine, the key tables and the resampler.
#[derive(Debug, Clone)]
pub(super) struct B3BassStage {
    machine: Machine,
    /// The ARM's Bass key routines (the Bass model). `None` for the B3 stage, which writes the
    /// record path fields below.
    alloc: Option<Box<BassAlloc>>,
    /// The ARM's B3 key routines (B3 stage, `None`: tables not in the OS file).
    key_alloc: Option<Box<B3Alloc>>,
    /// Key events go through `key_alloc` instead of the captured records (`--b3-voice-alloc`).
    arm_keys: bool,
    /// Firmware calls run, the clock of the voice allocator.
    calls: u64,
    gen: GenWeights,
    voices: VoiceTable,
    /// Key-down tables of the model: window words and `G` per drawbar footage.
    pub(super) tables: B3Keys,
    /// The stage runs the B3 processor `0x121E2B`, not the Bass.
    pub(super) is_b3: bool,
    /// Percussion on the 3rd harmonic.
    third: bool,
    /// Vibrato type the scanner is programmed for (`None`: crossfade shut), and its tables.
    pub(super) scanner: Option<u8>,
    pub(super) scanner_tables: ScannerTables,
    /// B3 percussion `(enabled, fast, soft)` written into the coefficient block.
    percussion: (bool, bool, bool),
    /// Transposed key registered by `note_on` of each note (`-1` = none).
    keys: [i16; 128],
    /// Key-downs since the last idle period (selects the voice slot).
    presses: usize,
    /// Calls left to run after the last key-up.
    cooldown: u32,
    /// Output samples of the last call not yet consumed (`pending` of them, oldest first).
    queue: [f32; 2],
    pending: usize,
    hist: [f32; 4],
    /// Position of the next host sample between `hist[1]` and `hist[2]`.
    pos: f64,
}

impl B3BassStage {
    /// Builds the machine from the image of the user's OS update file (setup time only:
    /// allocates and compiles the rows).
    pub(super) fn new(image: &BassImage) -> Self {
        let mut s = Self::record(image, VoiceTable::new_b3(), B3Keys::new(&image.keys));
        s.alloc = Some(Box::new(BassAlloc::new(image.alloc.clone())));
        s
    }

    /// The Bass stage fed with the record 0 key-down of the oracle captures instead of the ARM's
    /// Bass object, the state the line goldens of the firmware machine were taken with.
    #[cfg(test)]
    pub(super) fn new_record(image: &BassImage) -> Self {
        Self::record(image, VoiceTable::new(), B3Keys::new_bass(&image.keys))
    }

    fn record(image: &BassImage, voices: VoiceTable, tables: B3Keys) -> Self {
        let mut machine = Machine::new();
        machine.load_image(&image.csv);
        machine.set_programs(Some(&image.gen), &image.proc);
        machine.enable_native();
        Self {
            machine,
            alloc: None,
            key_alloc: None,
            arm_keys: false,
            calls: 0,
            gen: GenWeights::new(&image.alloc),
            voices,
            tables,
            is_b3: false,
            third: false,
            scanner: None,
            scanner_tables: image.scanner.clone(),
            percussion: (false, false, false),
            keys: [-1; 128],
            presses: 0,
            cooldown: 0,
            queue: [0.0; 2],
            pending: 0,
            hist: [0.0; 4],
            pos: 0.0,
        }
    }

    /// Folded 3rd harmonic percussion words of the top keys on or off; rewrites the state words
    /// when it changed.
    pub(super) fn set_top_fold(&mut self, on: bool) {
        if self.tables.set_top_fold(on) {
            self.push_state();
        }
    }

    /// Switches the fast (f64) mode of the native Bass routines on or off (D299).
    pub(super) fn set_fast(&mut self, fast: bool) {
        self.machine.set_native_fast(fast);
    }

    /// The B3 stage: generator `0x121BBE` and processor `0x121E2B` on the Bass image plus the
    /// model 0 install delta (research `b3-stage-fw.md`).
    pub(super) fn new_b3(image: &BassImage) -> Self {
        let mut s = Self::record(image, VoiceTable::new_b3(), B3Keys::new(&image.keys));
        s.machine.load_image(B3_INSTALL_DELTA);
        s.machine.set_programs(Some(&image.gen), &image.b3);
        // native generator (the Bass one) and B3 processor, exact unless `set_fast`
        s.machine.enable_native();
        s.is_b3 = true;
        s.key_alloc = image
            .key_alloc
            .clone()
            .map(|t| Box::new(B3Alloc::new(image.alloc.clone(), t, &image.keys)));
        s
    }

    /// Writes the held-key state words into the machine DM.
    fn push_state(&mut self) {
        let m = &mut self.machine;
        let (w1, w2) = self.tables.windows();
        for (k, &v) in w1.iter().enumerate() {
            m.wr_f(W1_ADDR + k as u32, v);
        }
        for (k, &v) in w2.iter().enumerate() {
            m.wr_f(W2_ADDR + k as u32, v);
        }
        for note in GEN_NOTES {
            m.wr_f(GEN_ADDR + (note - 36) as u32, self.gen.weight(note));
        }
        m.wr_f(G_ADDR, self.tables.g());
    }

    /// Percussion settings of the B3 processor: the coefficient block the ARM sends for them
    /// ([`for_each_perc_word`]). Off is level 0 and dry gain 1.0, which the installed image holds.
    pub(super) fn set_percussion(&mut self, enabled: bool, fast: bool, soft: bool) {
        let next = (enabled, enabled && fast, enabled && soft);
        if !self.is_b3 || next == self.percussion {
            return;
        }
        self.percussion = next;
        if enabled {
            let machine = &mut self.machine;
            for_each_perc_word(true, fast, soft, |word, value| machine.wr(word, value));
        } else {
            for (word, value) in [(0xB_44BE, 0), (0xB_44C0, 1.0f32.to_bits()), (0xB_44EB, 0)] {
                self.machine.wr(word, value);
            }
        }
    }

    /// The B3 processor's dry gain `DM 0xB44C0` over the value of the percussion block
    /// (`OrganLayer::percussion_dry_word`).
    pub(super) fn set_percussion_dry(&mut self, dips: bool) {
        if self.is_b3 {
            // the ARM's own words (`b3_perc_fw::for_each_perc_word`): 0.7 is one ulp under `0.7f32`
            let word = if dips { 0x3F33_3332 } else { 0x3F80_0000 };
            self.machine.wr(0xB_44C0, word);
        }
    }

    /// Drawbar levels and percussion harmonic of the key tables; held keys are replayed into the
    /// machine at once (a move or the first render after a key-down must reach the DM words).
    pub(super) fn set_registration(&mut self, d: &[u8; 9], third: bool) {
        if let Some(a) = self.alloc.as_mut() {
            let machine = &mut self.machine;
            a.set_drawbars(d[0], d[1], &mut |at, v| machine.wr(at, v));
            return;
        }
        if self.arm_keys {
            return self.arm_registration(d, third);
        }
        self.third = third;
        if self.tables.set_registration(d, self.third) {
            self.push_state();
        }
    }

    /// Tonewheel Mode of the periodic leakage of the ARM's Bass object ([`TonewheelMode::Clean`]:
    /// none). Nothing on the B3 stage.
    pub(super) fn set_leak(&mut self, mode: TonewheelMode) {
        if let Some(a) = self.alloc.as_mut() {
            a.set_leak_mode(mode);
        }
    }

    /// The firmware machine (tests).
    #[cfg(test)]
    pub(super) fn machine(&self) -> &Machine {
        &self.machine
    }

    /// The firmware machine, writable (scanner words, oracle tests).
    pub(super) fn machine_mut(&mut self) -> &mut Machine {
        &mut self.machine
    }

    /// Key-down of `note` at the transposed `key`.
    pub(super) fn note_on(&mut self, note: usize, key: i32) {
        if !(MIN_KEY..=MAX_KEY).contains(&key) || self.keys[note] >= 0 {
            return;
        }
        let now = self.now();
        if let Some(a) = self.alloc.as_mut() {
            let machine = &mut self.machine;
            a.key_on(key as usize, now, &mut |at, v| machine.wr(at, v));
            self.keys[note] = key as i16;
            self.cooldown = u32::MAX;
            return;
        }
        // The instrument's processor runs all the time, so between keys the envelope is charged.
        // An idle stage does not run: start such a key-down from the full envelope.
        if self.is_b3 && self.cooldown == 0 {
            self.machine.wr_f(ENV_ADDR, 1.0);
        }
        if self.arm_keys {
            return self.arm_key_on(note, key, now);
        }
        if !self.keys.iter().any(|&k| k >= 0) {
            self.presses = 0;
        }
        self.keys[note] = key as i16;
        self.tables.key_down(key as u8);
        self.gen.key_down(key as usize);
        if let Some(words) = self.voices.words(key as usize, self.third) {
            let slot = self.presses % SLOTS;
            for (i, &w) in words.iter().enumerate() {
                self.machine.wr(word_addr(slot, i), w);
            }
        }
        self.presses += 1;
        self.push_state();
        if self.is_b3 {
            self.machine.wr(GATE_ADDR, 0);
        }
        self.cooldown = u32::MAX;
    }

    /// Key-up of `note` (the key registered at its key-down).
    pub(super) fn note_off(&mut self, note: usize) {
        let key = self.keys[note];
        if key < 0 {
            return;
        }
        self.keys[note] = -1;
        let now = self.now();
        if let Some(a) = self.alloc.as_mut() {
            // two notes can reach one key (an octave shift): it is up with the last of them
            if !self.keys.contains(&key) {
                let machine = &mut self.machine;
                a.key_off(key as usize, now, &mut |at, v| machine.wr(at, v));
            }
        } else if self.arm_keys {
            self.arm_key_off(key, now);
        } else {
            self.tables.key_up(key as u8);
            self.gen.key_up(key as usize);
            self.push_state();
        }
        if !self.keys.iter().any(|&k| k >= 0) {
            // the ARM's key routines release the percussion gate themselves
            if self.is_b3 && !self.arm_keys {
                self.machine.wr(GATE_ADDR, GATE_RELEASED);
            }
            self.cooldown = RING_DOWN_CALLS;
        }
    }

    /// Releases every key and drops the pending output (a stage handed to another layer). The
    /// filter memory of the machine stays, as it does when the option is switched off and on.
    pub(super) fn release_all(&mut self) {
        for note in 0..self.keys.len() {
            self.note_off(note);
        }
        if let Some(a) = self.alloc.as_mut() {
            let machine = &mut self.machine;
            a.silence(&mut |at, v| machine.wr(at, v));
            // every key is up: take the leak of the last run back out of the windows
            a.run_leak(&mut |at, v| machine.wr(at, v));
        }
        self.arm_silence();
        self.cooldown = 0;
        self.pending = 0;
        self.hist = [0.0; 4];
        self.pos = 0.0;
    }

    /// `true` while a key is held or the machine still rings down.
    pub(super) fn active(&self) -> bool {
        self.cooldown > 0
    }

    /// The ARM tick of the next key event.
    fn now(&self) -> u64 {
        FIRST_TICK + (self.calls as f64 * TICKS_PER_CALL) as u64
    }

    /// One call of the firmware (two output samples at the DSP rate).
    fn call(&mut self) -> [f32; 2] {
        if self.cooldown != u32::MAX {
            self.cooldown = self.cooldown.saturating_sub(1);
        }
        self.calls += 1;
        let now = self.now();
        if let Some(a) = self.alloc.as_mut() {
            let machine = &mut self.machine;
            a.tick(now, &mut |at, v| machine.wr(at, v));
        }
        self.machine.step()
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
    pub(super) fn process(&mut self, sample_rate: f32) -> f32 {
        if self.cooldown == 0 && self.pending == 0 {
            return 0.0;
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cubic_reproduces_a_line_and_the_end_points() {
        let h = [0.0, 1.0, 2.0, 3.0];
        assert!((cubic(&h, 0.5) - 1.5).abs() < 1e-6);
        assert_eq!(cubic(&h, 0.0), 1.0);
        assert!((cubic(&h, 0.999_999) - 2.0).abs() < 1e-4);
    }

    #[test]
    fn voice_slots_cycle_over_five_presses() {
        let mut s = B3BassStage::new_record(&super::super::b3_bass_fw::synthetic_image());
        for (n, k) in [
            (60usize, 60i32),
            (64, 64),
            (67, 67),
            (72, 72),
            (76, 76),
            (79, 79),
        ] {
            s.note_on(n, k);
        }
        // the sixth press reuses slot 0: the record of key 79 sits at `0x954E6`
        let first = s.machine.rd(super::super::b3_bass_voice::word_addr(0, 4));
        let want = s.voices.words(79, false).unwrap()[4];
        assert_eq!(first, want);
        assert!(s.active());
    }
}

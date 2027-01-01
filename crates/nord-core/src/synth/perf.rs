//! Synth performance features: Gate (rhythmic gate), Pattern, KB Hold, KB Sync and
//! Master Clock sync of the Arpeggiator/Gate and LFO rates (manual p.35-37).
//!
//! Every field defaults to "off", so a layer that never touches `perf` renders exactly as before.

use super::key_velocity::key_velocity_g;
use super::*;

pub use super::pattern_presets::{
    GatePattern, PATTERN_PRESETS, PATTERN_PRESET_COUNT, PATTERN_PRESET_MAX,
};

/// Added to the key byte `g` of an accented step.
/// VERIFIED: `moveq r2, #0x38` in the arp listener `0xC0123A18`, and the key words of a factory
/// program at four velocities are `min(g + 0x38, 127)` on every accented step but the first after
/// the key press (`tools/arm_arp_accent.py`, `docs/research/data/arp-accent.csv`).
pub const ACCENT_KEY_G: u8 = 0x38;

/// The lowest MIDI velocity whose key byte reaches `min(g(velocity) + ACCENT_KEY_G, 127)`.
/// The engine carries velocities, not key bytes, so the result can sit up to 2 steps of `g` high
/// (test `the_accent_law_reaches_the_firmware_key_byte`).
pub(super) fn accent_law_velocity(velocity: u8) -> u8 {
    let target = (key_velocity_g(velocity) + ACCENT_KEY_G).min(127);
    (velocity.min(127)..127)
        .find(|&v| key_velocity_g(v) >= target)
        .unwrap_or(127)
}

/// Plain gate (Pattern off): the `E` code (4 eighths) on every step.
/// VERIFIED: with the firmware gate (default, D168) `E` lasts 2/3 of the step, measured on 53 ARM
/// layers (`docs/research/arp-gate-flag-trace.md`). ASSUMED (legacy gate only): 50 % duty.
/// Check: `firmware_gate_mode_is_open_two_thirds_of_a_step` (Gate mode, Pattern off).
const PLAIN_GATE_EIGHTHS: u8 = 4;

/// Time constant of the firmware gate smoother, seconds; ENV does not change it.
/// VERIFIED: the SHARC pass preamble runs `g += 0.005 (G - g)` once per pass (2 SY frames at
/// 43,402.34 Hz), so `tau = 2 / 43402.34 / -ln(1 - 0.005) = 9.19 ms`; fit of the replayed ORG core 2
/// layer-mix multiplier on both edges by `tools/gate_edge_probe.py` (PR 641,
/// `docs/research/gate-float-consumer.md`), 0.005 per pass for rise and fall. The pass length of
/// 2 frames is VERIFIED (D237, `docs/research/synth-env-pass-period.md`).
const GATE_FIRMWARE_TAU_S: f32 = 2.0 / 43_402.344 / 0.005_012_542;

/// Master Clock subdivision selected by the Rate knob when synced (manual p.37, "1/2 .. 1/32,
/// T = triplet").
///
/// VERIFIED: the first nine entries are the firmware's nine Master Clock grids, ratio for ratio
/// (`docs/research/data/arp-grid-steps.csv`, `tools/arp_grid_tables.py`, test
/// `the_first_nine_divisions_are_the_firmware_grids`); the absolute unit (entry 6 = 1/16) is
/// EMPIRICAL (manual and video, `arp-fw-vs-native.md`). ASSUMED: the tenth entry (1/32 triplet)
/// has no firmware grid; no stored rate value reaches it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ClockDivision {
    Half,
    HalfT,
    Quarter,
    QuarterT,
    #[default]
    Eighth,
    EighthT,
    Sixteenth,
    SixteenthT,
    ThirtySecond,
    ThirtySecondT,
}

impl ClockDivision {
    /// Maps a host index `0..=9` (clamped) to a division.
    pub fn from_index(i: i32) -> Self {
        match i {
            0 => Self::Half,
            1 => Self::HalfT,
            2 => Self::Quarter,
            3 => Self::QuarterT,
            4 => Self::Eighth,
            5 => Self::EighthT,
            6 => Self::Sixteenth,
            7 => Self::SixteenthT,
            8 => Self::ThirtySecond,
            _ => Self::ThirtySecondT,
        }
    }

    /// The host index `0..=9` of this division (inverse of [`Self::from_index`]).
    pub fn index(self) -> u8 {
        match self {
            Self::Half => 0,
            Self::HalfT => 1,
            Self::Quarter => 2,
            Self::QuarterT => 3,
            Self::Eighth => 4,
            Self::EighthT => 5,
            Self::Sixteenth => 6,
            Self::SixteenthT => 7,
            Self::ThirtySecond => 8,
            Self::ThirtySecondT => 9,
        }
    }

    /// Length in quarter-note beats (a triplet is 2/3 of the straight value).
    pub fn beats(self) -> f32 {
        match self {
            Self::Half => 2.0,
            Self::HalfT => 2.0 * 2.0 / 3.0,
            Self::Quarter => 1.0,
            Self::QuarterT => 2.0 / 3.0,
            Self::Eighth => 0.5,
            Self::EighthT => 1.0 / 3.0,
            Self::Sixteenth => 0.25,
            Self::SixteenthT => 1.0 / 6.0,
            Self::ThirtySecond => 0.125,
            Self::ThirtySecondT => 1.0 / 12.0,
        }
    }
}

/// Gate, hold, sync and Master Clock state of one Synth layer.
#[derive(Debug, Clone)]
pub struct PerfState {
    /// KB Hold: notes keep sounding after the keys are lifted.
    pub kb_hold: bool,
    /// Per-layer exclusion from KB Hold (`Shift + KB Hold`).
    pub kb_hold_exclude: bool,
    /// KB Sync: a new note after all keys were lifted resets the arpeggio / gate (and LFO).
    pub kb_sync: bool,
    /// Arpeggiator / Gate step length follows `arp_division` of `master_bpm`.
    pub arp_clock_sync: bool,
    pub arp_division: ClockDivision,
    /// LFO period follows `lfo_division` of `master_bpm`.
    pub lfo_clock_sync: bool,
    pub lfo_division: ClockDivision,
    /// Master Clock tempo in BPM; the engine copies it in every frame.
    pub master_bpm: f32,
    /// Gate envelope hardness `0..1` (`0` = soft, `1` = on/off). Driven by the Range knob in Gate mode.
    pub gate_env: f32,
    /// Pattern on: Arp / Poly / Gate steps follow `pattern_preset`.
    pub pattern_on: bool,
    pub pattern_preset: u8,
    /// Use `custom` (PATTERN EDIT / ACCENT / PAN pages) instead of the preset.
    pub pattern_custom: bool,
    pub custom: CustomPattern,
    /// ZIG ZAG direction: jump two steps, then back one (Arp only).
    pub zigzag: bool,
    /// Fractional RANGE in thirds of an octave (`0..=2`) on top of `arp_octave_range`.
    pub range_extra_thirds: u8,
    /// Set when a KB Sync reset should also reset the Master Clock; the engine consumes it.
    pub clock_reset_pending: bool,
    pub(super) gate_counter: f32,
    /// The arpeggio / gate grid has passed its first point (time 0).
    pub(super) grid_started: bool,
    pub(super) gate_step: usize,
    pub(super) gate_level: f32,
    pub(super) cur_len: u8,
    /// The step that just started continues a `Q` tie (its note is already sounding).
    pub(super) tied_in: bool,
    /// The step that just started ties into the next one (gate code `Q`).
    pub(super) tie_out: bool,
    pub(super) cur_accent: bool,
    pub(super) cur_pan: PatternPan,
    /// Pan handed to the voice the arpeggiator is triggering (`0` for every other note).
    pub(super) voice_pan: f32,
    pub(super) phys_keys: [bool; 128],
    pub(super) hold_latched: bool,
}

impl PerfState {
    /// The custom pattern plays: it was edited (`pattern_custom`) or the preset dial is 0.
    ///
    /// VERIFIED: dial value 0 is not a table entry; the firmware restores the saved custom pattern
    /// words for it (`GlueArpPtnPreset` `0xC0102F30` / `0xC010FDAC`, `tools/ns4_arp_gate.py dial`).
    pub fn plays_custom(&self) -> bool {
        self.pattern_custom || self.pattern_preset == 0
    }
}

impl Default for PerfState {
    fn default() -> Self {
        Self {
            kb_hold: false,
            kb_hold_exclude: false,
            kb_sync: false,
            arp_clock_sync: false,
            arp_division: ClockDivision::default(),
            lfo_clock_sync: false,
            lfo_division: ClockDivision::default(),
            master_bpm: 120.0,
            gate_env: 0.5,
            pattern_on: false,
            pattern_preset: 0,
            pattern_custom: false,
            custom: CustomPattern::default(),
            zigzag: false,
            range_extra_thirds: 0,
            clock_reset_pending: false,
            gate_counter: 0.0,
            grid_started: false,
            gate_step: 0,
            gate_level: 1.0,
            cur_len: PLAIN_GATE_EIGHTHS,
            tied_in: false,
            tie_out: false,
            cur_accent: false,
            cur_pan: PatternPan::Center,
            voice_pan: 0.0,
            phys_keys: [false; 128],
            hold_latched: false,
        }
    }
}

impl SynthLayer {
    /// True when the arpeggiator (not the Gate) consumes incoming notes.
    pub(crate) fn arp_consumes_notes(&self) -> bool {
        !matches!(self.arp_mode, ArpMode::Off | ArpMode::Gate)
    }

    /// The arpeggio can start voices: it takes the notes and has some.
    pub(crate) fn arp_can_step(&self) -> bool {
        self.arp_consumes_notes() && self.held_keys.contains(&true)
    }

    /// The most voices one arpeggio step of this layer can start: a chord in Poly, else one.
    pub(crate) fn arp_step_voices(&self) -> usize {
        if !self.arp_can_step() {
            return 0;
        }
        if self.arp_mode != ArpMode::Poly {
            return 1;
        }
        let held = self.held_keys.iter().filter(|&&k| k).count();
        held.min(MAX_SYNTH_VOICES)
    }

    /// An arpeggio step is already due at the Master Clock tempo `master_bpm`.
    pub(crate) fn arp_step_due(&self, master_bpm: f32) -> bool {
        self.arp_sample_counter >= self.step_seconds_for(master_bpm)
    }

    /// KB Hold applies to this layer.
    pub(super) fn hold_active(&self) -> bool {
        self.perf.kb_hold && !self.perf.kb_hold_exclude
    }

    /// Arp / Gate step length in seconds.
    pub(super) fn step_seconds(&self) -> f32 {
        self.step_seconds_for(self.perf.master_bpm)
    }

    /// [`Self::step_seconds`] at a given Master Clock tempo.
    fn step_seconds_for(&self, master_bpm: f32) -> f32 {
        if self.perf.arp_clock_sync {
            self.perf.arp_division.beats() * 60.0 / master_bpm.clamp(30.0, 300.0)
        } else {
            // Arp speed: a 1/8 note at the displayed tempo `arp_rate_bpm` (`30 / D` s).
            // VERIFIED: the firmware plays one pattern record per clock grid point (`2**18` phase
            // units = `15 / D` s, player `0xC023B3EC`) and a step is two records, so a step is
            // `30 / D` s, the manual's 1/8 note (p.36). `tools/ns4_arp_player.py`, `arp_rate.rs`.
            arp_rate::step_seconds_at(self.arp_rate_bpm)
        }
    }

    /// Effective LFO rate: free `lfo_rate_hz`, or one cycle per `lfo_division` of the Master Clock
    /// (the host control). A synced program runs its own division ([`Self::program_lfo_division`]).
    pub(super) fn lfo_hz(&self) -> f32 {
        let bpm = self.perf.master_bpm.clamp(30.0, 300.0);
        if self.perf.lfo_clock_sync {
            bpm / (60.0 * self.perf.lfo_division.beats())
        } else if let Some(bin) = self.program_lfo_division() {
            super::fw_lfo::clock_hz(bin, bpm)
        } else {
            self.lfo_rate_hz
        }
    }

    /// The loaded program's synced LFO division, when `lfo_program_clock` or `fw_lfo_gen` is on.
    pub(super) fn program_lfo_division(&self) -> Option<u8> {
        self.lfo_clock_bin
            .filter(|_| self.lfo_program_clock || self.fw_lfo_gen)
    }

    pub(super) fn lfo_is_synced(&self) -> bool {
        self.perf.lfo_clock_sync || self.program_lfo_division().is_some()
    }

    /// Takes the next pattern step (gate length in eighths) and advances the pattern.
    ///
    /// Sets `tied_in` / `tie_out` from the firmware's pattern compiler rule (`0xC02424DC`): a `Q`
    /// step ties into the following step, never across the end of the pattern.
    fn next_pattern_len(&mut self) -> u8 {
        let custom = self.perf.custom;
        let preset = PATTERN_PRESETS[usize::from(self.perf.pattern_preset) % PATTERN_PRESET_COUNT];
        let plays_custom = self.perf.plays_custom();
        let len = if plays_custom {
            usize::from(custom.len.clamp(2, 16))
        } else {
            usize::from(preset.len)
        };
        let idx = self.perf.gate_step % len;
        self.perf.gate_step = (idx + 1) % len;
        let (gate, tie, accent, pan) = if plays_custom {
            (
                custom.gate[idx],
                custom.tie[idx],
                custom.accent[idx],
                custom.pan[idx],
            )
        } else {
            (preset.steps[idx], preset.tie[idx], false, preset.pan[idx])
        };
        self.perf.cur_accent = accent;
        self.perf.cur_pan = pan;
        self.perf.tied_in = self.perf.tie_out;
        self.perf.tie_out = tie && gate > 0 && idx + 1 < len;
        gate
    }

    /// Velocity of an arp/poly note: boosted on an accented pattern step.
    pub(super) fn accent_velocity(&self, velocity: u8) -> u8 {
        if !(self.perf.pattern_on && self.perf.cur_accent) {
            velocity
        } else if self.arp_accent_law {
            accent_law_velocity(velocity)
        } else {
            velocity.saturating_add(ACCENT_VELOCITY_BOOST).min(127)
        }
    }

    /// Pan position of the current pattern step (`0` unless a pattern is on).
    pub(super) fn step_pan(&self) -> f32 {
        if self.perf.pattern_on {
            self.perf.cur_pan.position()
        } else {
            0.0
        }
    }

    /// Arp/Poly: the previous step tied into the one that starts now, so its notes keep sounding.
    pub(super) fn pattern_keeps_notes(&self) -> bool {
        self.perf.pattern_on && self.perf.tie_out
    }

    /// Arp/Poly: advances the pattern at a step boundary; `true` when this step triggers no new
    /// note (a rest, or the continuation of a `Q` tie).
    pub(super) fn pattern_rest(&mut self) -> bool {
        if !self.perf.pattern_on {
            self.perf.tie_out = false;
            self.perf.tied_in = false;
            return false;
        }
        self.perf.cur_len = self.next_pattern_len();
        self.perf.cur_len == 0 || self.perf.tied_in
    }

    /// Arp/Poly with a pattern: ends the note after the step's gate length.
    pub(super) fn pattern_release(&mut self, step_sec: f32) {
        if self.arp_sample_counter / step_sec >= self.arp_gate_fraction(self.perf.cur_len) {
            self.release_arp_notes();
        }
    }

    /// Advances the rhythmic gate and its smoothed level (`ArpMode::Gate`).
    pub(super) fn tick_gate(&mut self, inv_fs: f32) {
        let step_sec = self.step_seconds();
        if !self.perf.grid_started {
            self.perf.grid_started = true;
            // EMPIRICAL (LLE, A:17): position 0 plays at time 0, not at the first boundary
            // (envelope correlation 0.41 to 0.67, `docs/research/sequencer-first-position.md`).
            if self.gate_pattern_start {
                self.perf.cur_len = self.step_len();
            }
        }
        self.perf.gate_counter += inv_fs;
        if self.perf.gate_counter >= step_sec {
            self.perf.gate_counter -= step_sec;
            self.perf.cur_len = self.step_len();
        }
        let phase = self.perf.gate_counter / step_sec;
        // VERIFIED (ARM probe, 1 program `Dual Gates.ns4p` at 120 BPM,
        // `docs/research/data/arm-dsp-events-dual-gates.json`, checked by
        // `tools/verify_synth_perf_tables.py`): in Gate mode the ARM sends the chord once
        // (`voice_on_ms = [0, 0, 0]`) and writes float 1.0 / 0.0 gate levels that stay open
        // `84.0 / 125.0 ms = 0.6720` of an `E` step (vs `2/3`, err `0.0053`, within 1 ms tick
        // rounding). Same fractions as the Arp / Poly gate (`arp_firmware_gate`); the legacy gate
        // keeps `eighths / 8`.
        let open = phase < self.arp_gate_fraction(self.perf.cur_len);
        let target = if open { 1.0 } else { 0.0 };
        let tau = if self.arp_firmware_gate {
            GATE_FIRMWARE_TAU_S
        } else {
            // ASSUMED (legacy gate): tau = 25 % of a step at ENV 0 down to 0.5 ms at ENV 1; the
            // manual only says "very soft" to "very hard".
            let env = self.perf.gate_env.clamp(0.0, 1.0);
            step_sec * 0.25 * (1.0 - env) + 0.0005
        };
        let coeff = 1.0 - (-inv_fs / tau).exp();
        self.perf.gate_level += (target - self.perf.gate_level) * coeff;
    }

    /// Gate length (eighths of a step) of the step that starts now.
    fn step_len(&mut self) -> u8 {
        if self.perf.pattern_on {
            self.next_pattern_len()
        } else {
            PLAIN_GATE_EIGHTHS
        }
    }

    /// Key press bookkeeping before the note is handled: KB Hold replacement and KB Sync reset.
    pub(super) fn on_key_down(&mut self, note_idx: usize) {
        let first = !self.perf.phys_keys.iter().any(|&k| k);
        if first {
            if self.perf.hold_latched {
                self.release_latched();
            }
            if self.perf.kb_sync {
                self.sync_reset();
            }
        }
        self.perf.phys_keys[note_idx] = true;
    }

    /// Voices with the gate open.
    #[cfg(test)]
    pub(crate) fn gated_voices(&self) -> usize {
        self.voices.iter().filter(|v| v.active && v.gate).count()
    }

    /// Seconds since note on of each voice with the gate open. A restarted voice reads 0.
    #[cfg(test)]
    pub(crate) fn gated_voice_ages(&self) -> Vec<f32> {
        self.voices
            .iter()
            .filter(|v| v.active && v.gate)
            .map(|v| v.age_sec)
            .collect()
    }

    /// Keys the layer counts as held, physically or by KB Hold: the chord the arpeggio plays.
    #[cfg(test)]
    pub(crate) fn held_notes(&self) -> Vec<u8> {
        (0..128u8)
            .filter(|&n| self.held_keys[usize::from(n)])
            .collect()
    }

    /// Releases every note that only KB Hold keeps alive (the switch itself is left alone).
    pub(crate) fn release_latched(&mut self) {
        for n in 0..128usize {
            if self.held_keys[n] && !self.perf.phys_keys[n] {
                self.held_keys[n] = false;
                for v in &mut self.voices {
                    if v.active && v.note as usize == n {
                        v.gate = false;
                    }
                }
            }
        }
        self.release_arp_notes();
        self.perf.hold_latched = false;
    }

    /// Per-frame check: KB Hold was switched off while notes were latched.
    pub(super) fn update_hold(&mut self) {
        if self.perf.hold_latched && !self.hold_active() {
            self.release_latched();
        }
    }

    /// KB Sync: restart the arpeggio / gate (first step fires at once) and the synced LFO.
    fn sync_reset(&mut self) {
        self.restart_step_grid();
        if self.lfo_is_synced() {
            self.reset_lfo_clock();
        }
        self.perf.clock_reset_pending = self.perf.arp_clock_sync || self.lfo_is_synced();
    }

    /// The Master Clock keyboard sync restarted the position: an arpeggiator or Gate that runs
    /// from it takes its first step at once. LFOs are left alone.
    ///
    /// VERIFIED (ARM, `tools/arm_master_restart.py`, `docs/research/master-clock-fw.md`): the
    /// restart reaches the three arpeggiator pattern players and the position word only.
    pub(crate) fn master_clock_restarted(&mut self) {
        if self.perf.arp_clock_sync && self.arp_mode != ArpMode::Off {
            self.restart_step_grid();
        }
    }

    /// The arpeggiator and Gate back at step 0, which the next frame plays.
    fn restart_step_grid(&mut self) {
        self.arp_sample_counter = self.step_seconds();
        self.arp_step = 0;
        // The reset point is a grid point of its own: nothing is left to take at time 0.
        self.perf.grid_started = true;
        self.perf.gate_counter = 0.0;
        self.perf.gate_step = 0;
        self.perf.tie_out = false;
        self.perf.tied_in = false;
        // Gate needs the length of the step that runs now. An Arp or Poly step reads the pattern
        // when it fires, so under the step law reading it here too would start the pattern at its
        // second step (VERIFIED: the ARM restarts at the first one, `arp-step-law.md` section 6).
        // Without the law the old read stays.
        // Check: `kb_sync_restarts_the_pattern_at_its_first_step`.
        if !(self.arp_step_law && self.arp_consumes_notes()) {
            self.perf.cur_len = self.step_len();
        }
    }

    /// Takes the pending Master Clock reset request (called by the engine).
    pub fn take_clock_reset(&mut self) -> bool {
        std::mem::take(&mut self.perf.clock_reset_pending)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_accent_law_reaches_the_firmware_key_byte() {
        for v in 1..=127u8 {
            let want = (key_velocity_g(v) + ACCENT_KEY_G).min(127);
            let got = key_velocity_g(accent_law_velocity(v));
            assert!(
                (want..=want.saturating_add(2)).contains(&got),
                "{v}: {got} for {want}"
            );
        }
        // the ARM run: g 4 -> 60, 41 -> 97, 98 -> 127
        assert!(accent_law_velocity(70) > 70 + ACCENT_VELOCITY_BOOST / 2);
    }

    #[test]
    fn the_accent_law_is_on_by_default_and_needs_an_accented_step() {
        let mut layer = SynthLayer::new(48_000.0);
        assert!(layer.arp_accent_law);
        layer.arp_accent_law = false;
        layer.perf.pattern_on = true;
        layer.perf.cur_accent = true;
        assert_eq!(layer.accent_velocity(70), 70 + ACCENT_VELOCITY_BOOST);
        layer.arp_accent_law = true;
        assert_eq!(layer.accent_velocity(70), accent_law_velocity(70));
        layer.perf.cur_accent = false;
        assert_eq!(layer.accent_velocity(70), 70);
    }

    #[test]
    fn division_lengths_in_beats() {
        assert_eq!(ClockDivision::Quarter.beats(), 1.0);
        assert_eq!(ClockDivision::Half.beats(), 2.0);
        assert_eq!(ClockDivision::Eighth.beats(), 0.5);
        assert!((ClockDivision::EighthT.beats() - 1.0 / 3.0).abs() < 1e-6);
        assert!((ClockDivision::ThirtySecondT.beats() - 1.0 / 12.0).abs() < 1e-6);
        assert_eq!(ClockDivision::from_index(0), ClockDivision::Half);
        assert_eq!(ClockDivision::from_index(99), ClockDivision::ThirtySecondT);
        for i in 0..=9 {
            assert_eq!(ClockDivision::from_index(i32::from(i)).index(), i);
        }
    }

    #[test]
    fn defaults_are_off() {
        let p = PerfState::default();
        assert!(!p.kb_hold && !p.kb_sync && !p.arp_clock_sync && !p.lfo_clock_sync);
        assert!(!p.pattern_on);
    }
}

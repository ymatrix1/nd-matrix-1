//! The arpeggiator's late first key (`SynthLayer::arp_late_key`, on by default since D1799,
//! `--legacy-synth-arp-late-key` turns it off; only under `arp_step_law`): the first key of an empty chord that arrives within 10 ms after a
//! note-on step plays that step at once (`docs/research/arp-late-key.md`).
//!
//! Not ported: with KB Sync on the ARM's grid also runs while no key is held. The native grid
//! stands still then, so only a step played with a key held can be missed. Nothing audible differs:
//! the restart cuts a late note as it starts (`--check`).
//!
//! VERIFIED: the window and the modes are in [`WINDOW_FILE`], which
//! `tools/arm_arp_late_key.py --check` compares with the running ARM (v1.66) and the test
//! `the_modes_and_the_window_match_the_arm_record` compares with this code.

use super::*;

/// The record both checks read: window in ticks and the outcome per arpeggiator setup.
#[cfg(test)]
pub(super) const WINDOW_FILE: &str = include_str!("arp_late_key.csv");

/// VERIFIED: the pattern listener `0xC0123A18` stores "now + 240" at every note-on step
/// (`tools/arm_arp_late_key.py --check`; strict: 239 ticks plays, 240 does not).
const WINDOW_TICKS: u64 = 240;

/// VERIFIED (D130): rate of the ARM counter `0x80001DC0` the window is counted in; the record's
/// window is 10 ms at this rate (`tools/arm_arp_late_key.py`, test
/// `the_modes_and_the_window_match_the_arm_record`).
const TICK_HZ: u64 = 24_000;

/// The last note-on step: its selector step number and the audio frame it fired on.
#[derive(Clone, Copy, Debug)]
pub(super) struct NoteStep {
    step: usize,
    frame: u64,
}

impl SynthLayer {
    /// Records a note-on step of the grid, with or without held keys. A pattern rest and a
    /// tied-into step give no note-on event and are not recorded.
    pub(super) fn note_step_fired(&mut self, step: usize) {
        self.arp_note_step = Some(NoteStep {
            step,
            frame: self.age_frame,
        });
    }

    /// A first key of an empty chord: plays the step it just missed, if it is still in the window.
    /// The step count does not move. Gate mode never gets here (`arp_consumes_notes`).
    ///
    /// VERIFIED (run): the step goes out without the pattern's accent and in the centre, also
    /// when the step carries both (`tools/arm_arp_late_key.py --check`).
    pub(super) fn play_late_key(&mut self, note: u8) {
        if !(self.arp_late_key && self.arp_step_law) {
            return;
        }
        let Some(last) = self.arp_note_step else {
            return;
        };
        let frames = self.age_frame.saturating_sub(last.frame);
        // Strict, in whole numbers: `frames / sample_rate < 240 / 24000`.
        if (frames * TICK_HZ) as f64 >= WINDOW_TICKS as f64 * f64::from(self.sample_rate) {
            return;
        }
        self.release_arp_notes();
        self.play_step_law(&[note], last.step, false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 10 ms at 48 kHz.
    const WINDOW: usize = 480;
    /// A key below every note the tests press: it keeps the grid's step apart from the late one.
    const PRIME: u8 = 36;

    /// Value of `item` in the ARM record.
    fn recorded(item: &str) -> u64 {
        WINDOW_FILE
            .lines()
            .find_map(|l| l.strip_prefix(item)?.strip_prefix(','))
            .unwrap_or_else(|| panic!("{item} is not in the record"))
            .parse()
            .unwrap()
    }

    fn layer(mode: ArpMode, late_key: bool) -> SynthLayer {
        let mut s = SynthLayer::new(48_000.0);
        s.arp_mode = mode;
        s.arp_rate_bpm = 120.0; // a step of 12,000 frames
        s.arp_octave_range = 2;
        s.arp_late_key = late_key;
        s
    }

    /// The layer of a record setup: its name, the keys pressed late.
    fn setup(name: &str, late_key: bool) -> (SynthLayer, &'static [u8]) {
        let mode = match name {
            "down" => ArpMode::Down,
            "updown" => ArpMode::UpDown,
            "random" => ArpMode::Random,
            "poly" => ArpMode::Poly,
            "gate" => ArpMode::Gate,
            _ => ArpMode::Up,
        };
        let mut s = layer(mode, late_key);
        match name {
            "pattern" => {
                s.perf.pattern_on = true;
                s.perf.pattern_custom = true;
            }
            "kb-sync" => s.perf.kb_sync = true,
            "master-clock" => s.perf.arp_clock_sync = true,
            _ => {}
        }
        let chord = matches!(name, "up-chord" | "poly");
        (s, if chord { &[60, 64, 67] } else { &[60] })
    }

    /// Renders up to and including the frame of the next counted step.
    fn to_step(s: &mut SynthLayer) {
        let last = s.arp_step;
        for _ in 0..48_000 {
            s.render_frame();
            if s.arp_step != last {
                return;
            }
        }
        panic!("no step in 1 s");
    }

    fn run(s: &mut SynthLayer, frames: usize) {
        for _ in 0..frames {
            s.render_frame();
        }
    }

    /// Sorted notes of the open voices from `PRIME + 1` up.
    fn sounding(s: &SynthLayer) -> Vec<u8> {
        let mut notes: Vec<u8> = s
            .voices
            .iter()
            .filter(|v| v.active && v.gate && v.note > PRIME)
            .map(|v| v.note)
            .collect();
        notes.sort_unstable();
        notes
    }

    /// Presses `keys` and returns what sounds before the next frame.
    fn press(s: &mut SynthLayer, keys: &[u8]) -> Vec<u8> {
        keys.iter().for_each(|&k| s.note_on(k, 100));
        sounding(s)
    }

    /// The empty grid runs one step, and `keys` are pressed `after` frames after it.
    fn late_on_empty_grid(s: &mut SynthLayer, keys: &[u8], after: usize) -> Vec<u8> {
        to_step(s);
        run(s, after - 1);
        press(s, keys)
    }

    /// What `name` starts at once for keys pressed `after` frames after a step that played
    /// `PRIME`, released right after that step.
    fn struck(name: &str, late_key: bool, after: usize) -> Vec<u8> {
        let (mut s, keys) = setup(name, late_key);
        s.note_on(PRIME, 100);
        if name == "gate" {
            run(&mut s, 6_000);
        } else {
            to_step(&mut s);
        }
        s.note_off(PRIME);
        run(&mut s, after - 1);
        press(&mut s, keys)
    }

    #[test]
    fn the_modes_and_the_window_match_the_arm_record() {
        assert_eq!(WINDOW_TICKS, recorded("window_ticks"));
        for name in [
            "up",
            "down",
            "updown",
            "random",
            "up-chord",
            "poly",
            "gate",
            "pattern",
            "kb-sync",
            "master-clock",
        ] {
            let differs = |after| struck(name, true, after) != struck(name, false, after);
            assert_eq!(differs(WINDOW - 1), recorded(name) == 1, "{name} inside");
            assert!(!differs(WINDOW), "{name} at 10 ms");
            assert!(!differs(WINDOW + 1), "{name} just over");
        }
    }

    #[test]
    fn the_window_is_strict_at_10_ms_at_any_sample_rate() {
        for (rate, ten_ms) in [(48_000.0, 480), (44_100.0, 441), (96_000.0, 960)] {
            for (after, plays) in [(1, true), (ten_ms - 1, true), (ten_ms, false)] {
                let mut s = SynthLayer::new(rate);
                s.arp_mode = ArpMode::Up;
                s.arp_late_key = true;
                let got = late_on_empty_grid(&mut s, &[60], after);
                assert_eq!(!got.is_empty(), plays, "{rate} Hz, {after} frames");
            }
        }
    }

    #[test]
    fn the_late_step_plays_what_the_grid_would_have_and_does_not_move_the_count() {
        for mode in [ArpMode::Up, ArpMode::Down, ArpMode::UpDown, ArpMode::Poly] {
            // three counted steps, then the fourth with the key down and with it late
            let mut held = layer(mode, true);
            let mut late = layer(mode, true);
            for _ in 0..3 {
                to_step(&mut held);
                to_step(&mut late);
            }
            held.note_on(60, 100);
            to_step(&mut held);
            to_step(&mut late);
            run(&mut late, 299);
            let step = late.arp_step;
            let got = press(&mut late, &[60]);
            assert_eq!(got, sounding(&held), "{mode:?}");
            assert_eq!(late.arp_step, step, "{mode:?}");
            // the next step falls on the grid, not 250 ms after the key
            run(&mut late, 11_600);
            assert_eq!(late.arp_step, step, "{mode:?}");
            run(&mut late, 200);
            assert_eq!(late.arp_step, step + 1, "{mode:?}");
        }
    }

    #[test]
    fn the_late_note_ends_at_the_gate_of_the_grid_step() {
        let mut s = layer(ArpMode::Up, true);
        late_on_empty_grid(&mut s, &[60], 400);
        // 2/3 of a 12,000 frame step
        run(&mut s, 7_990 - 400);
        assert!(!sounding(&s).is_empty());
        run(&mut s, 30);
        assert!(sounding(&s).is_empty());
    }

    #[test]
    fn only_the_first_key_of_a_chord_takes_the_late_step() {
        for mode in [ArpMode::Up, ArpMode::Poly] {
            let mut s = layer(mode, true);
            let got = late_on_empty_grid(&mut s, &[60, 64, 67], 100);
            assert_eq!(got.len() as u64, recorded("late_notes_of_a_chord"));
        }
    }

    #[test]
    fn the_late_step_has_no_pattern_accent_or_pan() {
        assert_eq!(recorded("late_step_accent") + recorded("late_step_pan"), 0);
        let patterned = || {
            let mut s = layer(ArpMode::Up, true);
            s.perf.pattern_on = true;
            s.perf.pattern_custom = true;
            for step in 0..16 {
                s.set_step_accent(step, true);
                s.set_step_pan(step, PatternPan::Left);
            }
            s
        };
        let voice = |s: &SynthLayer| {
            let v = s.voices.iter().find(|v| v.active && v.gate).unwrap();
            (v.velocity, v.pan)
        };
        let mut late = patterned();
        late_on_empty_grid(&mut late, &[60], 100);
        let mut plain = layer(ArpMode::Up, true);
        late_on_empty_grid(&mut plain, &[60], 100);
        assert_eq!(voice(&late), voice(&plain));
        let mut held = patterned();
        held.note_on(60, 100);
        to_step(&mut held);
        assert_ne!(voice(&held), voice(&plain), "the grid step has both");
    }

    #[test]
    fn a_pattern_rest_gives_no_step_to_miss() {
        let mut s = layer(ArpMode::Up, true);
        s.perf.pattern_on = true;
        s.perf.pattern_custom = true;
        s.set_pattern_length(2);
        s.set_step_gate(1, 0);
        to_step(&mut s); // position 0
        run(&mut s, 12_000 + 50); // past the start of the rest
        assert!(press(&mut s, &[60]).is_empty());
    }

    #[test]
    fn a_grid_that_is_not_running_has_no_step_to_miss() {
        // nothing rendered yet
        assert!(press(&mut layer(ArpMode::Up, true), &[60]).is_empty());
        // the arpeggiator off
        let mut off = layer(ArpMode::Off, true);
        run(&mut off, 100);
        off.arp_mode = ArpMode::Up;
        assert!(press(&mut off, &[60]).is_empty());
        // KB Sync on: the grid stands still while no key is held, the old step is long past
        let mut s = layer(ArpMode::Up, true);
        s.perf.kb_sync = true;
        s.note_on(PRIME, 100);
        to_step(&mut s);
        s.note_off(PRIME);
        run(&mut s, 48_000);
        assert!(press(&mut s, &[60]).is_empty());
    }

    #[test]
    fn under_kb_sync_the_restart_cuts_the_late_note_at_once() {
        let mut s = layer(ArpMode::Up, true);
        s.perf.kb_sync = true;
        // step 0 and step 1 (an octave up) with a key held
        s.note_on(PRIME, 100);
        to_step(&mut s);
        to_step(&mut s);
        s.note_off(PRIME);
        run(&mut s, 100);
        assert_eq!(press(&mut s, &[60]), [72], "the missed step 1");
        s.render_frame();
        assert_eq!(recorded("kb_sync_cuts_late_note"), 1);
        assert_eq!(sounding(&s), [60], "the restart");
    }

    #[test]
    fn a_new_chord_under_kb_hold_takes_the_late_step() {
        let mut s = layer(ArpMode::Up, true);
        s.perf.kb_hold = true;
        s.note_on(PRIME, 100);
        to_step(&mut s);
        s.note_off(PRIME);
        run(&mut s, 100);
        // ASSUMED: replacing a latched chord empties it first, as on a first key
        assert!(!press(&mut s, &[60]).is_empty());
    }

    #[test]
    fn it_is_on_by_default_and_needs_the_step_law() {
        assert!(SynthLayer::new(48_000.0).arp_late_key);
        assert!(!SynthLayer::legacy(48_000.0).arp_late_key);
        let mut default = SynthLayer::new(48_000.0);
        default.arp_mode = ArpMode::Up;
        assert!(!late_on_empty_grid(&mut default, &[60], 100).is_empty());
        let mut off = layer(ArpMode::Up, false);
        assert!(late_on_empty_grid(&mut off, &[60], 100).is_empty());
        let mut lawless = layer(ArpMode::Up, true);
        lawless.note_on(PRIME, 100);
        lawless.set_arp_step_law(false);
        to_step(&mut lawless);
        lawless.note_off(PRIME);
        lawless.render_frame();
        assert!(press(&mut lawless, &[60]).is_empty());
    }

    #[test]
    fn the_flags_reach_the_three_layers_and_the_summary() {
        use crate::engine::Stage4Engine;
        use crate::render_opts::FirmwareOptions;
        const OFF: &str = "--legacy-synth-arp-late-key";
        let cases: [(&[&str], bool); 5] = [
            (&[], true),
            (&["--firmware-all"], true),
            (&[OFF], false),
            (&["--legacy-all"], false),
            (&["--legacy-all", "--synth-arp-late-key"], true),
        ];
        for (args, want) in cases {
            let args: Vec<String> = args.iter().map(|a| (*a).to_string()).collect();
            let opts = FirmwareOptions::from_args_with_env(&args, None).unwrap();
            let named = opts.summary().contains("legacy-synth-arp-late-key");
            assert_eq!(named, args == [OFF], "{args:?}");
            let mut e = Stage4Engine::new(48_000.0);
            opts.apply_to(&mut e);
            for s in [&e.synth_a, &e.synth_b, &e.synth_c] {
                assert_eq!(s.arp_late_key, want, "{args:?}");
            }
        }
    }
}

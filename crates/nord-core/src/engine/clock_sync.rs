//! `Edt_Com_kMasterClockKbdSync`: the firmware restarts the Master Clock position word on a key.
//!
//! EMPIRICAL (LLE, `tools/lle_pump_clock.py`, `docs/research/pump-clock-boot-pools.md`): with the
//! stored value 2 the ARM zeroes the idle PNO position word and moves the live pointer to it on the
//! first key after all keys were released; a key pressed while another is held does not, and the
//! values 0 and 1 did not restart on a key at the start of a run. A released key that the sustain pedal holds (CC64 64 or 127
//! until 0) counts as held, so does a key that sostenuto captured; a pedal that holds nothing does
//! not block the restart (EMPIRICAL, ARM runs, `docs/research/pump-clock-boot-pools.md` s4).
//! ASSUMED: the layer's SUSTPED does not matter, and a key that no layer receives does not count.
//! The switch stays opt-in for these two.
//!
//! The stored value 1 (`Soft`) restarts too, but only if the position word moved by a beat or more
//! since the last key up (VERIFIED, ARM run `tools/arm_master_clock.py`,
//! `docs/research/master-clock-fw.md`). ASSUMED: a note that a pedal holds sets that mark when the
//! pedal lets go. Not modelled: the firmware never restarts while an external MIDI clock drives it.

use super::Stage4Engine;
use crate::midi_clock::{CLOCK_BPM_MAX, CLOCK_BPM_MIN};

/// The stored value `Soft`. VERIFIED (module note).
/// Checked by `tools/arm_master_clock.py` and statically by `tools/verify_piano_pedal_clock_sync.py`.
const SOFT: u8 = 1;
/// The stored value `Hard`, which restarts the clock. VERIFIED (module note).
/// Checked by `tools/arm_master_clock.py` and statically by `tools/verify_piano_pedal_clock_sync.py`.
const RESTART: u8 = 2;
/// One beat of the position word (32 beats in 24 bits). VERIFIED: the compare of the ARM `Soft`
/// branch, `tools/arm_master_clock.py` and statically by `tools/verify_piano_pedal_clock_sync.py`.
const BEAT_WORD: u32 = 0x8_0000;

/// What the clock takes as still held after the keys are up. Kept apart from the audio sustain,
/// whose half pedal and sostenuto rules for organ and synth layers are opt-in.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct ClockHold {
    /// A key was released while the sustain pedal was down or at the half position.
    sustained: bool,
    /// Sostenuto was pressed on a held key and is still down.
    sostenuto: bool,
    /// Position word when the last hold ended; 0 before the first, as in the firmware.
    up_word: u32,
}

impl Stage4Engine {
    /// Whether the next key that sounds restarts the Master Clock: the program asks for it and no
    /// key is down or sustained. Call before the key is counted.
    pub(super) fn key_restarts_clock(&self) -> bool {
        match self.clock_kbd_sync {
            RESTART => self.nothing_held(),
            SOFT => {
                self.nothing_held()
                    && self.clock_position().abs_diff(self.clock_hold.up_word) >= BEAT_WORD
            }
            _ => false,
        }
    }

    fn nothing_held(&self) -> bool {
        !self.any_key_counted() && !self.clock_hold.sustained && !self.clock_hold.sostenuto
    }

    fn any_key_counted(&self) -> bool {
        self.note_hold_counts
            .iter()
            .any(|c| c.iter().any(|n| n.iter().any(|&held| held > 0)))
    }

    /// The position as the ARM reads it, the word `>> 8`. Every chain steps the same one
    /// (`FirmwareFx::pump_clock_law`).
    fn clock_position(&self) -> u32 {
        self.fx_chains[0].master_clock_position() >> 8
    }

    /// Marks the position if the event that just ran let go of the last hold.
    pub(super) fn clock_hold_ended(&mut self) {
        if self.nothing_held() {
            self.clock_hold.up_word = self.clock_position();
        }
    }

    fn clock_pedal_down(&self) -> bool {
        self.pedals
            .sustain
            .iter()
            .any(|&v| v >= super::pedals::SUSTAIN_DOWN)
            || self.pedals.sustain_half_cc.iter().any(|&half| half)
    }

    /// A key was released.
    pub(super) fn clock_key_released(&mut self) {
        self.clock_hold.sustained |= self.clock_pedal_down();
    }

    /// The sustain pedal moved: nothing is sustained once it is up.
    pub(super) fn clock_sustain_moved(&mut self) {
        let was = self.clock_hold.sustained;
        self.clock_hold.sustained &= self.clock_pedal_down();
        if was && !self.clock_hold.sustained {
            self.clock_hold_ended();
        }
    }

    /// A sostenuto press (`down`) or release. A second press keeps what the first captured.
    pub(super) fn clock_sostenuto(&mut self, down: bool) {
        let was = self.clock_hold.sostenuto;
        self.clock_hold.sostenuto = down && (was || self.any_key_counted());
        if was && !down {
            self.clock_hold_ended();
        }
    }

    /// PANIC.
    pub(super) fn clear_clock_hold(&mut self) {
        self.clock_hold = ClockHold::default();
    }

    /// A tempo of the external MIDI clock. The default follower stays in 30..=300 BPM; a tempo
    /// outside it comes from the firmware estimator and widens the clock and delay limits, which
    /// otherwise hold for every other source (the plugin writes the host tempo unclamped).
    pub fn set_clock_tempo(&mut self, bpm: f32) {
        if !bpm.is_finite() {
            return;
        }
        self.master_clock.bpm = bpm.clamp(CLOCK_BPM_MIN, CLOCK_BPM_MAX);
        if !(30.0..=300.0).contains(&self.master_clock.bpm) {
            self.master_clock.wide_range = true;
            for fx in self.fx_chains.iter_mut() {
                fx.firmware_fx.wide_tempo = true;
            }
        }
    }

    /// Restarts the Master Clock position under `--pump-clock-kbd-restart`
    /// (`FirmwareFx::pump_clock_kbd_restart`): the clock word of every FX chain and the
    /// arpeggiators that run from it.
    pub(super) fn restart_master_clock(&mut self) {
        for fx in self.fx_chains.iter_mut() {
            fx.restart_pump_clock();
        }
        if self.fx_chains[0].firmware_fx.pump_clock_kbd_restart {
            for layer in [&mut self.synth_a, &mut self.synth_b, &mut self.synth_c] {
                layer.master_clock_restarted();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::LayerInitTarget;
    use crate::midi::MidiEvent;

    fn engine(value: u8, switch: bool) -> Stage4Engine {
        let mut e = Stage4Engine::new(48_000.0);
        e.layer_init(LayerInitTarget::SynthA);
        let mut prog = crate::cbin::ProgramDecoded::default();
        prog.global.master_clock_kbd_sync = value;
        e.apply_program(&prog);
        e.layer_init(LayerInitTarget::SynthA);
        for fx in e.fx_chains.iter_mut() {
            fx.firmware_fx.pump_clock_law = true;
            fx.firmware_fx.pump_clock_kbd_restart = switch;
        }
        e
    }

    fn key(e: &mut Stage4Engine, note: u8, down: bool) {
        let channel = 0;
        e.handle_midi(if down {
            MidiEvent::NoteOn {
                channel,
                note,
                velocity: 90,
            }
        } else {
            MidiEvent::NoteOff {
                channel,
                note,
                velocity: 0,
            }
        });
    }

    fn run(e: &mut Stage4Engine) -> Vec<u32> {
        for _ in 0..2000 {
            e.render_frame();
        }
        e.fx_chains.iter().map(|c| c.pump_clock_word()).collect()
    }

    #[test]
    fn value_2_restarts_every_chain_on_the_first_key_only() {
        let mut e = engine(2, true);
        let before = run(&mut e);
        assert!(before.iter().all(|&w| w > 0 && w == before[0]));
        key(&mut e, 60, true);
        assert!(e.fx_chains.iter().all(|c| c.pump_clock_word() == 0));
        let held = run(&mut e);
        key(&mut e, 64, true);
        assert_eq!(e.fx_chains[0].pump_clock_word(), held[0], "a key is held");
        key(&mut e, 60, false);
        key(&mut e, 64, false);
        let idle = run(&mut e);
        assert!(idle[0] > held[0], "releasing does not restart");
        key(&mut e, 67, true);
        assert_eq!(e.fx_chains[0].pump_clock_word(), 0);
    }

    fn control(e: &mut Stage4Engine, controller: u8, value: u8) {
        e.handle_midi(MidiEvent::ControlChange {
            channel: 0,
            controller,
            value,
        });
    }

    /// The ARM runs of `pump-clock-boot-pools.md` s4: a note that a pedal holds blocks the restart.
    /// `pedal` is (controller, value while held, value that lets go).
    #[test]
    fn a_note_a_pedal_holds_counts_as_held() {
        use crate::midi::cc::{SOSTENUTO_PEDAL, SUSTAIN_PEDAL};
        for target in [LayerInitTarget::SynthA, LayerInitTarget::PianoA] {
            for (controller, value) in [(SUSTAIN_PEDAL, 127), (SUSTAIN_PEDAL, 64)] {
                let mut e = engine(2, true);
                e.layer_init(target);
                run(&mut e);
                // the pedal goes down after all keys are up: the next key restarts
                control(&mut e, controller, value);
                key(&mut e, 60, true);
                assert_eq!(e.fx_chains[0].pump_clock_word(), 0, "{target:?}");
                run(&mut e);
                key(&mut e, 60, false);
                // easing to 30 is ignored by the firmware: still held
                control(&mut e, controller, 30);
                let held = run(&mut e);
                key(&mut e, 62, true);
                assert_eq!(e.fx_chains[0].pump_clock_word(), held[0], "{value}");
                key(&mut e, 62, false);
                control(&mut e, controller, 0);
                run(&mut e);
                key(&mut e, 64, true);
                assert_eq!(e.fx_chains[0].pump_clock_word(), 0, "{value}");
            }
            // sostenuto pressed on a held key blocks; pressed on nothing it does not
            for held_at_press in [true, false] {
                let mut e = engine(2, true);
                e.layer_init(target);
                run(&mut e);
                key(&mut e, 60, true);
                if held_at_press {
                    control(&mut e, SOSTENUTO_PEDAL, 127);
                }
                key(&mut e, 60, false);
                if !held_at_press {
                    control(&mut e, SOSTENUTO_PEDAL, 127);
                }
                let before = run(&mut e);
                key(&mut e, 62, true);
                let want = if held_at_press { before[0] } else { 0 };
                assert_eq!(e.fx_chains[0].pump_clock_word(), want, "{target:?}");
            }
        }
    }

    #[test]
    fn other_values_and_the_default_never_restart() {
        for (value, switch) in [(0, true), (1, false), (2, false)] {
            let mut e = engine(value, switch);
            let before = run(&mut e);
            key(&mut e, 60, true);
            assert_eq!(
                e.fx_chains[0].pump_clock_word(),
                before[0],
                "{value} {switch}"
            );
        }
    }

    /// Frames of `beats` at the engine default of 120 BPM and 48 kHz.
    fn wait(e: &mut Stage4Engine, beats: f32) {
        for _ in 0..(beats * 24_000.0) as u32 {
            e.render_frame();
        }
    }

    #[test]
    fn value_1_restarts_only_a_beat_after_the_last_key_up() {
        let mut e = engine(1, true);
        wait(&mut e, 1.5);
        key(&mut e, 60, true);
        assert_eq!(e.fx_chains[0].pump_clock_word(), 0, "a beat since power on");
        wait(&mut e, 2.0);
        key(&mut e, 60, false);
        wait(&mut e, 0.9);
        let before = e.fx_chains[0].pump_clock_word();
        key(&mut e, 62, true);
        assert_eq!(e.fx_chains[0].pump_clock_word(), before, "under a beat");
        key(&mut e, 62, false);
        wait(&mut e, 1.1);
        key(&mut e, 64, true);
        assert_eq!(e.fx_chains[0].pump_clock_word(), 0);
    }

    #[test]
    fn value_1_counts_the_beat_from_the_pedal_that_held_the_note() {
        use crate::midi::cc::{SOSTENUTO_PEDAL, SUSTAIN_PEDAL};
        for controller in [SUSTAIN_PEDAL, SOSTENUTO_PEDAL] {
            let mut e = engine(1, true);
            key(&mut e, 60, true);
            control(&mut e, controller, 127);
            key(&mut e, 60, false);
            wait(&mut e, 2.0);
            control(&mut e, controller, 0);
            wait(&mut e, 0.5);
            let before = e.fx_chains[0].pump_clock_word();
            key(&mut e, 62, true);
            assert_eq!(e.fx_chains[0].pump_clock_word(), before, "{controller}");
        }
    }

    /// Samples of a synced quarter note delay and the clock phase after 1000 frames at `bpm`.
    fn synced(bpm: f32, external: bool) -> (f32, f32) {
        let mut e = Stage4Engine::new(48_000.0);
        if external {
            e.set_clock_tempo(bpm);
        } else {
            e.master_clock.bpm = bpm; // as the plugin writes the host tempo
        }
        for _ in 0..1000 {
            e.render_frame();
        }
        let fx = &mut e.fx_chains[0];
        fx.delay_clock_sync = true;
        (fx.target_delay_samples(bpm), e.master_clock.beat_phase)
    }

    #[test]
    fn a_host_tempo_outside_30_to_300_is_limited_as_before() {
        assert_eq!(synced(360.0, false), synced(300.0, false));
        assert_eq!(synced(25.0, false), synced(30.0, false));
    }

    #[test]
    fn a_firmware_clock_tempo_past_300_is_followed() {
        let (fast, phase) = synced(360.0, true);
        let (limit, limit_phase) = synced(300.0, true);
        assert!(fast < limit && phase > limit_phase, "{fast} {limit}");
        assert!(synced(25.0, true).0 >= synced(30.0, true).0);
    }

    #[test]
    fn the_stored_value_travels_with_the_program_state() {
        let mut e = engine(2, true);
        let mut state = e.capture_state();
        e.clock_kbd_sync = 0;
        e.swap_state(&mut state, crate::engine::StateMask::PROGRAM);
        assert_eq!(e.clock_kbd_sync, 2);
    }

    /// Frames until the master-clocked arpeggio of Synth A sounds its first note, when the key
    /// comes half way through a step.
    fn first_arp_note(value: u8, switch: bool, synced: bool) -> usize {
        let mut e = engine(value, switch);
        e.synth_a.arp_mode = crate::synth::ArpMode::Up;
        e.synth_a.set_arp_step_law(true);
        e.synth_a.perf.arp_clock_sync = synced;
        let step = e.synth_a.arp_step_seconds();
        for _ in 0..(step * 48_000.0 * 1.5) as usize {
            e.render_frame();
        }
        key(&mut e, 60, true);
        (0..96_000)
            .find(|_| {
                e.render_frame();
                e.synth_a.active_voices().any(|(_, _, gate, _)| gate)
            })
            .expect("the arpeggio plays")
    }

    #[test]
    fn a_hard_restart_plays_a_master_clocked_arpeggio_at_once() {
        assert!(first_arp_note(RESTART, true, true) <= 1);
        // the running grid is joined without the switch, with sync off, or on the layer's own clock
        assert!(first_arp_note(RESTART, false, true) > 100);
        assert!(first_arp_note(0, true, true) > 100);
        assert!(first_arp_note(RESTART, true, false) > 100);
    }

    #[test]
    fn the_restart_leaves_the_lfo_clock_alone() {
        let mut s = crate::synth::SynthLayer::new(48_000.0);
        s.perf.lfo_clock_sync = true;
        s.master_clock_restarted();
        assert!(!s.take_clock_reset());
    }
}

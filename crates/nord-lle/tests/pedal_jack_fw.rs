//! The firmware's startup read of the sustain pedal jack on the user's own OS v1.66 images.
//! Returns early without `NS4_LLE_DIR` (an image directory with `arm/bank0_CODE.bin` and
//! `arm/bank0_SRAM.bin`, `arm/eeprom.bin` if there is one).

use nord_arm::machine::system::Message;
use nord_lle::arm::{Arm0, ArmHost};
use nord_lle::golden::fw::{dir_from_env, FirmwareWorld};
use nord_lle::golden::scenario::find;
use nord_lle::golden::world::World;
use nord_lle::pedal_settle::{settle, JACK_SETTLE_TICKS};

/// The key manager entry every pedal level goes through (`docs/research/synth-sustped.md` s5);
/// its fourth argument is the level.
const KEY_MANAGER: u32 = 0xC00C_73EC;
/// The converter samples of group 0, channels 0 to 5, which hold the pedal jacks
/// (`docs/research/panel-analog-inputs.md` s2).
const JACK_SAMPLES: [u32; 2] = [0x8000_F800, 0x8000_F804];
/// The level MIDI CC 64 = 127 sets (asserted below).
const FULL: u32 = 4;
/// Long enough to show that nothing follows the two readings.
const WATCH: u64 = 30_000;

#[track_caller]
fn boot() -> Option<Arm0> {
    let Some(dir) = dir_from_env() else {
        nord_testskip::skip("NS4_LLE_DIR not set");
        return None;
    };
    let arm_dir = dir.join("arm");
    let read = |n: &str| std::fs::read(arm_dir.join(n)).expect(n);
    let eeprom = std::fs::read(arm_dir.join("eeprom.bin")).ok();
    let mut arm = Arm0::boot(
        &read("bank0_CODE.bin"),
        &read("bank0_SRAM.bin"),
        eeprom.as_deref(),
    )
    .expect("boot");
    arm.call_count(KEY_MANAGER, true).expect("a machine");
    Some(arm)
}

/// `(tick, level)` of every key manager call in `ticks` ticks, tick 1 being the first after the
/// call. `midi` is sent before the named tick; DSP messages go to `out`.
fn levels(
    arm: &mut (impl ArmHost + ?Sized),
    ticks: u64,
    midi: &[(u64, [u8; 3])],
    out: &mut Vec<(u64, Message)>,
) -> Vec<(u64, u32)> {
    let mut seen = arm.call_count(KEY_MANAGER, false).expect("a machine").0;
    let mut calls = Vec::new();
    let mut messages = Vec::new();
    for t in 1..=ticks {
        for (_, bytes) in midi.iter().filter(|(at, _)| *at == t) {
            arm.midi(bytes);
        }
        arm.tick().expect("ARM0 runs");
        arm.take_messages(&mut messages);
        out.extend(messages.drain(..).map(|m| (t, m)));
        let (n, regs) = arm.call_count(KEY_MANAGER, false).expect("a machine");
        calls.extend((seen..n).map(|_| (t, regs[3])));
        seen = n;
    }
    calls
}

fn set_jack(arm: &mut Arm0, byte: u8) {
    let word = u32::from_le_bytes([byte; 4]);
    arm.machine.write32(JACK_SAMPLES[0], word);
    let old = arm.machine.read32(JACK_SAMPLES[1]);
    arm.machine
        .write32(JACK_SAMPLES[1], (old & 0xFFFF_0000) | (word & 0xFFFF));
}

/// The last reading is at tick 20,185 and its level follows the jack samples. An earlier call at
/// tick 18,925 comes and goes with the samples and the stored program, so only its tick is held.
#[test]
fn the_last_reading_follows_the_jack_samples() {
    for (byte, want) in [(0x00, 0), (0x80, 0), (0xFF, FULL)] {
        let Some(mut arm) = boot() else {
            return;
        };
        set_jack(&mut arm, byte);
        let got = levels(&mut arm, WATCH, &[], &mut Vec::new());
        assert_eq!(
            got.last(),
            Some(&(20_185, want)),
            "jack samples {byte:#04x}"
        );
        assert!(
            got.iter().all(|(t, _)| [18_925, 20_185].contains(t)),
            "jack samples {byte:#04x}: {got:?}"
        );
        const { assert!(20_185 <= JACK_SETTLE_TICKS) };
    }
}

#[test]
fn a_midi_pedal_is_overwritten_by_the_reading_unless_the_arm_settles_first() {
    let pedal = [(14_000, [0xB0, 64, 127])];
    let Some(mut arm) = boot() else {
        return;
    };
    let got = levels(&mut arm, WATCH, &pedal, &mut Vec::new());
    assert_eq!(got.last(), Some(&(20_185, 0)), "{got:?}");
    assert!(got.contains(&(14_002, FULL)), "{got:?}");

    let Some(mut arm) = boot() else {
        return;
    };
    let sustain = nord_core::lle_io::LleEvent::ControlChange {
        channel: 0,
        controller: 64,
        value: 127,
    };
    assert_eq!(settle(&mut arm, [&sustain]), Ok(JACK_SETTLE_TICKS));
    let got = levels(&mut arm, WATCH, &pedal, &mut Vec::new());
    assert_eq!(got, [(14_002, FULL)]);
}

/// The dropped note itself. Needs `arm/eeprom.bin` to hold a program whose synth layer plays note
/// 60 with SUSTPED on (the factory program `Smooth Lead`); reports a skip otherwise.
#[test]
fn a_held_synth_note_is_released_at_the_reading_only_without_the_settle() {
    let script = [
        (12_000, [0x90, 60, 100]),
        (14_000, [0xB0, 64, 127]),
        (16_000, [0x80, 60, 0]),
    ];
    // the key words of the voice: top byte 0x0B strikes it, 0x08 releases it
    // the ticks at which a struck word (0x0B) goes out again with top byte `top`
    let key_ticks = |out: &[(u64, Message)], top: u32| -> Vec<u64> {
        let struck: Vec<(u32, u32)> = out
            .iter()
            .filter(|(t, m)| *t >= 12_000 && m.word2 >> 24 == 0x0B)
            .map(|(_, m)| (m.word1, m.word2 & 0x00FF_FFFF))
            .collect();
        out.iter()
            .filter(|(t, m)| {
                *t >= 12_000
                    && m.word2 >> 24 == top
                    && struck.contains(&(m.word1, m.word2 & 0x00FF_FFFF))
            })
            .map(|(t, _)| *t)
            .collect()
    };
    for settled in [false, true] {
        let Some(mut arm) = boot() else {
            return;
        };
        if settled {
            for _ in 0..JACK_SETTLE_TICKS {
                arm.tick().expect("ARM0 runs");
            }
        }
        let mut out = Vec::new();
        levels(&mut arm, WATCH, &script, &mut out);
        if key_ticks(&out, 0x0B).is_empty() {
            nord_testskip::skip("arm/eeprom.bin has no synth voice for note 60");
            return;
        }
        let off = key_ticks(&out, 0x08);
        if settled {
            assert!(off.is_empty(), "released under the pedal at {off:?}");
        } else {
            assert_eq!(off.first(), Some(&20_185), "{off:?}");
        }
    }
}

/// `lle_golden`'s world runs the settle for a scenario with the pedal: the readings are then over
/// before the engine's first tick.
#[test]
fn the_golden_world_settles_a_scenario_with_the_pedal() {
    let Some(world) = dir_from_env().and_then(|d| FirmwareWorld::open(&d).ok()) else {
        nord_testskip::skip("NS4_LLE_DIR without a firmware world");
        return;
    };
    let scenario = find("pno-key").expect("scenario");
    for (sc, readings) in [(*scenario, true), (scenario.with_sustain(), false)] {
        let mut arm = world.build(&sc).expect("world").arm;
        arm.call_count(KEY_MANAGER, true).expect("a machine");
        let got = levels(&mut *arm, WATCH, &[], &mut Vec::new());
        assert_eq!(!got.is_empty(), readings, "sustain {}: {got:?}", sc.sustain);
    }
}

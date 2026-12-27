//! Tests of the Bass key-down / key-up port (`b3_bass_alloc.rs`).

use super::super::b3_bass_tables::AllocTables;
use super::super::b3_voice_pool::{IDLE, OUT_BUS, VOICES, VOICE_A};
use super::*;
use crate::engine::TonewheelMode;

type Writes = Vec<(u32, u32)>;

fn alloc() -> BassAlloc {
    BassAlloc::new(AllocTables::synthetic())
}

fn on(a: &mut BassAlloc, key: usize, now: u64) -> Writes {
    let mut out = Vec::new();
    a.key_on(key, now, &mut |at, v| out.push((at, v)));
    out
}

fn off(a: &mut BassAlloc, key: usize, now: u64) -> Writes {
    let mut out = Vec::new();
    a.key_off(key, now, &mut |at, v| out.push((at, v)));
    out
}

fn words(w: &Writes, at: u32) -> Vec<u32> {
    w.iter().filter(|x| x.0 == at).map(|x| x.1).collect()
}

#[test]
fn a_key_down_takes_one_voice_per_partial_and_writes_its_sums() {
    let mut a = alloc();
    let w = on(&mut a, 36, 1_000_000);
    let owners = a.pool.voices.iter().filter(|v| v.owner.is_some()).count();
    assert_eq!(owners, 8);
    // window 1 holds the 16' sums, window 2 the 8' sums, both with their gain words
    assert_eq!(words(&w, 0x9_51FD).len(), 1);
    assert_eq!(words(&w, G_WORD[0]).len(), 1);
    assert_eq!(words(&w, G_WORD[1]).len(), 1);
    // the voice of the first partial holds the negated weight and the 16' output bus
    let weight = f32::from_bits(words(&w, 0x9_51FD)[0]);
    let amp = f32::from_bits(words(&w, VOICE_A + 4)[0]);
    assert!(
        (amp + weight * 400.0 / 256.0).abs() < 2e-7,
        "{amp} {weight}"
    );
    assert_eq!(*words(&w, VOICE_A + 8).last().unwrap(), OUT_BUS[0]);
    assert!(
        on(&mut a, 36, 1_000_001).is_empty(),
        "a held key writes nothing"
    );
}

#[test]
fn a_release_after_the_start_takes_the_voice_of_the_partial() {
    let mut a = alloc();
    on(&mut a, 36, 1_000_000);
    let before = a.pool.voices;
    let w = off(&mut a, 36, 2_000_000);
    for (now, was) in a.pool.voices.iter().zip(before) {
        assert_eq!(now.owner, was.owner, "the same voices");
        if now.owner.is_some() {
            assert!(now.releasing);
        }
    }
    // the sums are back to zero and the release adds the removed weight
    assert_eq!(words(&w, 0x9_51FD), vec![0]);
    assert!(f32::from_bits(words(&w, VOICE_A + 4)[0]) > 0.0);
    assert!(off(&mut a, 36, 2_000_001).is_empty());
}

#[test]
fn a_release_before_the_delayed_start_only_silences_the_voice() {
    let mut a = alloc();
    on(&mut a, 36, 1_000_000);
    // the second partial of each item waits 40 ticks here (synthetic contact row), half of it
    let w = off(&mut a, 36, 1_000_001);
    let cancelled = a
        .pool
        .voices
        .iter()
        .filter(|v| !v.live && v.owner.is_some())
        .count();
    assert!(cancelled > 0, "delayed voices are cancelled");
    assert!(w.iter().filter(|x| x.1 == IDLE).count() >= cancelled);
    let releasing = a.pool.voices.iter().filter(|v| v.releasing).count();
    assert_eq!(cancelled + releasing, 8);
}

#[test]
fn a_busy_pool_steals_the_newest_allocation() {
    let mut a = alloc();
    on(&mut a, 36, 1_000_000);
    on(&mut a, 48, 1_000_001);
    on(&mut a, 60, 1_000_002); // 24 partials, 20 voices
    let of = |key: u8| {
        a.pool
            .voices
            .iter()
            .filter(|v| v.owner.is_some_and(|o| o.1 == key))
            .count()
    };
    assert_eq!((of(36), of(48) + of(60)), (8, 12));
    assert!(of(60) >= 4);
}

#[test]
fn a_drawbar_change_rewrites_the_sums_of_held_keys_without_voices() {
    let mut a = alloc();
    on(&mut a, 36, 1_000_000);
    let voices = a.pool.voices;
    let mut w = Writes::new();
    a.set_drawbars(0, 8, &mut |at, v| w.push((at, v)));
    assert_eq!(a.pool.voices, voices);
    // 16' off: window 1 is empty, window 2 keeps the parts of the 8' drawbar
    assert_eq!(words(&w, 0x9_51FD), vec![0]);
    assert_ne!(words(&w, 0x9_524D), vec![0]);
    assert_eq!(words(&w, G_WORD[0]), vec![0]);
    let mut again = Writes::new();
    a.set_drawbars(0, 8, &mut |at, v| again.push((at, v)));
    assert!(again.is_empty(), "no change, no write");
}

#[test]
fn silence_sends_every_voice_to_the_idle_bus_and_frees_it() {
    let mut a = alloc();
    on(&mut a, 36, 1_000_000);
    off(&mut a, 36, 2_000_000);
    let mut w = Writes::new();
    a.silence(&mut |at, v| w.push((at, v)));
    assert_eq!(w.len(), VOICES);
    assert!(w.iter().all(|x| x.1 == IDLE));
    assert_eq!(words(&w, VOICE_A + 8), vec![IDLE]);
    assert!(a.pool.voices.iter().all(|v| v.owner.is_none()));
}

#[test]
fn keys_outside_the_capture_write_nothing() {
    let mut a = alloc();
    assert!(on(&mut a, 23, 1_000_000).is_empty());
    assert!(on(&mut a, 109, 1_000_000).is_empty());
    assert!(off(&mut a, 200, 1_000_000).is_empty());
}

/// The events of `tools/arm_bass_alloc_oracle.py --golden`: `(down, key, ARM tick)`.
const SCRIPT: [(bool, usize, u64); 20] = [
    (true, 36, 0),
    (true, 48, 40),
    (true, 60, 60),
    (false, 48, 68),
    (true, 48, 80),
    (true, 64, 200),
    (true, 67, 208),
    (false, 36, 220),
    (true, 72, 260),
    (false, 72, 560),
    (true, 72, 568),
    (false, 72, 580),
    (false, 60, 588),
    (false, 48, 648),
    (false, 64, 668),
    (false, 67, 688),
    (true, 24, 988),
    (true, 108, 1028),
    (false, 24, 1068),
    (false, 108, 1188),
];

/// VERIFIED: the script and ticks of `tools/arm_bass_alloc_oracle.py --golden`, whose 1,843 ARM
/// writes (OS v1.66, leakage routine off) hash to the constant below. Needs the user's OS update
/// file (`NS4_WAVE_TABLES`).
#[test]
fn the_port_writes_what_the_arm_writes_for_the_golden_script() {
    let Some(image) = super::super::b3_bass_fw::real_image() else {
        return;
    };
    let mut a = BassAlloc::new(image.alloc.clone());
    let mut bytes = Vec::new();
    for (down, key, tick) in SCRIPT {
        let mut write = |at: u32, v: u32| {
            bytes.extend_from_slice(&at.to_le_bytes());
            bytes.extend_from_slice(&v.to_le_bytes());
        };
        // the ARM's counter is far past every never used voice
        let now = (1 << 31) + tick;
        if down {
            a.key_on(key, now, &mut write);
        } else {
            a.key_off(key, now, &mut write);
        }
    }
    assert_eq!(bytes.len() / 8, 1_843);
    assert_eq!(
        crate::firmware_setting::fnv1a64(&bytes),
        0xba5f_fefc_2909_06fc
    );
}

#[test]
fn the_leakage_runs_at_the_next_period_and_the_key_words_carry_it() {
    const T: u64 = 240 * 4167; // the start of a period
    let mut a = alloc();
    a.set_leak_mode(TonewheelMode::Vintage2);
    let mut out: Writes = Vec::new();
    a.tick(T, &mut |at, v| out.push((at, v)));
    on(&mut a, 36, T);
    a.tick(T + 100, &mut |at, v| out.push((at, v)));
    assert!(out.is_empty(), "not before the period boundary");
    a.tick(T + 240, &mut |at, v| out.push((at, v)));
    assert!(!out.is_empty());
    assert!(out
        .iter()
        .all(|w| (WINDOW[0]..WINDOW[1] + 68).contains(&w.0)));
    // the synthetic matrix also leaks into wheels no key sounds: window 1, wheel 25
    assert!(f32::from_bits(words(&out, WINDOW[0] + 25)[0]) > 0.0);
    // the key-up writes its sum plus the leak still held, the next run takes it out
    let up = off(&mut a, 36, T + 300);
    let held = f32::from_bits(words(&out, WINDOW[0] + 24)[0]);
    let released = f32::from_bits(words(&up, WINDOW[0] + 24)[0]);
    assert!(released > 0.0 && released < held, "{released} {held}");
    let mut after: Writes = Vec::new();
    a.tick(T + 480, &mut |at, v| after.push((at, v)));
    assert!(after.iter().all(|w| w.1 == 0));
    assert_eq!(after.len(), out.len());
}

#[test]
fn without_a_leak_mode_the_clock_writes_nothing() {
    let mut a = alloc();
    let mut out: Writes = Vec::new();
    for now in [1_000_000, 1_000_240, 1_000_480] {
        a.tick(now, &mut |at, v| out.push((at, v)));
        on(&mut a, 36, now);
    }
    assert!(out.is_empty());
}

/// VERIFIED: `tools/arm_bass_alloc_oracle.py --golden --leak --mode 0|1|2` (OS v1.66, the leakage
/// routine running, every event 300 ticks apart): the ARM's writes hash to the constants below.
/// Needs the user's OS update file (`NS4_WAVE_TABLES`).
#[test]
fn the_port_writes_what_the_arm_writes_with_the_leakage_running() {
    let Some(image) = super::super::b3_bass_fw::real_image() else {
        return;
    };
    for (mode, writes, hash) in [
        (TonewheelMode::Clean, 1_960, 0x97c9_376f_1aa2_bc46),
        (TonewheelMode::Vintage1, 2_522, 0x3913_2196_9f8f_b178),
        (TonewheelMode::Vintage2, 2_754, 0xa84e_7350_514e_a5da),
    ] {
        let mut a = BassAlloc::new(image.alloc.clone());
        a.set_leak_mode(mode);
        let mut bytes = Vec::new();
        for (i, (down, key, _)) in SCRIPT.into_iter().enumerate() {
            let mut write = |at: u32, v: u32| {
                bytes.extend_from_slice(&at.to_le_bytes());
                bytes.extend_from_slice(&v.to_le_bytes());
            };
            let now = (1 << 31) + 300 * i as u64;
            a.tick(now, &mut write);
            if down {
                a.key_on(key, now, &mut write);
            } else {
                a.key_off(key, now, &mut write);
            }
            a.tick(now + 240, &mut write);
        }
        assert_eq!(bytes.len() / 8, writes, "{mode:?}");
        assert_eq!(crate::firmware_setting::fnv1a64(&bytes), hash, "{mode:?}");
    }
}

/// The rewrites of `tools/arm_bass_alloc_oracle.py --drawbars` (OS v1.66): keys 36, 48, 67 held,
/// the two drawbar edits of each step, key 48 struck again. The hash is of the ARM's rewrite
/// writes of every edit that moves a position. Needs the OS update file.
#[test]
fn a_drawbar_change_writes_what_the_arm_writes() {
    let Some(image) = super::super::b3_bass_fw::real_image() else {
        return;
    };
    let mut a = BassAlloc::new(image.alloc.clone());
    let mut now = 1 << 31;
    let mut next = || {
        now += 1_500;
        now
    };
    for key in [36, 48, 67] {
        a.key_on(key, next(), &mut |_, _| {});
    }
    let (mut held, mut bytes) = ((8, 8), Vec::new());
    for (sixteen, eight) in [(5, 3), (0, 8), (8, 8)] {
        for moved in [(sixteen, held.1), (sixteen, eight)] {
            a.set_drawbars(moved.0, moved.1, &mut |at, v| {
                bytes.extend_from_slice(&at.to_le_bytes());
                bytes.extend_from_slice(&v.to_le_bytes());
            });
            held = moved;
        }
        a.key_off(48, next(), &mut |_, _| {});
        a.key_on(48, next(), &mut |_, _| {});
    }
    assert_eq!(bytes.len() / 8, 630);
    assert_eq!(
        crate::firmware_setting::fnv1a64(&bytes),
        0xf070_f49e_037d_3b90
    );
}

//! Tests of the B3 key-down / key-up port (`b3_key_alloc.rs`). The goldens need the OS update
//! file (`NS4_WAVE_TABLES`) and return early without it.

use super::super::b3_bass_fw::real_image;
use super::super::b3_voice_pool::{GEN_BASE, IDLE, OUT_BUS, VOICE_A};
use super::*;

type Writes = Vec<(u32, u32)>;

fn alloc() -> B3Alloc {
    B3Alloc::new(
        AllocTables::synthetic(),
        KeyAllocTables::synthetic(),
        &KeyTables::synthetic(),
    )
}

fn registration(a: &mut B3Alloc, d: [u8; 9], percussion: bool, third: bool) -> Writes {
    let mut out = Vec::new();
    a.set_registration(&d, percussion, third, &mut |at, v| out.push((at, v)));
    out
}

fn on(a: &mut B3Alloc, key: usize, now: u64) -> Writes {
    let mut out = Vec::new();
    a.key_on(key, now, &mut |at, v| out.push((at, v)));
    out
}

fn off(a: &mut B3Alloc, key: usize, now: u64) -> Writes {
    let mut out = Vec::new();
    a.key_off(key, now, &mut |at, v| out.push((at, v)));
    out
}

fn words(w: &Writes, at: u32) -> Vec<u32> {
    w.iter().filter(|x| x.0 == at).map(|x| x.1).collect()
}

/// Words of `w` in the window of `item`.
fn window_words(w: &Writes, item: usize) -> usize {
    let range = WINDOW[item]..WINDOW[item] + WORDS as u32;
    w.iter().filter(|x| range.contains(&x.0)).count()
}

#[test]
fn every_key_has_nine_drawbar_partials_and_folded_percussion_wheels() {
    let a = alloc();
    assert_eq!(a.keys.len(), KEY_COUNT);
    assert!(a
        .keys
        .iter()
        .all(|k| k.drawbar.iter().all(|p| p.taper > 0 && p.wheel >= 24)));
    let wheels = |key: usize| a.keys[key - FIRST_KEY].percussion.map(|p| p.wheel);
    assert_eq!(wheels(60), [60, 67]);
    assert_eq!(wheels(100), [100, 95]);
    assert_eq!(wheels(103), [91, 98]);
}

#[test]
fn a_key_down_takes_one_voice_per_drawbar_and_sounds_one_window() {
    let mut a = alloc();
    let w = on(&mut a, 60, 1_000_000);
    assert_eq!(
        a.pool.voices.iter().filter(|v| v.owner.is_some()).count(),
        9
    );
    assert_eq!((window_words(&w, 0), window_words(&w, 1)), (9, 0));
    assert_eq!(words(&w, G_WORD[0]).len(), 1);
    assert!(words(&w, G_WORD[1]).is_empty() && words(&w, GATE).is_empty());
    assert_eq!(*words(&w, VOICE_A + 8).last().unwrap(), OUT_BUS[0]);
    // held again: the gain only; a key below the table: nothing
    assert_eq!(on(&mut a, 60, 1_000_001).len(), 1);
    assert!(on(&mut a, 23, 1_000_002).is_empty() && on(&mut a, 109, 1_000_003).is_empty());
}

#[test]
fn a_closed_drawbar_starts_no_voice_and_still_counts_its_wheel() {
    let mut a = alloc();
    registration(&mut a, [8, 0, 0, 0, 0, 0, 0, 0, 0], false, false);
    let w = on(&mut a, 60, 1_000_000);
    assert_eq!(window_words(&w, 0), 1);
    assert_eq!(
        a.pool.voices.iter().filter(|v| v.owner.is_some()).count(),
        1
    );
    // nine generator words, one per drawbar
    let generators = w.iter().filter(|x| (0x9_510A..0x9_5180).contains(&x.0));
    assert_eq!(generators.count(), 9);
}

#[test]
fn percussion_triggers_on_the_first_key_and_releases_the_gate_after_the_last() {
    let mut a = alloc();
    registration(&mut a, [8; 9], true, false);
    let first = on(&mut a, 60, 1_000_000);
    assert_eq!(words(&first, GATE), vec![0]);
    assert_eq!(window_words(&first, 1), 1, "one harmonic sounds");
    let second = on(&mut a, 64, 1_000_100);
    assert!(words(&second, GATE).is_empty(), "single trigger");
    let up = off(&mut a, 60, 2_000_000);
    assert!(words(&up, GATE).is_empty(), "a key is still held");
    let last = off(&mut a, 64, 2_000_100);
    assert_eq!(words(&last, GATE), vec![GATE_RELEASED]);
    assert_eq!(words(&last, G_WORD[1]), vec![0]);
    assert!(off(&mut a, 64, 2_000_200).is_empty());
}

#[test]
fn a_release_before_the_delayed_start_only_silences_the_voice() {
    let mut a = alloc();
    on(&mut a, 60, 1_000_000);
    let w = off(&mut a, 60, 1_000_001);
    let cancelled = a
        .pool
        .voices
        .iter()
        .filter(|v| !v.live && v.owner.is_some())
        .count();
    assert!(cancelled > 0, "delayed voices are cancelled");
    assert!(w.iter().filter(|x| x.1 == IDLE).count() >= cancelled);
}

#[test]
fn a_change_under_held_keys_rewrites_the_windows_and_starts_no_voice() {
    let mut a = alloc();
    assert!(registration(&mut a, [8; 9], true, false).is_empty());
    on(&mut a, 60, 1_000_000);
    let voices = a.pool.voices;
    let lowered = registration(&mut a, [4; 9], true, false);
    assert_eq!(
        (window_words(&lowered, 0), window_words(&lowered, 1)),
        (80, 80)
    );
    assert_eq!(words(&lowered, G_WORD[0]).len(), 1);
    assert_eq!(a.pool.voices, voices);
    // the third harmonic moves the percussion sum a fifth up
    let third = registration(&mut a, [4; 9], true, true);
    let at = |w: u32| words(&third, WINDOW[1] + w - 24);
    assert!(at(60) == vec![0] && at(67)[0] != 0);
    // switching percussion off empties its window and releases the gate
    let off = registration(&mut a, [4; 9], false, true);
    assert_eq!(words(&off, GATE), vec![GATE_RELEASED]);
    assert_eq!(words(&off, WINDOW[1] + 67 - 24), vec![0]);
    assert!(registration(&mut a, [4; 9], false, true).is_empty());
}

/// The generator words of the two percussion wheels of key 60 after playing it once, with an
/// optional percussion switch-off while it is held.
fn second_press_generators(switch_off_under_the_key: bool) -> Vec<u32> {
    let mut a = alloc();
    registration(&mut a, [8; 9], true, false);
    on(&mut a, 60, 1_000_000);
    if switch_off_under_the_key {
        registration(&mut a, [8; 9], false, false);
    }
    off(&mut a, 60, 2_000_000);
    registration(&mut a, [8; 9], true, false);
    let again = on(&mut a, 60, 3_000_000);
    [60usize, 67]
        .into_iter()
        .flat_map(|wheel| words(&again, GEN_BASE + wheel as u32))
        .collect()
}

#[test]
fn a_percussion_switch_off_under_a_key_releases_its_wheel_counts() {
    assert_eq!(
        second_press_generators(true),
        second_press_generators(false)
    );
}

#[test]
fn silence_frees_every_voice() {
    let mut a = alloc();
    on(&mut a, 60, 1_000_000);
    let mut out = Vec::new();
    a.silence(&mut |at, v| out.push((at, v)));
    assert_eq!(out.len(), 20);
    assert!(a.pool.voices.iter().all(|v| v.owner.is_none()));
}

/// The window and gain words the processor ends up with after a drawbar change under held keys,
/// against `tools/arm_b3_alloc_oracle.py --golden-change` (OS v1.66). Needs the OS update file.
#[test]
fn a_drawbar_change_under_held_keys_leaves_the_arm_words() {
    let Some(image) = real_image() else { return };
    let b3 = image
        .key_alloc
        .clone()
        .expect("v1.66 and v1.68 hold the tables");
    for (percussion, third, hash) in [
        (false, false, 0x2f09_5e03_78e2_bb96),
        (true, false, 0x9d75_47de_f168_5018),
        (true, true, 0x1b93_f0f7_4495_f022_u64),
    ] {
        let mut a = B3Alloc::new(image.alloc.clone(), b3.clone(), &image.keys);
        registration(&mut a, [8; 9], percussion, third);
        let mut all: Writes = Vec::new();
        for (i, key) in [48, 60, 64].into_iter().enumerate() {
            all.extend(on(&mut a, key, (1 << 30) + 300 * i as u64));
        }
        all.extend(registration(
            &mut a,
            [8, 6, 8, 0, 0, 0, 0, 0, 4],
            percussion,
            third,
        ));
        let mut dsp = std::collections::BTreeMap::new();
        for (at, word) in all {
            let windows = WINDOW.iter().any(|&w| (w..w + WORDS as u32).contains(&at));
            if windows || G_WORD.contains(&at) {
                dsp.insert(at, word);
            }
        }
        let bytes: Vec<u8> = dsp
            .into_iter()
            .filter(|w| w.1 != 0)
            .flat_map(|(a, v)| [a.to_le_bytes(), v.to_le_bytes()])
            .flatten()
            .collect();
        assert_eq!(
            crate::firmware_setting::fnv1a64(&bytes),
            hash,
            "percussion {percussion} third {third}"
        );
    }
}

/// VERIFIED: the script of `tools/arm_b3_alloc_oracle.py --golden`, ticks and FNV-1a of the writes
/// from that ARM run (drawbars 888888888, OS v1.66; the same with the v1.68 file). Needs the OS
/// update file.
#[test]
fn the_fixed_script_writes_what_the_arm_writes() {
    let Some(image) = real_image() else { return };
    let b3 = image
        .key_alloc
        .clone()
        .expect("v1.66 and v1.68 hold the tables");
    // `(down, key)` of the oracle script; then the ticks of the events from the first (the same
    // in all three runs) and per setting: percussion, third harmonic, writes and their hash
    const SCRIPT: [(bool, usize); 16] = [
        (true, 48),
        (true, 60),
        (true, 64),
        (false, 48),
        (true, 48),
        (true, 72),
        (false, 60),
        (false, 72),
        (true, 72),
        (false, 64),
        (false, 48),
        (false, 72),
        (true, 24),
        (true, 108),
        (false, 24),
        (false, 108),
    ];
    let ticks: [u64; 16] = [
        0, 40, 60, 68, 80, 200, 208, 248, 260, 560, 580, 600, 2100, 2140, 2180, 2300,
    ];
    let golden: [(bool, bool, usize, u64); 3] = [
        (false, false, 1537, 0xdb79_0f4c_12ac_1226),
        (true, false, 1794, 0xdb9c_7eb1_b6c5_99d0),
        (true, true, 1794, 0xbbce_3939_c6fd_4015),
    ];
    for (percussion, third, count, hash) in golden {
        let mut a = B3Alloc::new(image.alloc.clone(), b3.clone(), &image.keys);
        registration(&mut a, [8; 9], percussion, third);
        let mut all: Writes = Vec::new();
        for (&(down, key), tick) in SCRIPT.iter().zip(ticks) {
            let now = (1 << 30) + tick;
            all.extend(if down {
                on(&mut a, key, now)
            } else {
                off(&mut a, key, now)
            });
        }
        let got = all
            .iter()
            .flat_map(|&(at, v)| [at.to_le_bytes(), v.to_le_bytes()].concat())
            .fold(0xcbf2_9ce4_8422_2325u64, |h, b| {
                (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
            });
        assert_eq!(
            (all.len(), got),
            (count, hash),
            "percussion {percussion} third {third}"
        );
    }
}

/// Every key down and then up, against `tools/arm_b3_alloc_oracle.py --golden-all` (OS v1.66):
/// the write count, the writes and the 20 voice records after every event. It reaches the soft
/// clip, the top percussion wheels, the contact delays and voice stealing. Needs the OS update
/// file.
#[test]
fn all_keys_down_and_up_write_and_hold_what_the_arm_does() {
    let Some(image) = real_image() else { return };
    let b3 = image
        .key_alloc
        .clone()
        .expect("v1.66 and v1.68 hold the tables");
    let golden: [(bool, bool, usize, u64, u64); 3] = [
        (
            false,
            false,
            18_530,
            0xf327_31b2_af75_cc09,
            0xc3d8_edb3_3d8d_0da6,
        ),
        (
            true,
            false,
            20_922,
            0x8520_1dd3_267e_4b15,
            0x76ae_0d0d_9562_c5ee,
        ),
        (
            true,
            true,
            20_922,
            0xc481_a17b_96be_d037,
            0xbeea_009f_c081_852f,
        ),
    ];
    for (percussion, third, count, writes, records) in golden {
        let mut a = B3Alloc::new(image.alloc.clone(), b3.clone(), &image.keys);
        registration(&mut a, [8; 9], percussion, third);
        let (mut bytes, mut voices) = (Vec::new(), Vec::new());
        let events = (24..=108)
            .map(|k| (true, k))
            .chain((24..=108).map(|k| (false, k)));
        for (i, (down, key)) in events.enumerate() {
            // the ARM ticks of the oracle run alternate 28 and 32 apart
            let now = (1 << 30) + 30 * i as u64 - 2 * (i as u64 % 2);
            let w = if down {
                on(&mut a, key, now)
            } else {
                off(&mut a, key, now)
            };
            for (at, v) in w {
                bytes.extend_from_slice(&at.to_le_bytes());
                bytes.extend_from_slice(&v.to_le_bytes());
            }
            for v in &a.pool.voices {
                let (who, times) = match v.owner {
                    Some(o) => ([o.0, o.1, o.2], [v.alloc, v.start, v.end]),
                    None => ([254; 3], [1 << 30; 3]),
                };
                voices.extend_from_slice(&who);
                for t in times {
                    voices.extend((t as i64 - (1 << 30)).to_le_bytes());
                }
                voices.extend([u8::from(v.releasing), u8::from(v.live)]);
            }
        }
        let fnv = crate::firmware_setting::fnv1a64;
        assert_eq!(
            (bytes.len() / 8, fnv(&bytes), fnv(&voices)),
            (count, writes, records),
            "percussion {percussion} third {third}"
        );
    }
}

/// The two clip literals in the pool of the gain routine `0xC00BAAE4` (v1.66 `0xC00BAC08`,
/// `+0x54` in v1.68). Needs the OS update file.
#[test]
fn the_clip_values_are_the_literals_of_the_gain_routine() {
    let Some(code) = crate::organ::b3_bass_fw::real_bank0() else {
        return;
    };
    let word = |at: usize| u32::from_le_bytes(code[at..at + 4].try_into().unwrap());
    assert!([0, 0x54]
        .iter()
        .any(|d| [word(0xB_AC08 + d), word(0xB_AC0C + d)] == CLIPPED));
}

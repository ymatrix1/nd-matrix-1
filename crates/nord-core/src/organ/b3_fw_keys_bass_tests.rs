//! The key state on the Bass table (positions of `bass-fw-keys.csv`), against its ARM runs.

use super::b3_bass_fw::real_image;
use super::b3_fw_key_tables::KeyTables;
use super::b3_fw_keys::{phi, B3Keys, BASS_CSV, W1_WORDS, W2_WORDS};

fn bass(tables: &KeyTables, keys: &[u8], d: [u8; 9], third: bool) -> B3Keys {
    let mut b = B3Keys::new_bass(tables);
    b.set_registration(&d, third);
    for &k in keys {
        b.key_down(k);
    }
    b
}

/// The repository holds positions only: the values stay in the user's file (D128).
#[test]
fn the_bass_positions_file_holds_no_values() {
    assert_eq!(BASS_CSV.lines().next(), Some("key,footage,window,index"));
    for line in BASS_CSV.lines().skip(1) {
        let f: Vec<&str> = line.split(',').collect();
        assert_eq!(f.len(), 4, "{line}");
        assert!(f.iter().all(|v| v.parse::<u32>().is_ok()), "{line}");
        assert_ne!(f[2], "0", "{line}: step rows are computed");
    }
}

/// VERIFIED: the per footage tables, scaled by the firmware drawbar law, give the words of an
/// ARM run of the mixed registration `753000642` (`bass-mix-golden.csv`, keys 60 64 67).
/// Needs the OS update file.
#[test]
fn a_mixed_registration_equals_the_arm_run() {
    let Some(image) = real_image() else { return };
    let b = bass(
        &image.keys,
        &[60, 64, 67],
        [7, 5, 3, 0, 0, 0, 6, 4, 2],
        false,
    );
    let mut want = [[0.0f32; W2_WORDS]; 3];
    let mut s = 0.0f32;
    let golden = include_str!("../../../../docs/research/data/bass-mix-golden.csv");
    for line in golden.lines().skip(1) {
        let f: Vec<&str> = line.split(',').collect();
        let (win, i): (usize, usize) = (f[1].parse().unwrap(), f[2].parse().unwrap());
        let v = f32::from_bits(u32::from_str_radix(&f[3][2..], 16).unwrap());
        match win {
            0 => s += v,
            _ => want[win][i] += v,
        }
    }
    let (w1, w2) = b.windows();
    for (got, want) in [(&w1[..], &want[1][..W1_WORDS]), (&w2[..], &want[2][..])] {
        for (g, w) in got.iter().zip(want) {
            assert!((g - w).abs() < 1e-7, "{g} {w}");
        }
    }
    assert!((b.g() - phi(s)).abs() < 1e-6);
}

/// A high footage of an upper key has no word in the 56 word window, but still steps `S`.
#[test]
fn a_footage_past_the_window_still_steps_the_gain() {
    let t = KeyTables::synthetic();
    let b = bass(&t, &[90], [0, 0, 0, 0, 0, 0, 0, 0, 8], false);
    assert!(b.windows().0.iter().all(|&w| w == 0.0));
    assert!((b.g() - t.bass_drawbar(90, 8) * 0.25).abs() < 1e-9);
}

/// VERIFIED: the harmonic edit moves the percussion row of a key from window 2 word `n - 24`
/// to `n - 24 + 7` (ARM key-down, `--harmonic 1`); window 1 and `G` do not move.
#[test]
fn the_third_harmonic_moves_the_percussion_row_seven_words_up() {
    let t = KeyTables::synthetic();
    let second = bass(&t, &[60], [8; 9], false);
    let third = bass(&t, &[60], [8; 9], true);
    let at =
        |b: &B3Keys| -> Vec<usize> { (0..W2_WORDS).filter(|&i| b.windows().1[i] != 0.0).collect() };
    assert_eq!((at(&second), at(&third)), (vec![36], vec![43]));
    assert_eq!(second.windows().0, third.windows().0);
    assert_eq!(second.g(), third.g());
}

#[test]
fn a_harmonic_change_replays_the_held_keys() {
    let t = KeyTables::synthetic();
    let mut b = bass(&t, &[60], [8; 9], false);
    assert!(b.set_registration(&[8; 9], true));
    assert_eq!(b.windows().1, bass(&t, &[60], [8; 9], true).windows().1);
    assert!(!b.set_registration(&[8; 9], true));
}

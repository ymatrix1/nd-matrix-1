//! Per-engine golden renders (the former `render_hash` example, now only this test).
//!
//! Five segments (`tests/support/render_segments.rs`): the full engine, the synth, the organ, the
//! piano and the FX sweep. Their concatenation is the `render_hash` stream. Two checks per
//! segment:
//!
//! * fingerprint (always): byte length, all samples finite, peak and RMS within 0.1 % of the
//!   recorded values. A real behaviour change moves them; platform `libm` last-bit differences
//!   (the CI runs Linux, Windows and macOS) do not.
//! * SHA-256 (exact; set `NS4_GOLDEN_EXACT=1` and run with `--release`): the byte-for-byte
//!   golden. Recorded on Linux x86_64 in a release build; a debug build gives other FX bits
//!   (segment `fx`), so the exact check belongs to release only. Other operating systems are not
//!   verified (platform `libm`), hence opt-in.
//!
//! Re-baselining (only with a PR that says which segment changed and why, `docs/DECISIONS.md` D22):
//!
//! 1. `NS4_GOLDEN_PRINT=1 cargo test --release -p nord-core --test golden_render -- --nocapture`
//!    prints one line per segment (`GOLDEN <name> <bytes> <peak> <rms> <sha256>`) and
//!    `GOLDEN whole <sha256>` (the `render_hash` value `docs/TECH_DEBT.md` and `docs/DECISIONS.md`
//!    quote).
//! 2. Copy the lines into `GOLDEN` and `WHOLE` below, run
//!    `NS4_GOLDEN_EXACT=1 cargo test --release -p nord-core --test golden_render`, and update
//!    the whole-file hash in the docs.

#[path = "support/render_segments.rs"]
mod render_segments;

use render_segments::{segments, sha256_hex, SEGMENT_NAMES};

/// `(name, bytes, peak, rms, sha256)` per segment.
const GOLDEN: [(&str, usize, f64, f64, &str); 5] = [
    (
        "engine",
        480000,
        0.861568,
        0.153267,
        // The piano layers' reverb runs the firmware's 2-frame routine
        // (docs/research/fx-reverb-piano-lle.md; on top of D1763: peak 0.783320 to 0.861568, rms
        // 0.159171 to 0.153267).
        // D1725: the synth layer's reverb runs as often as the firmware calls it (peak 0.755850 to
        // 0.756225, rms 0.157078 to 0.156348).
        // D1314a and D1314 (the synth Amp EQ's 4-frame routine; the firmware reverb words are D1330): Linux
        // x86_64 release; not yet re-run on Windows. D1424: the
        // sustain pedal of this segment plays the modelled pedal noise. Then the piano and organ level
        // set (D1486). D1588: the compressor steps at the firmware call rate (engine and fx).
        // D1595 on top of these: the four synth switches.
        // D1764: the organ firmware words (peak and rms unchanged).
        // D1775: the program reverb runs in f32 (peak 0.783316 to 0.783320, rms 0.159091 to 0.159092).
        // D1763: the sustain pedal plays the noise fitted to a Stage 4 (rms 0.159092 to 0.159303),
        // then its quiet noise bands rising as fitted (rms 0.159303 to 0.159171).
        "b4aa8a7ce78752aaf30e4d5aa4051d7e468b37f09cada4098518f33ac7209458",
    ),
    (
        "synth",
        768000,
        0.306639,
        0.123332,
        // D1595: the Drive stage runs on the segment's synth layers (also at Drive 0).
        // D1769: firmware sample pitch and loop by default (the sample notes of this segment take
        // the SY pitch table step). Linux x86_64 release.
        "a3a7d0c2c53550ece5b0ae12a0ee8aba3493d9c62cdc5d19da83157f14e6879a",
    ),
    (
        "organ",
        96000,
        0.543961,
        0.140001,
        // Organ and piano: the recorded hashes were already stale on Linux x86_64 (`main` gives these
        // too); re-recorded with D1595, fingerprints unchanged.
        // D1764: the organ firmware words (peak and rms unchanged).
        "9be92cd3870517c90d368c22343cec3390da2bab839ce382c36076d5cba7e457",
    ),
    (
        "piano",
        96000,
        0.390195,
        0.140492,
        "2d90fde9b2f49df0f28a5ff2660c388e48ca86b1d175b4893e6a127b0325cdb2",
    ),
    (
        "fx",
        800000,
        0.997823,
        0.199418,
        // D1993: the `FLAM` of this sweep runs the firmware stage (rms 0.202511 to 0.199418).
        // D1775: the program reverb runs in f32 (rms 0.202510 to 0.202511).
        // D1592: the firmware delay feedback effects (rms 0.201054 to 0.202510, FLAM opt-in).
        // D1314, D1330 and D1314b (compressor Fast words, firmware reverb words, the compressor's
        // 0 dBFS second detector, which this sweep reaches): Linux x86_64 release. The output
        // limiter (on by default) acts in this sweep, the only segment that goes over full scale.
        "f56a59a95d7d0cc4437169a78f17d23b4884fe56092a0410d2be48365d30f58b",
    ),
];

/// `(peak, rms, sha256)` of the `fx` segment without the OS update file (`NS4_WAVE_TABLES` unset,
/// the CI case): the Amp has no firmware drive tables and takes the level matched stand-in with its
/// filters (D1371). `GOLDEN` above is the render with the file.
const FX_WITHOUT_FILE: (f64, f64, &str) = (
    0.999990,
    0.207677,
    "6c3f29c8d4a4558405294f7aec0471cc472d15f5423dfe551a8753fb4ab1b536",
);

/// Whole-file SHA-256 of `render_hash` (the five segments joined). Re-recorded on Linux x86_64
/// release for the output limiter, then for D1595 (the four synth switches), D1769, D1764, D1775, D1993
/// D1763 and the piano reverb routine.
const WHOLE: &str = "0e73faea8d4474a5be5b499311073f8d4cd4e7496a3f3ef6b9773eb969f0c910";

/// Peak and RMS of little-endian f32 samples; `None` when one is not finite.
fn stats(bytes: &[u8]) -> Option<(f64, f64)> {
    let (mut peak, mut sum, mut n) = (0f64, 0f64, 0usize);
    for c in bytes.as_chunks::<4>().0 {
        let x = f64::from(f32::from_le_bytes(*c));
        if !x.is_finite() {
            return None;
        }
        peak = peak.max(x.abs());
        sum += x * x;
        n += 1;
    }
    Some((peak, (sum / n.max(1) as f64).sqrt()))
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-3 * b.abs().max(1e-9)
}

/// Renders on a thread with a large stack: the FX chains are big values in a debug build.
fn rendered() -> Vec<(&'static str, Vec<u8>)> {
    std::thread::Builder::new()
        .stack_size(64 * 1024 * 1024)
        .spawn(segments)
        .unwrap()
        .join()
        .unwrap()
}

#[test]
fn every_engine_segment_matches_its_golden_fingerprint() {
    let segs = rendered();
    assert_eq!(
        segs.iter().map(|s| s.0).collect::<Vec<_>>(),
        SEGMENT_NAMES.to_vec()
    );
    let print = std::env::var_os("NS4_GOLDEN_PRINT").is_some();
    let exact = std::env::var_os("NS4_GOLDEN_EXACT").is_some();
    let mut whole = Vec::new();
    for ((name, bytes), (gname, glen, gpeak, grms, ghash)) in segs.iter().zip(GOLDEN) {
        let (peak, rms) = stats(bytes).unwrap_or_else(|| panic!("{name}: non-finite sample"));
        let hash = sha256_hex(bytes);
        if print {
            println!("GOLDEN {name} {} {peak:.6} {rms:.6} {hash}", bytes.len());
            whole.extend_from_slice(bytes);
            continue; // re-baseline mode: print only
        }
        whole.extend_from_slice(bytes);
        let without_file = !nord_core::fx::amp_drive_firmware_loaded();
        let (gpeak, grms, ghash) = if gname == "fx" && without_file {
            FX_WITHOUT_FILE
        } else {
            (gpeak, grms, ghash)
        };
        assert_eq!(*name, gname);
        assert_eq!(bytes.len(), glen, "{name}: length");
        assert!(near(peak, gpeak), "{name}: peak {peak} vs {gpeak}");
        assert!(near(rms, grms), "{name}: rms {rms} vs {grms}");
        if exact {
            assert_eq!(
                hash, ghash,
                "{name}: SHA-256 (re-baseline, see the file docs)"
            );
        }
    }
    if print {
        println!("GOLDEN whole {}", sha256_hex(&whole));
        return;
    }
    // `WHOLE` is the render with the file
    if exact && nord_core::fx::amp_drive_firmware_loaded() {
        assert_eq!(sha256_hex(&whole), WHOLE, "whole render_hash");
    }
}

#[test]
fn sha256_matches_the_standard_vectors() {
    assert_eq!(
        sha256_hex(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(
        sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(sha256_hex(&[b'a'; 1000]).len(), 64);
}

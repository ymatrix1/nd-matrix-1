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
//!   golden. Recorded on Windows x86_64 in a release build; a debug build gives other FX bits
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
        0.735941,
        0.162465,
        // D1314a and D1314 (the synth Amp EQ's 4-frame routine; the firmware reverb words are D1330): Linux
        // x86_64 release; not yet re-run on Windows, so `WHOLE` below is stale too. D1424: the
        // sustain pedal of this segment plays the modelled pedal noise.
        "a9f56c76b3692235c203596714c97ecb1f0a4e8903ee5c31ec289322c0ea4300",
    ),
    (
        "synth",
        768000,
        0.435102,
        0.142186,
        "509b000848ddb5a79b13c0647f836da0cc0ffa63176fc5ca2508ac3ae9642f60",
    ),
    (
        "organ",
        96000,
        0.543961,
        0.140001,
        "618c18bb8e8b5b0f835320a23ef16f5dc12f7a45a38d25b01d97cf2f1414d5be",
    ),
    (
        "piano",
        96000,
        0.390195,
        0.140492,
        "def4da300a454632f1ff69d338af0ddaec11adcc4f0d7b667d2a327374bf164e",
    ),
    (
        "fx",
        800000,
        1.000000,
        0.213286,
        // D1314, D1330 and D1314b (compressor Fast words, firmware reverb words, the compressor's
        // 0 dBFS second detector, which this sweep reaches): Linux x86_64 release.
        "e2cb07afe1abec7b8eb0592f24151987aac9d2e4aa6dc9fc76664298b0529d3e",
    ),
];

/// `(peak, rms, sha256)` of the `fx` segment without the OS update file (`NS4_WAVE_TABLES` unset,
/// the CI case): the Amp has no firmware drive tables and takes the engine drive and cabinet
/// (D128). `GOLDEN` above is the render with the file.
const FX_WITHOUT_FILE: (f64, f64, &str) = (
    1.000000,
    0.289988,
    "accbdd5b2c5e3ba54b214448c8521c5931216839fc66b099afaf446cd5c3f788",
);

/// Whole-file SHA-256 of `render_hash` (the five segments joined). Re-recorded on Windows x86_64
/// release for D1314a (every segment but `piano` moved).
const WHOLE: &str = "6c7d29a80ba25d849581e122ffe31ffc1e420c6cd71bfae977bad24e375e44b9";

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

//! `.nsmp4` and `.npno` sound files: metadata, level model and PCM decode.

use crate::mutate::{fuzz, Rng};
use nord_core::cbin::{decode_npno_stroke, NpnoInstrument, Nsmp4Instrument};
use nord_core::piano::npno_level::NpnoLevel;

fn chunk(out: &mut Vec<u8>, tag: &[u8; 4], version: u32, payload: &[u8]) {
    out.extend_from_slice(tag);
    out.extend_from_slice(&version.to_be_bytes());
    out.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    out.extend_from_slice(payload);
}

/// Header, preset, map with one zone, and one mono stroke of two order 4 frames.
fn nsmp4(residual: u32) -> Vec<u8> {
    let mut d = vec![0u8; 0x3C];
    d[0..4].copy_from_slice(b"CBIN");
    d[4] = 1;
    d[8..12].copy_from_slice(b"nsmp");
    d[0x2C..0x30].copy_from_slice(b"NSMP");
    chunk(&mut d, b"\0hdr", 11, &[b'a'; 112]);
    chunk(&mut d, b"\0sty", 1, &[1; 108]);
    let mut map = vec![0u8; 0x536];
    map[0x525] = 1;
    map[0x527] = 127;
    chunk(&mut d, b"\0map", 21, &map);
    let mut stk = vec![0u8; 0x44];
    stk[8] = 1;
    stk[0x15] = 1;
    stk[0x1E] = 2;
    stk[0x27] = 3;
    for _ in 0..2 {
        // 32 samples of 16 bits, order 4
        stk.extend_from_slice(&(32u32 | 4 << 14 | 15 << 19).to_be_bytes());
        for _ in 0..16 {
            stk.extend_from_slice(&residual.to_be_bytes());
        }
    }
    stk.extend_from_slice(&0x0080_0020u32.to_be_bytes());
    chunk(&mut d, b"\0stk", 11, &stk);
    d
}

/// Two strokes of two mono pages on key 60.
fn npno(channels: u16) -> Vec<u8> {
    let mut d = vec![0u8; 0x0756 + 2 * 0x76];
    d[0..4].copy_from_slice(b"CBIN");
    d[4] = 1;
    d[8..12].copy_from_slice(b"npno");
    d[0x2C..0x30].copy_from_slice(b"CNSP");
    d[0x00B8..0x0138].fill(60);
    d[0x064A..0x064C].copy_from_slice(&channels.to_be_bytes());
    d[0x064D] = 2;
    d[0x064E + 2 * 60 + 1] = 2;
    let pages = d.len();
    for k in 0..2 {
        let rec = 0x0756 + k * 0x76;
        let off = (pages - 0x2C) as u32;
        d[rec + 8..rec + 12].copy_from_slice(&off.to_be_bytes());
        d[rec + 17] = 200;
        d[rec + 19] = 2;
        d[rec + 0x2B] = 100;
    }
    let mut rng = Rng::new(4);
    for _ in 0..2 {
        let mut page = vec![0u8; 1022 * usize::from(channels)];
        page.fill_with(|| rng.next() as u8 & 0x11);
        page[1] = 4 << 5 | 8;
        d.extend_from_slice(&page);
    }
    d
}

#[test]
fn nsmp4_files_never_panic() {
    let fixtures = [nsmp4(0x0001_0001), nsmp4(0x7FFF_8000)];
    fuzz("nsmp4", &fixtures, 3_000, |b| {
        if let Ok(inst) = Nsmp4Instrument::parse(b) {
            let _ = inst.decode_strokes(b);
        }
    });
}

#[test]
fn npno_files_never_panic() {
    let fixtures = [npno(1), npno(2)];
    assert_eq!(
        NpnoInstrument::parse(&fixtures[0]).unwrap().strokes.len(),
        2
    );
    fuzz("npno", &fixtures, 3_000, |b| {
        let _ = NpnoLevel::parse(b);
        if let Ok(inst) = NpnoInstrument::parse(b) {
            for s in inst.strokes.iter().take(4) {
                let _ = decode_npno_stroke(s, b);
            }
        }
    });
}

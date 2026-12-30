//! A synthetic packed stroke: two sine mixes coded in `.nsmp4` blocks with every predictor order.
//! No vendor audio. The layout of a block is the one `decode_nsmp_stk_payload` reads: a header word
//! (values per block in bits 0..14, predictor order in 14..17, loop flag 18, width minus one in
//! 19..23, bit 23 on a block that starts a history) and the residual words of the two channels in
//! turn.

use nord_core::cbin::sample::{parse_nsmp_chunks, Nsmp4Instrument};

/// Frames the stroke holds. A run on the splice stops long before them: after them lie the
/// carrier's bytes, which the unpacker cannot read.
pub const FIXTURE_FRAMES: usize = 1024;
/// Bytes of a `\0stk` header before the blocks (before the zero padding).
const STK_HEADER: usize = 0x44;
/// `(values per channel, predictor order, residual width)`: the first block, flagged in bit 23,
/// then these in turn.
///
/// EMPIRICAL (OS v1.66, SY image): a block without bit 23 must hold a multiple of 32 values; a 48
/// value block there made the unpacker leave the decoder's sequence
/// (`sy_frame_compare --synthetic`). Every unflagged block read in four factory strokes did.
const FIRST_BLOCK: (usize, u32, u32) = (48, 0, 14);
const BLOCKS: [(usize, u32, u32); 5] = [
    (32, 1, 13),
    (64, 2, 13),
    (32, 3, 13),
    (96, 4, 13),
    (64, 0, 14),
];

fn target(n: usize, channel: usize) -> i64 {
    let t = n as f64;
    let (a, b) = [(0.173, 0.041), (0.129, 0.067)][channel];
    (1800.0 * (t * a).sin() + 900.0 * (t * b + 1.0).sin()).round() as i64
}

/// The predictor of `decode_nsmp_stk_payload` (`h[3]` is the newest sample).
fn predict(order: u32, h: &[i64; 4]) -> i64 {
    match order {
        1 => h[3],
        2 => 2 * h[3] - h[2],
        3 => 3 * h[3] - 3 * h[2] + h[1],
        4 => 4 * h[3] - 6 * h[2] + 4 * h[1] - h[0],
        _ => 0,
    }
}

/// `count` residuals of `channel` from frame `at`, tracking the target in closed loop.
fn pack(
    at: usize,
    count: usize,
    order: u32,
    width: u32,
    channel: usize,
    h: &mut [i64; 4],
) -> Vec<u32> {
    let limit = (1i64 << (width - 1)) - 1;
    let (mut words, mut acc, mut held) = (Vec::new(), 0u64, 0u32);
    for n in at..at + count {
        let p = predict(order, h);
        let residual = (target(n, channel) - p).clamp(-limit, limit);
        *h = [h[1], h[2], h[3], p + residual];
        acc = (acc << width) | (residual as u64 & ((1 << width) - 1));
        held += width;
        if held >= 32 {
            held -= 32;
            words.push((acc >> held) as u32);
        }
    }
    if held > 0 {
        words.push((acc << (32 - held)) as u32);
    }
    words
}

/// A whole stereo `\0stk` payload with the tail selector `tail_mode`.
pub fn synthetic_payload(tail_mode: u8) -> Vec<u8> {
    let mut out = vec![0u8; STK_HEADER + 8];
    out[5] = 60; // root key
    out[6..8].copy_from_slice(&35_012u16.to_be_bytes());
    out[8] = 2;
    out[nord_core::cbin::sample_tail::STK_TAIL_OFFSET] = tail_mode;
    let mut history = [[0i64; 4]; 2];
    let mut at = 0;
    let blocks = std::iter::once(&FIRST_BLOCK).chain(BLOCKS.iter().cycle());
    for (i, &(count, order, width)) in blocks.enumerate() {
        if at >= FIXTURE_FRAMES {
            break;
        }
        let restart = u32::from(i == 0) << 23;
        let head = restart | ((width - 1) << 19) | (order << 14) | (2 * count as u32);
        out.extend_from_slice(&head.to_be_bytes());
        let l = pack(at, count, order, width, 0, &mut history[0]);
        let r = pack(at, count, order, width, 1, &mut history[1]);
        for (a, b) in l.iter().zip(&r) {
            out.extend_from_slice(&a.to_be_bytes());
            out.extend_from_slice(&b.to_be_bytes());
        }
        at += count;
    }
    // end of stream word of a stereo stroke
    out.extend_from_slice(&0x0080_0040u32.to_be_bytes());
    out
}

fn blocks_start(payload: &[u8]) -> usize {
    let mut p = STK_HEADER;
    while payload.get(p..p + 4) == Some(&[0; 4]) {
        p += 4;
    }
    p
}

/// Writes the synthetic blocks over the start of the stroke of `file` (an `.nsmp4`) that serves
/// `note` / `velocity`, keeping the file's header and layout. Returns the synthetic payload with
/// the carrier's tail selector, the reference of `run`.
pub fn splice_stroke(file: &mut [u8], note: u8, velocity: u8) -> Result<Vec<u8>, String> {
    let inst = Nsmp4Instrument::parse(file).map_err(|e| format!("{e:?}"))?;
    let zone = inst.find_zone(note, velocity).ok_or("no zone")?;
    let chunks = parse_nsmp_chunks(file).map_err(|e| format!("{e:?}"))?;
    let chunk = chunks
        .iter()
        .find(|c| &c.tag == b"\0stk" && c.payload.get(..4) == Some(&zone.stroke_id.to_be_bytes()))
        .ok_or("no stroke")?;
    if chunk.payload.get(8) != Some(&2) {
        return Err("the carrier stroke is not stereo".into());
    }
    let at = chunk.payload.as_ptr() as usize - file.as_ptr() as usize;
    let (start, len) = (blocks_start(chunk.payload), chunk.payload.len());
    let tail_mode = chunk.payload[nord_core::cbin::sample_tail::STK_TAIL_OFFSET];
    let synthetic = synthetic_payload(tail_mode);
    let new = &synthetic[blocks_start(&synthetic)..];
    if start + new.len() > len {
        return Err("the carrier stroke is shorter than the fixture".into());
    }
    file[at + start..at + start + new.len()].copy_from_slice(new);
    Ok(synthetic)
}

#[cfg(test)]
mod tests {
    use super::*;
    use nord_core::cbin::sample::decode_nsmp_stk_payload;

    #[test]
    fn the_decoder_returns_the_two_signals_through_every_order() {
        let d = decode_nsmp_stk_payload(&synthetic_payload(2)).expect("decodes");
        let right = d.right.expect("stereo");
        assert!(d.left.len() >= FIXTURE_FRAMES);
        #[allow(clippy::needless_range_loop)]
        for n in 0..FIXTURE_FRAMES {
            // the codec is lossless once the predictor has a history: the residual never clips
            for (got, channel) in [(d.left[n], 0), (right[n], 1)] {
                assert_eq!(
                    (got * 8192.0) as i64,
                    target(n, channel),
                    "frame {n} ch {channel}"
                );
            }
        }
        assert_eq!(d.tail_mode, 2);
    }

    #[test]
    fn a_splice_needs_a_stereo_carrier() {
        assert!(splice_stroke(&mut [0u8; 64], 60, 100).is_err());
    }
}

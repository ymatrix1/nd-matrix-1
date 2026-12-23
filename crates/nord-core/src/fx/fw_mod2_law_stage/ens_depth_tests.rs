//! `ENS` tap times against the depth words the unit kinds write
//! (`docs/research/fx-mod2-unit-words.md`).

use super::{index, FwLawStage};

#[test]
fn the_ens_taps_scale_with_the_depth_words() {
    // The synth unit writes twice the depth words c[2..4] and runs at 2F. The image words
    // c[6], c[7], c[10] multiply the depth, so the taps double in frames there.
    let taps = |scale: f32| {
        let fs = crate::organ::FIRMWARE_FRAME_RATE_HZ as f32;
        let mut st = FwLawStage::new(8, 64, 64, fs).unwrap();
        for off in 2..=4 {
            let depth = f32::from_bits(st.word(off)) * scale;
            st.st.ctx[index(off)] = depth.to_bits();
        }
        for _ in 0..8_000 {
            st.process_frame([0.0, 0.0]);
        }
        // the integer tap offsets the routine leaves behind (frames behind the write)
        [-26, -20, -14].map(|off| st.word(off) as i32)
    };
    let (piano, synth) = (taps(1.0), taps(2.0));
    for (p, s) in piano.into_iter().zip(synth) {
        assert!(p < -10, "a tap of {p} frames");
        // tap = depth * (c[6] +- lfo) - 2: only the constant 2 frames do not double
        assert!((s - (2 * p + 2)).abs() <= 2, "{p} frames against {s}");
    }
}

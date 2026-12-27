//! The SY chip's frame words for a sample note against the native engine's decoder, tail filter,
//! sinc kernels and step (bean `ns4-lla7`, `docs/research/sy-frames-native.md`).
//!
//! The pinned words are the chip's output for a synthetic stroke, so that half runs everywhere.
//! The other half runs the images and needs `NS4_LLE_DIR` with `arm/eeprom-sample.bin` and
//! `arm/sample.nsmp4`; without them it prints `SKIPPED`.

#[path = "support/sy_frames_golden.rs"]
mod golden;

use nord_core::cbin::sample_tail::tail_coefficients;
use nord_lle::golden::fw::{dir_from_env, FirmwareWorld};
use nord_lle::sample_pcm::ring_of_payload;
use nord_lle::sy_frames::{
    compare, native_step, run, splice_stroke, synthetic_payload, Interrupt, Native, Note,
};

/// The bound `oracle_sy_voice.rs` verified for the engine's resampler against the chip: two ulps
/// of a value in `[0.25, 0.5)`.
const BOUND: f32 = 1.2e-7;
/// Root key and rate of the carrier stroke of the pinned run, and its tail selector.
const ROOT: u8 = 60;
const RATE_HZ: f64 = 35_012.0;
const TAIL_MODE: u8 = 2;

fn pinned_interrupts() -> Vec<Interrupt> {
    let gain = f32::from_bits(golden::GAIN);
    let mut position = 0xFB00_0000u32;
    golden::WORDS
        .iter()
        .map(|words| {
            let i = Interrupt {
                position,
                step: golden::STEP,
                gain: [gain; 2],
                kernel: 2,
                words: words.map(f32::from_bits),
            };
            position = position.wrapping_add(golden::STEP * 2);
            i
        })
        .collect()
}

#[test]
fn the_native_decoder_and_resampler_give_the_pinned_frame_words() {
    let tail = tail_coefficients(TAIL_MODE).expect("selector 2");
    let pcm = ring_of_payload(&synthetic_payload(TAIL_MODE), tail.0, tail.1).expect("decodes");
    let native = Native {
        pcm: &pcm,
        key: 60,
        step: native_step(60, ROOT, RATE_HZ),
    };
    let r = compare(&pinned_interrupts(), &native);
    assert_eq!((r.interrupts, r.kernel_breaks), (64, 0));
    assert!(r.peak > 0.2, "the stroke sounds: {r:?}");
    for errors in [r.max_ext40, r.max_engine, [r.max_native_position; 2]] {
        assert!(errors[0] <= BOUND && errors[1] <= BOUND, "{r:?}");
    }
    // the DSP divides with `recips`: its step word is within 2 units of the native step
    assert!(
        (r.native_step_units - f64::from(r.step_word)).abs() < 2.0,
        "{r:?}"
    );
}

#[test]
fn a_shifted_stroke_does_not_pass() {
    let tail = tail_coefficients(TAIL_MODE).expect("selector 2");
    let mut pcm = ring_of_payload(&synthetic_payload(TAIL_MODE), tail.0, tail.1).expect("decodes");
    pcm.drain(..2); // one frame early
    let native = Native {
        pcm: &pcm,
        key: 60,
        step: native_step(60, ROOT, RATE_HZ),
    };
    assert!(compare(&pinned_interrupts(), &native).max_ext40[0] > 1e-3);
}

#[test]
fn the_images_give_native_frame_words_for_the_synthetic_stroke_and_the_sample() {
    let Some(dir) = dir_from_env() else {
        nord_testskip::skip("NS4_LLE_DIR not set");
        return;
    };
    let Ok(file) = std::fs::read(dir.join("arm/sample.nsmp4")) else {
        nord_testskip::skip("no sample.nsmp4");
        return;
    };
    let Ok(mut world) = FirmwareWorld::open(&dir) else {
        nord_testskip::skip("firmware world not complete");
        return;
    };
    let note = |interrupts| Note {
        key: 60,
        velocity: 100,
        ticks: 9000,
        interrupts,
    };

    let mut spliced = file.clone();
    let reference = splice_stroke(&mut spliced, 60, 100).expect("splice");
    let o = run(&mut world, &spliced, Some(&reference), note(256)).expect("synthetic run");
    let r = o.report;
    assert_eq!((r.position_breaks, r.kernel_breaks), (0, 0), "{r:?}");
    assert!(r.max_ext40[0] <= BOUND && r.max_ext40[1] <= BOUND, "{r:?}");
    // the pinned words are those of one carrier: compare them when this is it
    if o.interrupts[0].step == golden::STEP && o.interrupts[0].gain[0].to_bits() == golden::GAIN {
        for (i, want) in o.interrupts.iter().zip(&golden::WORDS) {
            assert_eq!(i.words.map(f32::to_bits), *want);
        }
    }

    let mut world = FirmwareWorld::open(&dir).expect("world");
    let r = run(&mut world, &file, None, note(usize::MAX))
        .expect("sample run")
        .report;
    assert_eq!((r.position_breaks, r.kernel_breaks), (0, 0), "{r:?}");
    // louder strokes round at a coarser ulp: 4e-7 of the peak covers every run of the note
    let bound = BOUND.max(4.0e-7 * r.peak);
    assert!(r.max_ext40[0] <= bound && r.max_ext40[1] <= bound, "{r:?}");
}

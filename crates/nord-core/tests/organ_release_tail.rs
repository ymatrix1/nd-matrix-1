//! What keeps the organ sounding after note off (bean `ns4-fso1`,
//! `docs/research/organ-release-tail.md`): the delay memory of the organ processor and of the
//! Leslie, both opt-in. The default render has neither and stops with the key weights' ramp.
//!
//! The levels checked are only "still sounding" against "silent", not fitted to the oracle. The
//! processor case needs the OS update file named by `NS4_WAVE_TABLES` and returns early without it.

use nord_core::engine::Stage4Engine;
use nord_core::render_opts::FirmwareOptions;

const RATE: f32 = 48_000.0;

fn frames(seconds: f32) -> usize {
    (seconds * RATE) as usize
}

fn rms(x: &[f32]) -> f32 {
    (x.iter().map(|s| s * s).sum::<f32>() / x.len() as f32).sqrt()
}

/// Level of `from..to` seconds after note off, in dB under the level of the held note.
fn release_db(options: &FirmwareOptions, rotary: bool, from: f32, to: f32) -> f32 {
    let mut e = Stage4Engine::new(RATE);
    e.reserve_audio_stages();
    options.apply_exact(&mut e);
    e.organ_a.rotary_enabled = rotary;
    e.organ_a.note_on(60);
    let held: Vec<f32> = (0..frames(0.4))
        .map(|_| e.organ_a.render_frame()[0])
        .collect();
    e.organ_a.note_off(60);
    let tail: Vec<f32> = (0..frames(to))
        .map(|_| e.organ_a.render_frame()[0])
        .collect();
    let held = rms(&held[frames(0.3)..]);
    assert!(held > 1e-4, "the held note is silent: {held}");
    20.0 * (rms(&tail[frames(from)..]) / held + 1e-9).log10()
}

#[test]
fn the_default_organ_is_silent_40_ms_after_note_off() {
    let db = release_db(&FirmwareOptions::default(), false, 0.040, 0.080);
    assert!(db < -90.0, "{db} dB");
}

#[test]
fn the_firmware_leslie_keeps_the_note_sounding() {
    let leslie = FirmwareOptions {
        leslie_firmware: true,
        ..FirmwareOptions::default()
    };
    let with = release_db(&leslie, true, 0.020, 0.030);
    let without = release_db(&FirmwareOptions::default(), true, 0.020, 0.030);
    assert!(with > -45.0, "firmware Leslie: {with} dB");
    assert!(without < -45.0, "engine rotary: {without} dB");
}

#[test]
fn the_b3_processor_keeps_the_note_sounding() {
    let mut probe = Stage4Engine::new(RATE);
    probe.reserve_audio_stages();
    // the stage exists only once the processor is switched on
    probe.organ_a.set_b3_processor(true);
    if !probe.organ_a.b3_firmware_loaded() {
        nord_testskip::skip("needs the OS update file (NS4_WAVE_TABLES)");
        return;
    }
    let processor = FirmwareOptions {
        b3_processor: Some(true),
        ..FirmwareOptions::default()
    };
    let db = release_db(&processor, false, 0.040, 0.080);
    assert!(db > -75.0, "{db} dB");
}

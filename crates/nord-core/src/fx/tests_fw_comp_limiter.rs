//! The second detector of the firmware compressor (opt-in `compressor_limiter`,
//! `docs/research/fx-compressor-limiter.md`).

use super::*;
use crate::organ::FIRMWARE_FRAME_RATE_HZ;

/// A compressor-only chain at the frame rate, `kCmpAmt` 95.
fn chain(limiter: bool, enabled: bool) -> LayerFxChain {
    let mut fx = LayerFxChain::new_native(FIRMWARE_FRAME_RATE_HZ as f32);
    fx.reverb_model = ReverbModel::Off;
    fx.firmware_fx = FirmwareFx {
        compressor: true,
        compressor_row: true,
        compressor_limiter: limiter,
        ..FirmwareFx::OFF
    };
    fx.comp_enabled = enabled;
    fx.comp_amount = 95.0 / 127.0;
    fx
}

/// Settled output in dBFS of a constant-peak input (a square wave) of `level_db`.
fn settled_db(fx: &mut LayerFxChain, level_db: f32) -> f32 {
    let a = 10f32.powf(level_db / 20.0);
    let mut y = 0.0;
    for k in 0..12_000 {
        let x = if k % 2 == 0 { a } else { -a };
        y = fx.process_frame([x, x])[0];
    }
    20.0 * y.abs().log10()
}

fn second_threshold(fx: &mut LayerFxChain) -> f32 {
    let word = fx
        .fw_comp
        .as_mut()
        .expect("stage built")
        .compressor_mut()
        .words()[(fw_compressor_ctx::THRESHOLD + 1 + 0x20) as usize];
    f32::from_bits(word)
}

#[test]
fn the_default_keeps_the_ports_second_threshold() {
    let mut fx = chain(false, true);
    // quiet level first: the first detector releases slowly
    let mid = settled_db(&mut fx, -18.0);
    let loud = settled_db(&mut fx, -6.0);
    assert!((second_threshold(&mut fx) + 26.929).abs() < 1e-3);
    // a limiter at the kCmpAmt threshold: the output hardly follows the input
    assert!((loud - mid).abs() < 0.1, "-18 dB: {mid}, -6 dB: {loud}");
    assert!((loud + 14.04).abs() < 0.1, "{loud}");
}

#[test]
fn the_switch_leaves_the_image_word_and_the_firmware_static_curve() {
    let mut fx = chain(true, true);
    let mid = settled_db(&mut fx, -18.0);
    assert_eq!(second_threshold(&mut fx), 0.0);
    assert!((mid + 12.10).abs() < 0.1, "{mid}");
    let loud = settled_db(&mut fx, -6.0);
    assert!((loud + 8.78).abs() < 0.1, "{loud}");
}

#[test]
fn the_switch_does_not_depend_on_when_the_compressor_was_switched_on() {
    let mut on = chain(true, true);
    let direct = settled_db(&mut on, -6.0);
    let mut late = chain(true, false);
    settled_db(&mut late, -6.0);
    late.comp_enabled = true;
    let after = settled_db(&mut late, -6.0);
    assert_eq!(second_threshold(&mut late), 0.0);
    assert!((direct - after).abs() < 0.05, "{direct} vs {after}");
}

#[test]
fn switching_back_off_restores_the_ports_word() {
    let mut fx = chain(true, true);
    settled_db(&mut fx, -6.0);
    fx.firmware_fx.compressor_limiter = false;
    let back = settled_db(&mut fx, -6.0);
    assert!((back + 14.04).abs() < 0.1, "{back}");
}

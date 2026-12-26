//! The FX1 bus word switch of the piano (`--firmware-piano-fx1`).
//!
//! The SMP chip's layer buses enter FX core 1 through two words that multiply to 2.85 (+9.10 dB);
//! the organ enters at unity. The switch adds that stage behind the piano receiver chain, so the
//! native piano-to-organ balance reads like the firmware's (`docs/research/piano-organ-lle-balance.md`).
//! It turns the chain (`--firmware-piano-chain`) on, the stage it belongs to. On by default since D1486
//! (`--legacy-piano-fx1` opts out); plain field writes, safe between blocks.

use crate::engine::Stage4Engine;

/// Applies `--firmware-piano-fx1` to the engine.
pub fn apply_piano_fx1(engine: &mut Stage4Engine, on: bool) {
    engine.firmware_piano_fx1 = on;
}

/// Applies `--piano-fx1-front` (D1621) to the engine.
pub fn apply_piano_fx1_front(engine: &mut Stage4Engine, on: bool) {
    engine.piano_fx1_front = on;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render_opts::FirmwareOptions;

    #[test]
    fn the_switch_brings_the_chain_and_the_opt_out_drops_both() {
        let d = FirmwareOptions::default();
        assert!(d.piano_fx1 && !FirmwareOptions::legacy_all().piano_fx1);
        let off = FirmwareOptions::from_args(&["--legacy-piano-fx1".to_string()]).unwrap();
        assert!(!off.piano_fx1 && off.summary().contains("legacy-piano-fx1"));
        let mut e = Stage4Engine::new(48_000.0);
        off.apply_to(&mut e);
        assert!(!e.firmware_piano_fx1 && !e.piano_a.receiver_chain_scale);
        d.apply_exact(&mut e);
        assert!(e.firmware_piano_fx1 && e.piano_a.receiver_chain_scale);
    }

    #[test]
    fn the_front_placement_is_opt_in() {
        assert!(!FirmwareOptions::default().piano_fx1_front);
        let on = FirmwareOptions::from_args(&["--piano-fx1-front".to_string()]).unwrap();
        assert!(on.piano_fx1_front && on.summary().contains("piano-fx1-front"));
        let mut e = Stage4Engine::new(48_000.0);
        on.apply_to(&mut e);
        assert!(e.piano_fx1_front);
        FirmwareOptions::default().apply_exact(&mut e);
        assert!(!e.piano_fx1_front);
    }

    #[test]
    fn the_field_alone_brings_the_chain() {
        let o = FirmwareOptions {
            piano_fx1: true,
            ..FirmwareOptions::default()
        };
        let mut e = Stage4Engine::new(48_000.0);
        o.apply_to(&mut e);
        assert!(e.piano_a.receiver_chain_scale && e.piano_b.receiver_chain_scale);
        let mut e = Stage4Engine::new(48_000.0);
        o.apply_exact(&mut e);
        assert!(e.piano_a.receiver_chain_scale && e.piano_b.receiver_chain_scale);
    }
}

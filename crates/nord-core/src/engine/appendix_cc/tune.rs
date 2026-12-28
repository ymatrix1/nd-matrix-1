//! Coarse and fine tune controllers. The engine layer holds one `pitch_cents`; the two parts are
//! kept beside it so that each controller moves only its own.

use super::*;

/// The parts last set and the `pitch_cents` they made.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(in crate::engine) struct TuneParts {
    coarse: i16,
    fine: i16,
    cents: f32,
}

/// Parts of a tune set elsewhere (program load, panel): `100 * coarse + fine`, `fine` within
/// half a semitone. At exactly half a semitone the coarse step nearer to zero is taken.
fn split(cents: f32) -> TuneParts {
    let coarse = (cents.abs() / 100.0 - 0.5).ceil().max(0.0).copysign(cents);
    TuneParts {
        coarse: coarse as i16,
        fine: (cents - 100.0 * coarse).round() as i16,
        cents,
    }
}

impl Stage4Engine {
    pub(super) fn tune_cc(&mut self, coarse: Option<i16>, fine: Option<i16>) {
        let now = self.synth_a.pitch_cents;
        let mut parts = if self.appendix_tune.cents == now {
            self.appendix_tune
        } else {
            split(now)
        };
        parts.coarse = coarse.unwrap_or(parts.coarse);
        parts.fine = fine.unwrap_or(parts.fine);
        parts.cents = f32::from(100 * parts.coarse + parts.fine);
        self.synth_a.pitch_cents = parts.cents;
        self.appendix_tune = parts;
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{cc, engine};
    use super::*;

    #[test]
    fn coarse_and_fine_tune_keep_each_other() {
        let mut e = engine();
        cc(&mut e, TUNE_FINE, 127);
        assert_eq!(e.synth_a.pitch_cents, 50.0);
        cc(&mut e, TUNE_COARSE, 127);
        assert_eq!(e.synth_a.pitch_cents, 2450.0);
        cc(&mut e, TUNE_FINE, 0);
        assert_eq!(e.synth_a.pitch_cents, 2350.0);
        cc(&mut e, TUNE_COARSE, 0);
        assert_eq!(e.synth_a.pitch_cents, -2450.0);
        // a tune set elsewhere is split again
        e.synth_a.pitch_cents = 707.0;
        cc(&mut e, TUNE_COARSE, 64);
        assert_eq!(e.synth_a.pitch_cents, 7.0);
    }
}

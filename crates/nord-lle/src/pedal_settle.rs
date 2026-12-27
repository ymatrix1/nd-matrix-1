//! Lets the firmware finish its startup read of the sustain pedal jack before a scripted pedal.
//!
//! The LLE has no converter, so the pedal jack samples of the buffer `0x8000F800` stay 0. The
//! firmware reads the jack once about 0.84 s after the boot reaches its main loop and posts that
//! reading to the same hold level that MIDI CC 64 sets. A pedal scripted before that tick was
//! cleared there, so a held note was released (`docs/research/lle-pedal-jack.md`).
//!
//! A harness that scripts a sustain or sostenuto pedal runs [`settle`] on the booted ARM first.
//! The ticks are before engine tick 0, so the event script keeps its tick numbers. Runs without
//! a pedal are not touched, so their pins and digests stay.

use crate::arm::ArmHost;
use nord_core::lle_io::{LleEvent, Pedal};

/// ARM ticks from the booted main loop until the pedal jack has been read.
///
/// VERIFIED: with no MIDI pedal the last key manager (`0xC00C73EC`) call up to tick 30,000 after
/// `Arm0::boot` is at tick 20,185 and its level follows the jack samples (0 and `0x80` give 0,
/// `0xFF` gives the level of CC 64 = 127), and a CC 64 sent at tick 14,000 is overwritten there.
/// Checked by `tests::the_last_reading_follows_the_jack_samples` in
/// `crates/nord-lle/tests/pedal_jack_fw.rs` (`NS4_LLE_DIR`), OS v1.66. The margin to 20,200 is a
/// choice. ASSUMED for any other OS version.
pub const JACK_SETTLE_TICKS: u64 = 20_200;

/// MIDI controller numbers of the sustain and sostenuto pedals.
///
/// ASSUMED for 66: only CC 64 was seen to be overwritten by the jack reading; sostenuto is treated
/// the same way because settling costs only ARM ticks before tick 0.
const HOLD_CCS: [u8; 2] = [64, 66];

/// Whether `e` sets a pedal whose level the jack reading would overwrite.
pub fn is_hold_pedal(e: &LleEvent) -> bool {
    match e {
        LleEvent::ControlChange { controller, .. } => HOLD_CCS.contains(controller),
        LleEvent::Pedal { pedal, .. } => matches!(pedal, Pedal::Sustain | Pedal::Sostenuto),
        _ => false,
    }
}

/// Runs `arm` for [`JACK_SETTLE_TICKS`] when `events` hold a sustain or sostenuto pedal; returns
/// the ticks run. The DSP messages the firmware completes meanwhile stay queued and reach the DSPs
/// with the first engine tick.
pub fn settle<'a, A: ArmHost + ?Sized>(
    arm: &mut A,
    events: impl IntoIterator<Item = &'a LleEvent>,
) -> Result<u64, String> {
    if !events.into_iter().any(is_hold_pedal) {
        return Ok(0);
    }
    for _ in 0..JACK_SETTLE_TICKS {
        arm.tick()?;
    }
    Ok(JACK_SETTLE_TICKS)
}

#[cfg(test)]
mod tests {
    use super::*;
    use nord_arm::machine::system::Message;

    #[derive(Default)]
    struct Count(u64);

    impl ArmHost for Count {
        fn tick(&mut self) -> Result<(), String> {
            self.0 += 1;
            Ok(())
        }
        fn take_messages(&mut self, _out: &mut Vec<Message>) {}
        fn midi(&mut self, _bytes: &[u8]) {}
    }

    fn cc(controller: u8) -> LleEvent {
        LleEvent::ControlChange {
            channel: 0,
            controller,
            value: 127,
        }
    }

    #[test]
    fn a_scripted_sustain_or_sostenuto_pedal_settles_the_arm() {
        for c in [64, 66] {
            let mut arm = Count::default();
            assert_eq!(settle(&mut arm, &[cc(c)]), Ok(JACK_SETTLE_TICKS));
            assert_eq!(arm.0, JACK_SETTLE_TICKS, "CC {c}");
        }
        let pedal = LleEvent::Pedal {
            channel: 0,
            pedal: Pedal::Sustain,
            value: 127,
        };
        assert!(is_hold_pedal(&pedal));
    }

    #[test]
    fn a_run_without_a_hold_pedal_is_not_touched() {
        let mut arm = Count::default();
        assert_eq!(settle(&mut arm, &[cc(4), cc(67), LleEvent::Nop]), Ok(0));
        assert_eq!(arm.0, 0);
    }
}

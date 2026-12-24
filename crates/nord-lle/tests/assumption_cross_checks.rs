//! Cross-crate consistency checks and gap pins for the LLE assumption audit
//! (`docs/research/lle-assumption-audit.md`, beans `ns4-llab` and `ns4-llac`).

use nord_arm::machine::dsp_return;
use nord_lle::clock::{PASS_DEN, PASS_NUM};
use nord_lle::engine::{core_digest, SY_COMM};
use nord_lle::tick_budget::TIMER_HZ;
use nord_sharc::audio_clock::{FRAMES_PER_PASS, FRAME_DIVISOR, MASTER_CLOCK_HZ};
use nord_sharc::core::sdram::BASE as SDRAM_BASE;
use nord_sharc::core::Core;
use nord_sharc::runner::live_sy;

#[test]
fn sy_return_constants_match_live_sy_and_engine() {
    assert_eq!(dsp_return::SY_CHIP, u32::from(SY_COMM));
    assert_eq!(dsp_return::VOICES, live_sy::VOICES);
    assert_eq!(dsp_return::STATE_BASE, live_sy::STATE_WORD);
    assert_eq!(dsp_return::STATE_STRIDE, live_sy::REC_STRIDE);
    assert_eq!(
        dsp_return::IDLE_STATES,
        [live_sy::STATE_IDLE, live_sy::STATE_RESET]
    );
    assert_eq!(
        dsp_return::BUSY_STATES,
        [live_sy::STATE_PREPARE, live_sy::STATE_GO]
    );
}

#[test]
fn pass_ratio_matches_exact_master_clock_arithmetic() {
    // F / FRAMES_PER_PASS / TIMER_HZ = 44_444_000 / 1024 / 2 / 24_000 = 1_388_875 / 1_536_000
    let num = MASTER_CLOCK_HZ as u64;
    let den = (FRAME_DIVISOR as u64) * u64::from(FRAMES_PER_PASS) * TIMER_HZ;
    assert_eq!(
        u128::from(PASS_NUM) * u128::from(den),
        u128::from(PASS_DEN) * u128::from(num)
    );
}

#[test]
fn core_digest_covers_dm_and_the_sdram_window() {
    // A22 of docs/research/lle-assumption-audit.md: the delay lines are part of the digest.
    let mut c = Core::new(&vec![0u8; 0x10_0000]);
    let base = core_digest(&c);

    c.dm_write(0x9_0000, 0x1234_5678).unwrap();
    let after_dm = core_digest(&c);
    assert_ne!(after_dm, base);

    c.dm_write(SDRAM_BASE, 0xDEAD_BEEF).unwrap();
    assert_ne!(core_digest(&c), after_dm);
}

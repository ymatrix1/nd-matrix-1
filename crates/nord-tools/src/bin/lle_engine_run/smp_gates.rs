//! `--smp-gates TICK` of `lle_engine_run`: a stand-in that opens the SMP post stage gates again, so
//! the piano reaches its transmit ring and with it the firmware FX routing
//! (`docs/research/lle-mixed-program-piano.md`).

use nord_arm::machine::system::Message;

/// VERIFIED: the four SMP gate words the ARM's post-recall settle job writes `0.0` to
/// (`0xC00ABBE8..0xC00ABC18`, `docs/research/golden-audio.md` s22; checked by
/// `test_the_smp_gate_words_are_the_settle_job_literals` in `tools/tests/test_verified_fw_ui_values.py`).
const GATE_WORDS: [u32; 4] = [0x9_403E, 0x9_4042, 0x9_4046, 0x9_404A];
/// EMPIRICAL (seen in one LLE run): the value the ARM's boot writes to the same words before tick 0 (`golden-audio.md`
/// s22). ASSUMED: that the instrument has them at this value again when a key sounds; no firmware
/// path that writes it back was found.
const OPEN_BITS: u32 = 1.0f32.to_bits();
/// The SMP chip and its DSP write path, as the ARM posts the words.
const SMP_COMM: u8 = 1;
const SMP_PATH: u8 = 4;

/// The writes of `--smp-gates TICK`, for the runner's scheduled message list.
pub(super) fn parse(v: &str) -> Result<Vec<(u64, Message)>, String> {
    let tick: u64 = v.parse().map_err(|e| format!("--smp-gates {v:?}: {e}"))?;
    GATE_WORDS
        .iter()
        .map(|w| {
            nord_lle::scheduled::parse_line(&format!(
                "{tick}:{SMP_COMM}:{SMP_PATH}:{w:#x}:{OPEN_BITS:#x}"
            ))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_four_gate_words_get_one_at_the_tick() {
        let m = parse("1000").unwrap();
        assert_eq!(m.len(), 4);
        for ((tick, msg), word) in m.iter().zip(GATE_WORDS) {
            assert_eq!(*tick, 1000);
            let same = nord_lle::scheduled::parse_line(&format!("1000:1:4:{word:#x}:0x3f800000"));
            assert_eq!(*msg, same.unwrap().1);
        }
        assert!(parse("x").is_err());
    }
}

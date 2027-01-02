//! The SMP (piano sample) chip of `sharc-live` (OQ41, D185): constants and the ring tap.
//!
//! The SMP image runs like the SY1SY2 image (no poll loop, FIFO reset interrupt 13, audio
//! interrupt 17, `live_sy::SyModel`), with three differences, all from `docs/research/smp-voice.md`
//! and `piano-bus-convention.md`:
//!
//! | Item | SY1SY2 | SMP | Tag |
//! |---|---|---|---|
//! | Entry after the loader | `0x1C0B2D` | `0x1C11E0` | VERIFIED (`every_reset_vector_jumps_to_the_preset_entry`) |
//! | Command FIFO base | `0x93046` | `0x92196` | VERIFIED (`the_smp_image_holds_the_fifo_index_bias_and_cap`) |
//! | Start-up status word | none | `DM(0x5201) = 0x40` (IOP register, plain memory) | VERIFIED (`every_preset_boots_its_real_image_and_finishes_its_passes`) |
//! | Output | frame buffer behind `DM(0x93590)` | post stage ring `0xB2000` / `0xB2014`, 1 stereo frame per interrupt (D200) | EMPIRICAL (listing + `smp_post_stage.scn`, `piano-bus-convention.md` s2b) |
//!
//! The ring holds float words (`bus * 2^-29`) in a 10 word TDM frame: left at `+0`, right at `+1`
//! of each frame, second frame at `+10`. The page ring refill runs through the external port DMA
//! chains of `epchain.rs` against the flash image of `smpflash.rs` (`L`, `F` commands, D191). The voice
//! advances once the command FIFO index carries the ISR bias [`INDEX_BIAS`] and the batch is capped
//! by [`FIFO_CAP`] (D199); the tap then carries varying audio (`docs/research/smp-page-refill.md`).
use crate::core::Core;

/// SMP command FIFO base (`I0` after the FIFO reset interrupt).
pub const FIFO_BASE: u32 = 0x9_2196;
/// VERIFIED: the SMP start-up loads `R3 = 0x80000` (`the_smp_image_holds_the_fifo_index_bias_and_cap`).
/// EMPIRICAL (recorded run, to upgrade: a test that repeats it): clavinet replay, `S` snapshots at `0x1C05CC`: `R3
/// = 0x80000` in every audio
/// interrupt, `R2 = 0x280` = ring length `L0`): the ISR computes `n = (DM(0x2400) + R3 - I0) >> 1`
/// pairs, so the index word holds `write address - 0x80000`. With the plain address (D185..D191)
/// `n` was `0x3FF..` every interrupt, capped at 16, and the ring was replayed forever: the key
/// start request ran again every 20 interrupts and reset the voice (OQ41).
/// Checked against the image by `runner::listing_checks` (`NS4_LLE_DIR`).
pub const INDEX_BIAS: u32 = 0x8_0000;
/// VERIFIED: the address (listing `0x1C05C9`: `r1 = dm(0x92419)`,
/// `the_smp_image_holds_the_fifo_index_bias_and_cap`). EMPIRICAL: `r0 = min(r0, r1)` and the value
/// 16 seen in the replay (to upgrade: a run test). The
/// SMP audio ISR takes at most `DM(0x92419)` pairs per interrupt. The SY1SY2 word `0x92180` is not
/// the cap of the SMP image (the model read it there, D185).
/// Checked against the image by `runner::listing_checks` (`NS4_LLE_DIR`).
pub const FIFO_CAP: u32 = 0x9_2419;
/// Loader entry of the SMP image after the boot code.
pub const ENTRY: u32 = 0x1C_11E0;
/// Start-up status register the image polls (IOP space, written as plain memory).
pub const STATUS_ADDR: u32 = 0x5201;
pub const STATUS_VALUE: u32 = 0x40;
/// Pointer word the interrupt toggles between the two ring halves. VERIFIED: the flat SRAM of
/// `dsp_image_4_SMP.bin` holds this address at byte `0x38150E`
/// (`tools/verify_nord_sharc_pt2.py`: `live_smp_ring`).
pub const RING_POINTER: u32 = 0xB_2028;
/// The two ring halves (20 words = 2 frames of a 10 word TDM frame each). VERIFIED for
/// `RING_HALVES[0]`: the same image holds it at byte `0x3814F8`
/// (`tools/verify_nord_sharc_pt2.py`: `live_smp_ring`). ASSUMED: `[1]` is one unit after it.
pub const RING_HALVES: [u32; 2] = [0xB_2000, 0xB_2014];
/// Words of one ring half: the whole unit the SMP transmits per interrupt. VERIFIED: the same
/// image holds this count at byte `0x3814FE` (`tools/verify_nord_sharc_pt2.py`: `live_smp_ring`).
pub const UNIT_WORDS: u32 = 20;
/// Words per TDM frame and frames per interrupt.
pub const TDM_WORDS: u32 = 10;
/// EMPIRICAL (run, Astoria Grand 3,000 key ticks, tap of both slots and both halves: the second
/// slot of the half (`+10`) and the other half read 0.0 in every interrupt, 0 of 5,968 words nonzero;
/// D200): an interrupt writes one frame, at `+0` of the half the pointer holds. The tap kept two
/// frames per interrupt until D200, so every other tap frame was a zero and the apparent pitch was
/// half the real one.
pub const FRAMES_PER_ISR: u32 = 1;

/// ASSUMED (the interrupt writes through the pointer it holds on entry and toggles at its end,
/// listing `0x1C0771`, `0x1C0786`): the ring half the next interrupt will write.
pub fn ring_half(core: &mut Core) -> u32 {
    let p = core.dm_read(RING_POINTER).unwrap_or(0);
    if RING_HALVES.contains(&p) {
        p
    } else {
        RING_HALVES[0]
    }
}

/// The other ring half than `half`.
pub fn other_half(half: u32) -> u32 {
    if half == RING_HALVES[0] {
        RING_HALVES[1]
    } else {
        RING_HALVES[0]
    }
}

/// The stereo frames `[left, right]` (float bits) an interrupt wrote into ring half `base`.
pub fn ring_frames(core: &mut Core, base: u32) -> impl Iterator<Item = [u32; 2]> + '_ {
    (0..FRAMES_PER_ISR).map(move |f| {
        let at = base + f * TDM_WORDS;
        [
            core.dm_read(at).unwrap_or(0),
            core.dm_read(at + 1).unwrap_or(0),
        ]
    })
}

/// All [`UNIT_WORDS`] words of ring half `base` as word pairs, in wire order.
pub fn ring_unit(core: &mut Core, base: u32) -> impl Iterator<Item = [u32; 2]> + '_ {
    (0..UNIT_WORDS / 2).map(move |k| {
        let mut word = |o| core.dm_read(base + 2 * k + o).unwrap_or(0);
        [word(0), word(1)]
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn core() -> Core {
        Core::new(&vec![0u8; 0x24_0000])
    }

    #[test]
    fn ring_unit_reads_the_whole_half_in_pairs() {
        let mut c = core();
        for k in 0..UNIT_WORDS {
            c.dm_write(RING_HALVES[1] + k, 100 + k).unwrap();
        }
        let u: Vec<[u32; 2]> = ring_unit(&mut c, RING_HALVES[1]).collect();
        assert_eq!(u.len(), 10);
        assert_eq!((u[0], u[9]), ([100, 101], [118, 119]));
    }

    #[test]
    fn ring_frames_read_left_right_of_the_written_frame() {
        let mut c = core();
        c.dm_write(0xB_2000, 1).unwrap();
        c.dm_write(0xB_2001, 2).unwrap();
        c.dm_write(0xB_200A, 3).unwrap();
        c.dm_write(0xB_200B, 4).unwrap();
        // one frame per interrupt: the second TDM slot (`+10`) is not tapped (D200)
        assert_eq!(
            ring_frames(&mut c, RING_HALVES[0]).collect::<Vec<_>>(),
            vec![[1, 2]]
        );
        assert_eq!(
            ring_frames(&mut c, RING_HALVES[1]).collect::<Vec<_>>(),
            vec![[0, 0]]
        );
    }

    #[test]
    fn ring_half_follows_the_pointer_and_defaults_to_the_first() {
        let mut c = core();
        assert_eq!(ring_half(&mut c), RING_HALVES[0], "pointer not set yet");
        c.dm_write(RING_POINTER, RING_HALVES[1]).unwrap();
        assert_eq!(ring_half(&mut c), RING_HALVES[1]);
        c.dm_write(RING_POINTER, 0x1234).unwrap();
        assert_eq!(
            ring_half(&mut c),
            RING_HALVES[0],
            "garbage pointer is ignored"
        );
    }

    #[test]
    fn other_half_swaps_the_two_halves() {
        assert_eq!(other_half(RING_HALVES[0]), RING_HALVES[1]);
        assert_eq!(other_half(RING_HALVES[1]), RING_HALVES[0]);
    }

    #[test]
    fn constants_match_the_smp_scenarios() {
        assert_eq!((FIFO_BASE, ENTRY), (0x92196, 0x1C11E0));
        assert_eq!((STATUS_ADDR, STATUS_VALUE), (0x5201, 0x40));
    }
}

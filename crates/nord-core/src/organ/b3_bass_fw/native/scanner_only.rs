//! The vibrato / chorus scanner of the B3 processor alone: the LFO rows of the generator
//! (`0x121BBE` section 4) and, per frame, the lattice line and the weighted taps, biquads and
//! crossfade of processor `0x121E2B` ([`super::proc_lat::lattice_b`], [`super::proc_out::out_a`]).
//! The frame input replaces the ring dot product ([`super::b3_head::head`]); the rest of the
//! processor, linear and time invariant for the drawbar sum, is left out.
//!
//! VERIFIED: fed with the inputs of the full processor this gives its section outputs bit for bit
//! (`tests::the_section_alone_equals_the_processor`, exact arithmetic, needs the OS update file).

use super::super::Machine;
use super::lane::{Exact, Fast, Lane};
use super::ops::R;
use super::proc_dot::Ptr;
use super::{call_setup, proc_lat, proc_out, tail};

/// Index pointers of the processor's words, read once ([`call_setup`]).
#[derive(Debug, Clone, Copy)]
#[cfg_attr(test, derive(Default))]
pub(in crate::organ) struct ScanPtr(Ptr);

/// One frame: `v` is the input in the register form of the lane.
fn frame<L: Lane>(m: &mut Machine, r: &mut R, p: &Ptr, v: u64) -> u32 {
    r[0] = v;
    r[16] = v;
    proc_lat::lattice_b::<L>(m, r, p);
    proc_out::out_a::<L>(m, r, p);
    L::word(r[0])
}

impl Machine {
    /// Setup of a machine that runs only the scanner (`None`: not the decoded rows the sections
    /// were written from).
    pub(in crate::organ) fn scan_setup(&mut self) -> Option<ScanPtr> {
        (self.native_on && self.native_b3_fit).then(|| ScanPtr(call_setup(self)))
    }

    /// The LFO rows of one processor call (two frames).
    pub(in crate::organ) fn scan_lfo(&mut self) {
        let mut r: R = [0; 32];
        tail::mix(self, &mut r);
    }

    /// One frame of the scanner: `x` in place of the processor's drawbar sum.
    pub(in crate::organ) fn scan_frame(&mut self, p: ScanPtr, x: f32) -> f32 {
        let mut r: R = [0; 32];
        let word = if self.native_fast {
            frame::<Fast>(self, &mut r, &p.0, Fast::constant(x.to_bits()))
        } else {
            frame::<Exact>(self, &mut r, &p.0, Exact::constant(x.to_bits()))
        };
        f32::from_bits(word)
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::{real_image, BassImage, B3_INSTALL_DELTA};
    use super::super::lane::Lane;
    use super::super::{b3_head, b3_mid, b3_proc, gen, proc_lat::BASS_DELAY};
    use super::*;

    fn machine(image: &BassImage, chord: bool) -> Machine {
        let mut m = Machine::new();
        m.load_image(&image.csv);
        m.load_image(B3_INSTALL_DELTA);
        if chord {
            crate::organ::b3_fw_chord_words::load_chord(&mut m, &image.keys);
        }
        m.set_programs(Some(&image.gen), &image.b3);
        assert!(m.enable_native());
        m
    }

    /// One full processor call that records the word entering and leaving the scanner section of
    /// each frame.
    fn probed(m: &mut Machine, seen: &mut Vec<(u64, u32)>) {
        gen(m);
        let p = call_setup(m);
        let i7 = m.rd(p.i11.wrapping_sub(14));
        let mut r: R = [0; 32];
        r[15] = 0xFFFF_FFE1 << 8;
        r[31] = r[15];
        for _ in 0..2 {
            b3_head::head::<Exact>(m, &mut r, &p);
            // the 40 bit value of the register, not its 32 bit word
            let x = r[0];
            proc_lat::lattice_b::<Exact>(m, &mut r, &p);
            proc_out::out_a::<Exact>(m, &mut r, &p);
            seen.push((x, Exact::word(r[0])));
            proc_lat::delay::<Exact>(m, &mut r, &p, &BASS_DELAY);
            proc_lat::lattice_a::<Exact>(m, &mut r, &p, &BASS_DELAY);
            b3_mid::mid::<Exact>(m, &mut r, &p, i7);
            proc_lat::delay::<Exact>(m, &mut r, &p, &b3_proc::B3_DELAY);
            proc_lat::lattice_a::<Exact>(m, &mut r, &p, &b3_proc::B3_DELAY);
            b3_head::mix::<Exact>(m, &mut r, &p, i7);
            proc_out::out_b::<Exact>(m, &mut r, &p);
        }
        m.l[6] = 0;
    }

    #[test]
    fn the_section_alone_equals_the_processor() {
        let Some(image) = real_image() else { return };
        for kind in [None, Some(0), Some(1), Some(4), Some(5)] {
            let (mut full, mut alone) = (machine(&image, true), machine(&image, false));
            for m in [&mut full, &mut alone] {
                crate::organ::b3_scanner::write_words(m, &image.scanner, kind);
            }
            // the key-down gain `G` scales the section's output; the model leaves it at 0
            alone.wr(0xB_44C9, full.rd(0xB_44C9));
            let ptr = alone.scan_setup().expect("the decoded rows");
            let mut loud = 0;
            for call in 0..1_500 {
                let mut seen = Vec::new();
                probed(&mut full, &mut seen);
                alone.wr(0xB_44C9, full.rd(0xB_44C9));
                alone.scan_lfo();
                for (x, y) in seen {
                    let mut r: R = [0; 32];
                    let got = frame::<Exact>(&mut alone, &mut r, &ptr.0, x);
                    assert_eq!(got, y, "type {kind:?}, call {call}");
                    loud += usize::from(f32::from_bits(y).abs() > 1e-6);
                }
            }
            assert!(loud > 1_000, "type {kind:?}: the chord sounds");
        }
    }

    #[test]
    fn a_machine_without_the_decoded_rows_has_no_scanner() {
        assert!(Machine::new().scan_setup().is_none());
    }
}

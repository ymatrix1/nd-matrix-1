//! ADSP-214xx IIR accelerator (`DM(0x5200..=0x521C)`), the one the sample DSP (SMP image,
//! ADSP-2148x) runs its piano filters on (`docs/research/smp-iir-accelerator.md`).
//!
//! Source for the hardware facts: the "ADSP-214xx SHARC Processor Hardware Reference" (HRM),
//! rev. 0.3, sections "IIR Accelerator TCB" (p. 2-17), "IIR Accelerator" (p. 6-55..6-72),
//! "IIR Accelerator Registers" (p. A-87..A-93) and the register list (p. A-293).
//!
//! | Fact | Tag |
//! |---|---|
//! | Register addresses, `IIRCTL1` bits (`EN` 0, `NCH` 5..1, `DMAEN` 8, `SS` 10), `IIRCTL2` (`NBIQUADS` 3..0, `WINDOW` 23..14), `IIRDMASTAT` bits 5/6 sticky and cleared by a read | EMPIRICAL (HRM; `done_bits_are_sticky_until_read_and_a_level_dmaen_does_not_rerun`) |
//! | TCB order, lowest address first: `CPIIR, CCIIR, CMIIR, CIIIR, OBIIR, OCIIR, OMIIR, OIIIR, IBIIR, ICIIR, IMIIR, IIIIR, IIRCTL2`; the chain pointer names the highest word | EMPIRICAL (HRM table 2-19; the SMP data image ring of 8 descriptors reads consistently this way only; `two_channels_follow_their_own_difference_equations`) |
//! | TCB shape: `TCB_WORDS` words; `Tcb::next` reads the chain pointer, which names the highest word of the next block; the `Tcb::coef_index` word steps `MAX_BIQUADS * SECTION_WORDS` per channel; the `Tcb::biquads` word holds `MAX_BIQUADS - 1` | VERIFIED (v1.66 SMP core 1 data, the ring of 8 descriptors from `DM(0xB2313)`: `tools/verify_sharc_w18_provenance.py`). The other ten names and their order are not checked |
//! | Section memory order `b0, b1, -a1, b2, -a2, dk2, dk1`, transposed direct form II, coefficients and states loaded once per enable, index write back after a window | EMPIRICAL (HRM; `coefficients_are_read_once_per_enable_and_states_stay_local`, `indices_are_written_back_and_wrap_in_their_buffer`) |
//! | `y = b0 x + dk1`, `dk1 = b1 x + a1 y + dk2`, `dk2 = b2 x + a2 y`, each operation rounded to 32 bit float, subnormals flushed | ASSUMED (operation order inside the MAC is not documented) |
//! | The coefficient load takes `(NBIQUADS + 1) * 7` words and ignores `CCIIR` (the SMP descriptors hold 0x2A = 42 with 12 biquads = 84 words) | EMPIRICAL (inferred from the firmware's rows, not from silicon: modes 0x16..0x18 use 8 to 10 sections and only make a usable response with all of them; `smp_iir_compare.py --load-length`, research note s7). Why `CCIIR` holds half is not known |
//! | `IIR_SS` writes the states back into the `dk2, dk1` words of the coefficient buffer when the run it was set for ends, so a reload keeps them | ASSUMED (HRM: "Saving Updated Dk State in Internal Memory"; the SMP interrupt waits for it before it reloads) |
//! | A run completes inside the register write (no cycle model) | ASSUMED |
//!
//! To upgrade (rows and registers tagged EMPIRICAL): a test against a committed ADI register
//! file (CCES XML) and, for the layout, a run on the SMP image compared with a capture.
//!
//! Opt-in in the core (`Core::enable_iir_accel`) and the library (`NS4_LLE_IIR_ACCEL=1`);
//! `lle_engine_run` turns it on unless `NS4_LLE_IIR_ACCEL=0` (D1768).

use super::Bus;

/// `IIRCTL1`. VERIFIED (the address the SMP code programs,
/// `the_smp_image_programs_the_iir_accelerator_at_the_modelled_registers`, `NS4_LLE_DIR`). EMPIRICAL (the name and bits, HRM p. A-293).
pub const CTL1: u32 = 0x5200;
/// EMPIRICAL (to upgrade as in the module note; HRM p. A-293; the SMP code writes or polls
/// it, `smp-iir-accelerator.md` s3): `IIRDMASTAT`.
pub const DMASTAT: u32 = 0x5201;
/// EMPIRICAL (to upgrade as in the module note; HRM p. A-293): `IIRMACSTAT` (reads 0,
/// exceptions are not modelled).
pub const MACSTAT: u32 = 0x5202;
/// `CPIIR`. VERIFIED (the address the SMP code writes its chain pointer to,
/// `the_smp_image_programs_the_iir_accelerator_at_the_modelled_registers`, `NS4_LLE_DIR`).
/// EMPIRICAL (the name, HRM p. A-293).
pub const CHNPTR: u32 = 0x521C;

const CTL1_EN: u32 = 1 << 0;
const CTL1_DMAEN: u32 = 1 << 8;
const CTL1_SS: u32 = 1 << 10;
/// `IIR_DMAWDONE` (bit 5) and `IIR_DMAACDONE` (bit 6).
const DONE_BITS: u32 = (1 << 5) | (1 << 6);
const TCB_WORDS: u32 = 13;
/// Words of one biquad in internal memory.
pub const SECTION_WORDS: u32 = 7;
const MAX_BIQUADS: u32 = 12;
/// Channels `IIRCTL1.NCH` can name.
const MAX_CHANNELS: usize = 32;
/// DMA addresses are 19 bit offsets from the internal memory base (`0x3231F` is `0xB231F`).
/// EMPIRICAL (HRM; the SMP ring words are full addresses, so they do not bound the mask).
const DMA_MASK: u32 = 0x7_FFFF;
const DMA_BASE: u32 = 0x8_0000;

/// One channel as held in the accelerator's local memory. Fixed arrays, so that a reload after a
/// disable takes no heap memory.
#[derive(Clone, Debug)]
struct Channel {
    /// `[b0, b1, a1, b2, a2]` per section; the first `sections` are used.
    coeffs: [[f32; 5]; MAX_BIQUADS as usize],
    /// `[dk2, dk1]` per section.
    states: [[f32; 2]; MAX_BIQUADS as usize],
    sections: usize,
    /// Internal memory address and modifier of the coefficient buffer (for the state save).
    coef_at: (u32, i32),
}

/// One decoded transfer control block.
#[derive(Clone, Copy)]
struct Tcb {
    base: u32,
    w: [u32; TCB_WORDS as usize],
}

impl Tcb {
    fn read(top_ptr: u32, bus: &mut dyn Bus) -> Option<Self> {
        let top = addr(top_ptr);
        let base = top.checked_sub(TCB_WORDS - 1)?;
        (top_ptr & DMA_MASK != 0).then(|| Self {
            base,
            w: std::array::from_fn(|k| bus.read32(base + k as u32)),
        })
    }
    fn next(&self) -> u32 {
        self.w[0]
    }
    fn coef_mod(&self) -> i32 {
        (self.w[2] as i16) as i32
    }
    fn coef_index(&self) -> u32 {
        addr(self.w[3])
    }
    fn biquads(&self) -> u32 {
        (self.w[12] & 0xF) + 1
    }
    fn window(&self) -> u32 {
        ((self.w[12] >> 14) & 0x3FF) + 1
    }
}

/// The IIR accelerator.
#[derive(Clone, Debug, Default)]
pub struct IirAccel {
    ctl1: u32,
    chnptr: u32,
    status: u32,
    /// Local coefficient and state memory; empty until the first run after an enable.
    channels: Vec<Channel>,
    /// Runs (rising `DMAEN` with `EN` set).
    pub runs: u32,
    /// Coefficient loads.
    pub loads: u32,
    /// Output samples written.
    pub outputs: u64,
}

impl IirAccel {
    /// Whether `a` is one of the modelled registers.
    pub fn contains(a: u32) -> bool {
        matches!(a, CTL1 | DMASTAT | MACSTAT | CHNPTR)
    }

    /// Register read; `IIRDMASTAT` clears its sticky done bits.
    pub fn read(&mut self, a: u32) -> u32 {
        match a {
            CTL1 => self.ctl1,
            DMASTAT => std::mem::take(&mut self.status),
            CHNPTR => self.chnptr,
            _ => 0,
        }
    }

    /// Register write; a rising `DMAEN` with `EN` set processes one window of every channel.
    pub fn write(&mut self, a: u32, v: u32, bus: &mut dyn Bus) {
        match a {
            CHNPTR => self.chnptr = v,
            CTL1 => {
                let was_dma = self.ctl1 & CTL1_DMAEN != 0;
                self.ctl1 = v;
                if v & CTL1_EN == 0 {
                    self.channels.clear();
                } else if v & CTL1_DMAEN != 0 && !was_dma {
                    self.run(bus);
                }
            }
            _ => {}
        }
    }

    fn channel_count(&self) -> u32 {
        ((self.ctl1 >> 1) & 0x1F) + 1
    }

    /// Walks the ring from the chain pointer, one descriptor per channel; the used slots come
    /// first.
    fn descriptors(&self, bus: &mut dyn Bus) -> [Option<Tcb>; MAX_CHANNELS] {
        let mut out = [None; MAX_CHANNELS];
        let mut at = self.chnptr;
        for slot in out.iter_mut().take(self.channel_count() as usize) {
            let Some(t) = Tcb::read(at, bus) else { break };
            if t.biquads() > MAX_BIQUADS {
                break;
            }
            at = t.next();
            *slot = Some(t);
        }
        out
    }

    fn run(&mut self, bus: &mut dyn Bus) {
        self.runs += 1;
        let tcbs = self.descriptors(bus);
        if self.channels.is_empty() {
            self.loads += 1;
            // once: a disable clears the channels and keeps the room
            self.channels.reserve(MAX_CHANNELS);
            self.channels
                .extend(tcbs.iter().flatten().map(|t| load(t, bus)));
        }
        for (t, ch) in tcbs.iter().flatten().zip(&mut self.channels) {
            self.outputs += process(t, ch, bus);
        }
        if self.ctl1 & CTL1_SS != 0 {
            for ch in &self.channels {
                save_states(ch, bus);
            }
        }
        self.status |= DONE_BITS;
    }
}

fn addr(v: u32) -> u32 {
    DMA_BASE + (v & DMA_MASK)
}

/// Word `k` of a buffer at `(index, modifier)`.
fn nth(at: (u32, i32), k: u32) -> u32 {
    (i64::from(at.0) + i64::from(k) * i64::from(at.1)) as u32
}

fn load(t: &Tcb, bus: &mut dyn Bus) -> Channel {
    let coef_at = (t.coef_index(), t.coef_mod());
    let mut word = |k| f32::from_bits(bus.read32(nth(coef_at, k)));
    let mut ch = Channel {
        coeffs: [[0.0; 5]; MAX_BIQUADS as usize],
        states: [[0.0; 2]; MAX_BIQUADS as usize],
        sections: t.biquads() as usize,
        coef_at,
    };
    for s in 0..ch.sections {
        let base = s as u32 * SECTION_WORDS;
        ch.coeffs[s] = std::array::from_fn(|i| word(base + i as u32));
        ch.states[s] = [word(base + 5), word(base + 6)];
    }
    ch
}

fn save_states(ch: &Channel, bus: &mut dyn Bus) {
    for (s, st) in ch.states[..ch.sections].iter().enumerate() {
        let base = s as u32 * SECTION_WORDS;
        bus.write32(nth(ch.coef_at, base + 5), st[0].to_bits());
        bus.write32(nth(ch.coef_at, base + 6), st[1].to_bits());
    }
}

/// Flushes a subnormal to zero, as the SHARC float units do.
fn ftz(x: f32) -> f32 {
    if x.is_subnormal() {
        0.0
    } else {
        x
    }
}

/// One sample through the cascade (transposed direct form II).
fn cascade(coeffs: &[[f32; 5]], states: &mut [[f32; 2]], mut x: f32) -> f32 {
    for ([b0, b1, a1, b2, a2], [dk2, dk1]) in coeffs.iter().zip(states) {
        let y = ftz(ftz(b0 * x) + *dk1);
        *dk1 = ftz(ftz(ftz(b1 * x) + ftz(a1 * y)) + *dk2);
        *dk2 = ftz(ftz(b2 * x) + ftz(a2 * y));
        x = y;
    }
    x
}

/// Circular buffer index `idx` advanced by `delta` inside `[base, base + len)`.
fn circ(base: u32, len: u32, idx: u32, delta: i64) -> u32 {
    if len == 0 {
        return idx;
    }
    let off = (i64::from(idx) - i64::from(base) + delta).rem_euclid(i64::from(len));
    // `len` is a register value: a nonsense count must not overflow
    base.wrapping_add(off as u32)
}

/// One window of one channel, then the index write back. Returns the samples written.
fn process(t: &Tcb, ch: &mut Channel, bus: &mut dyn Bus) -> u64 {
    let [_, _, _, _, ob, oc, om, oi, ib, ic, im, ii, _] = t.w;
    let (ob, oi, ib, ii) = (addr(ob), addr(oi), addr(ib), addr(ii));
    let (om, im) = (i64::from(om as i16), i64::from(im as i16));
    let window = t.window();
    for n in 0..i64::from(window) {
        let x = f32::from_bits(bus.read32(circ(ib, ic, ii, n * im)));
        let y = cascade(&ch.coeffs[..ch.sections], &mut ch.states[..ch.sections], x);
        bus.write32(circ(ob, oc, oi, n * om), y.to_bits());
    }
    let w = i64::from(window);
    let keep = |old: u32, new: u32| (old & !DMA_MASK) | (new & DMA_MASK);
    bus.write32(t.base + 11, keep(t.w[11], circ(ib, ic, ii, w * im)));
    bus.write32(t.base + 7, keep(t.w[7], circ(ob, oc, oi, w * om)));
    u64::from(window)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    #[derive(Default)]
    struct Mem(BTreeMap<u32, u32>);

    impl Bus for Mem {
        fn read32(&mut self, a: u32) -> u32 {
            self.0.get(&a).copied().unwrap_or(0)
        }
        fn write32(&mut self, a: u32, v: u32) {
            self.0.insert(a, v);
        }
    }

    impl Mem {
        fn f(&mut self, a: u32) -> f32 {
            f32::from_bits(self.read32(a))
        }
        fn section(&mut self, at: u32, c: [f32; 5]) {
            for (i, v) in c.into_iter().enumerate() {
                self.write32(at + i as u32, v.to_bits());
            }
        }
    }

    const TCB0: u32 = 0xB_2313;
    const COEF: [u32; 2] = [0xB_2073, 0xB_20C7];
    const IN: u32 = 0xB_2033;
    const OUT: u32 = 0xB_2053;

    /// Two channels of `biquads` sections and window 1, ringed like the SMP descriptors.
    fn ring(m: &mut Mem, biquads: u32) {
        for ch in 0..2u32 {
            let base = TCB0 + ch * TCB_WORDS;
            let next = TCB0 + ((ch + 1) % 2) * TCB_WORDS + 12;
            let words = [
                next,
                0x2A,
                1,
                COEF[ch as usize],
                OUT + ch,
                1,
                1,
                OUT + ch,
                IN + ch,
                1,
                1,
                IN + ch,
                biquads - 1,
            ];
            for (k, w) in words.into_iter().enumerate() {
                m.write32(base + k as u32, w);
            }
        }
    }

    /// Enable with two channels, then DMA on.
    const GO: u32 = CTL1_EN | (1 << 1) | CTL1_DMAEN;

    fn frame(a: &mut IirAccel, m: &mut Mem, x: [f32; 2]) -> [f32; 2] {
        m.write32(IN, x[0].to_bits());
        m.write32(IN + 1, x[1].to_bits());
        a.write(CTL1, GO & !CTL1_DMAEN, m);
        a.write(CTL1, GO, m);
        [m.f(OUT), m.f(OUT + 1)]
    }

    /// Direct form I reference of the same difference equation in f64.
    fn reference(c: &[[f32; 5]], x: &[f32]) -> Vec<f64> {
        let mut s: Vec<f64> = x.iter().map(|&v| f64::from(v)).collect();
        for [b0, b1, a1, b2, a2] in c.iter().map(|c| c.map(f64::from)) {
            let (mut x1, mut x2, mut y1, mut y2) = (0.0, 0.0, 0.0, 0.0);
            for v in &mut s {
                let y = b0 * *v + b1 * x1 + b2 * x2 + a1 * y1 + a2 * y2;
                (x2, x1, y2, y1) = (x1, *v, y1, y);
                *v = y;
            }
        }
        s
    }

    #[test]
    fn two_channels_follow_their_own_difference_equations() {
        let c = [
            [[0.5, 0.25, 0.9, 0.125, -0.2], [1.0, -1.0, 0.5, 0.0, 0.0]],
            [[0.25, 0.0, -0.5, 0.0, 0.0], [2.0, 1.0, 0.0, 0.5, 0.0]],
        ];
        let (mut m, mut a) = (Mem::default(), IirAccel::default());
        ring(&mut m, 2);
        for (ch, sections) in c.iter().enumerate() {
            for (s, k) in sections.iter().enumerate() {
                m.section(COEF[ch] + s as u32 * SECTION_WORDS, *k);
            }
        }
        a.write(CHNPTR, (TCB0 + 12) & DMA_MASK, &mut m);
        let x: Vec<f32> = (0..64).map(|n| ((n * 7 % 11) as f32 - 5.0) / 8.0).collect();
        let got: Vec<[f32; 2]> = x.iter().map(|&v| frame(&mut a, &mut m, [v, -v])).collect();
        let want = [
            reference(&c[0], &x),
            reference(&c[1], &x.iter().map(|v| -v).collect::<Vec<_>>()),
        ];
        for (n, g) in got.iter().enumerate() {
            for ch in 0..2 {
                assert!(
                    (f64::from(g[ch]) - want[ch][n]).abs() < 1e-4,
                    "n {n} ch {ch}"
                );
            }
        }
        assert_eq!((a.runs, a.loads, a.outputs), (64, 1, 128));
    }

    #[test]
    fn coefficients_are_read_once_per_enable_and_states_stay_local() {
        let (mut m, mut a) = (Mem::default(), IirAccel::default());
        ring(&mut m, 1);
        // one pole: y = x + 0.5 y1
        m.section(COEF[0], [1.0, 0.0, 0.5, 0.0, 0.0]);
        a.write(CHNPTR, TCB0 + 12, &mut m);
        assert_eq!(frame(&mut a, &mut m, [1.0, 0.0])[0], 1.0);
        m.section(COEF[0], [4.0, 0.0, 0.0, 0.0, 0.0]);
        assert_eq!(frame(&mut a, &mut m, [0.0, 0.0])[0], 0.5, "old section");
        a.write(CTL1, 0, &mut m); // disable: local memory is discarded
        assert_eq!(frame(&mut a, &mut m, [1.0, 0.0])[0], 4.0, "reloaded");
        assert_eq!(a.loads, 2);
    }

    #[test]
    fn save_state_carries_the_states_over_a_coefficient_reload() {
        let (mut m, mut a) = (Mem::default(), IirAccel::default());
        ring(&mut m, 1);
        m.section(COEF[0], [1.0, 0.0, 0.5, 0.0, 0.0]);
        a.write(CHNPTR, TCB0 + 12, &mut m);
        frame(&mut a, &mut m, [1.0, 0.0]);
        // the ARM writes a new row with zero states, then the run with SS overwrites them
        m.section(COEF[0], [1.0, 0.0, 0.25, 0.0, 0.0]);
        m.write32(COEF[0] + 6, 0);
        m.write32(IN, 0);
        a.write(CTL1, GO & !CTL1_DMAEN, &mut m);
        a.write(CTL1, GO | CTL1_SS, &mut m);
        assert_eq!(m.f(OUT), 0.5);
        assert_eq!(m.f(COEF[0] + 6), 0.25, "dk1 saved");
        a.write(CTL1, 0, &mut m);
        assert_eq!(
            frame(&mut a, &mut m, [0.0, 0.0])[0],
            0.25,
            "new pole, old state"
        );
    }

    #[test]
    fn done_bits_are_sticky_until_read_and_a_level_dmaen_does_not_rerun() {
        let (mut m, mut a) = (Mem::default(), IirAccel::default());
        ring(&mut m, 1);
        a.write(CHNPTR, TCB0 + 12, &mut m);
        assert_eq!(a.read(DMASTAT), 0);
        a.write(CTL1, GO, &mut m);
        a.write(CTL1, GO, &mut m);
        assert_eq!(a.runs, 1);
        assert_eq!(a.read(DMASTAT), DONE_BITS);
        assert_eq!(a.read(DMASTAT), 0, "cleared by the read");
        assert_eq!((a.read(CTL1), a.read(CHNPTR)), (GO, TCB0 + 12));
        assert!(IirAccel::contains(MACSTAT) && !IirAccel::contains(CHNPTR + 1));
    }

    #[test]
    fn indices_are_written_back_and_wrap_in_their_buffer() {
        let (mut m, mut a) = (Mem::default(), IirAccel::default());
        ring(&mut m, 1);
        m.section(COEF[0], [1.0, 0.0, 0.0, 0.0, 0.0]);
        // channel 0: window 3 over a 4 word ring, starting at its last word
        for (k, v) in [(8, 0x10_0000u32), (9, 4), (11, 0x10_0003)] {
            m.write32(TCB0 + k, v - if v > 0xFFFF { 0x5_0000 } else { 0 });
        }
        for (k, v) in [(4, 0xB_3000), (5, 4), (7, 0xB_3000)] {
            m.write32(TCB0 + k, v);
        }
        m.write32(TCB0 + 12, 2 << 14);
        for (k, v) in [10.0f32, 11.0, 12.0, 13.0].into_iter().enumerate() {
            m.write32(addr(0xB_0000 + k as u32), v.to_bits());
        }
        a.write(CHNPTR, TCB0 + 12, &mut m);
        a.write(CTL1, CTL1_EN | CTL1_DMAEN, &mut m);
        assert_eq!(
            [m.f(0xB_3000), m.f(0xB_3001), m.f(0xB_3002)],
            [13.0, 10.0, 11.0]
        );
        assert_eq!(addr(m.read32(TCB0 + 11)), 0xB_0002);
        assert_eq!(addr(m.read32(TCB0 + 7)), 0xB_3003);
    }

    #[test]
    fn a_nonsense_buffer_count_does_not_overflow() {
        assert_eq!(circ(10, u32::MAX, 9, 0), 8);
    }

    #[test]
    fn a_null_or_oversized_descriptor_moves_nothing() {
        let (mut m, mut a) = (Mem::default(), IirAccel::default());
        a.write(CTL1, GO, &mut m);
        assert_eq!((a.runs, a.outputs), (1, 0));
        a.write(CTL1, 0, &mut m);
        ring(&mut m, 13);
        a.write(CHNPTR, TCB0 + 12, &mut m);
        a.write(CTL1, GO, &mut m);
        assert_eq!(a.outputs, 0);
    }
}

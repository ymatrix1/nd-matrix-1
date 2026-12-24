//! A walk over the architectural state of a [`Core`], for run digests: what
//! [`Core::state_mismatch`] compares between two cores, plus the memory, as a stream of words.
use super::Core;
use std::hash::{Hash, Hasher};

/// Forwards everything `#[derive(Hash)]` writes to the caller's word mixer.
struct Words<'a>(&'a mut dyn FnMut(u64));

impl Hasher for Words<'_> {
    fn finish(&self) -> u64 {
        0
    }

    fn write(&mut self, bytes: &[u8]) {
        for chunk in bytes.chunks(8) {
            let mut w = [0u8; 8];
            w[..chunk.len()].copy_from_slice(chunk);
            (self.0)(u64::from_le_bytes(w));
        }
    }
}

impl Core {
    /// Feeds the architectural state to `mix`, in a fixed order: registers, effective 40-bit float
    /// extensions, both multiplier result files, condition flags (with the bit FIFOs), mode,
    /// mask and status registers, STKY, the inactive register banks, the call, loop and status
    /// stacks, the pending delayed branch, the interrupt controller, the core timer, then the IOP
    /// window, SRAM, the SDRAM window (the ADSP-2157x L2 RAM, [`super::sdram`]), the ISA word
    /// image and the sparse device store.
    ///
    /// Not fed: configuration (`lenient`, `sharc_plus`, scripted reads), diagnostic counters and
    /// logs, caches and engines, the state inside the peripheral models, and the raw float
    /// extension bytes whose tag is stale. A memory word that holds zero and one never written
    /// feed the same words.
    pub fn hash_state(&self, mix: &mut dyn FnMut(u64)) {
        let mut h = Words(mix);
        (self.pc, self.steps).hash(&mut h);
        (self.r, self.s, self.i, self.m, self.l, self.b).hash(&mut h);
        for (r, fx) in [(&self.r, &self.fx), (&self.s, &self.fx_y)] {
            let ext: [u8; 16] =
                std::array::from_fn(|n| if fx.tag[n] == r[n] { fx.lo[n] } else { 0 });
            ext.hash(&mut h);
        }
        (self.mr, self.mr_y).hash(&mut h);
        for f in [self.flags, self.flags_y] {
            [f.az, f.an, f.av, f.ac, f.ai, f.as_, f.tf, f.sz, f.sv, f.ss].hash(&mut h);
            format!("{:?}", f.fifo).hash(&mut h);
        }
        (self.mode1, self.mode2, self.ustat, self.imask, self.mmask).hash(&mut h);
        let s = &self.sys;
        (s.astat_extra, s.stky, &s.status, s.pc_overflow).hash(&mut h);
        (s.flags_reg, s.flag_pins, s.px, self.cb_wrap.get()).hash(&mut h);
        let b = &self.banks;
        (b.r, b.s, b.i, b.m, b.l, b.b).hash(&mut h);
        (&self.call_stack, &self.loops, self.pending).hash(&mut h);
        let q = &self.irq;
        (q.irptl, q.lirptl, q.idle, q.ivt_base).hash(&mut h);
        (q.window_lo, q.window_len, q.stall, q.taken).hash(&mut h);
        (q.wake_at, q.hold_until, q.entry_stall, &q.scheduled).hash(&mut h);
        for v in &q.serviced {
            (v.vector, v.status_pushed).hash(&mut h);
        }
        q.serviced.len().hash(&mut h);
        let t = &self.timer;
        (t.tcount, t.tperiod, t.running).hash(&mut h);
        (t.base_cycle, t.base_count, t.seen).hash(&mut h);

        let mix = h.0;
        for &w in self.iop.iter() {
            mix(u64::from(w));
        }
        let (words, tail) = self.sram.as_chunks::<8>();
        for &w in words {
            mix(u64::from_le_bytes(w));
        }
        tail.iter().for_each(|&x| mix(u64::from(x)));
        for (k, &w) in self.sdram.mem.iter().enumerate() {
            if w != 0 {
                mix((k as u64) << 32 | u64::from(w));
            }
        }
        mix(self.isa_code.len() as u64);
        self.isa_code.iter().for_each(|&w| mix(u64::from(w)));
        let mut device: Vec<(u32, u32)> = self
            .device
            .iter()
            .filter(|(_, &v)| v != 0)
            .map(|(&a, &v)| (a, v))
            .collect();
        device.sort_unstable();
        for (a, v) in device {
            mix(u64::from(a) << 32 | u64::from(v));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::types::{LoopFrame, Pending};
    use super::*;

    fn words(c: &Core) -> Vec<u64> {
        let mut v = Vec::new();
        c.hash_state(&mut |w| v.push(w));
        v
    }

    type Poke = fn(&mut Core);

    /// Every piece of state the walk documents changes the stream.
    #[test]
    fn every_listed_piece_of_state_is_fed() {
        let base = words(&Core::new(&[]));
        let cases: [(&str, Poke); 18] = [
            ("flags", |c| c.flags.az = true),
            ("flags_y", |c| c.flags_y.tf = true),
            ("mr", |c| c.mr[1] = 1),
            ("mr_y", |c| c.mr_y[0] = -1),
            ("stky", |c| c.sys.stky[0] = 1),
            ("astat", |c| c.sys.astat_extra[1] = 1),
            ("ustat", |c| c.ustat[2] = 1),
            ("bank", |c| c.banks.r[5] = 1),
            ("fx", |c| c.fx.lo[3] = 1),
            ("call stack", |c| c.call_stack.push(0)),
            ("loops", |c| c.loops.push(LoopFrame::default())),
            ("status stack", |c| c.sys.status.push([0; 3])),
            ("pending", |c| {
                c.pending = Some(Pending {
                    slots: 3,
                    target: 0,
                    call: false,
                })
            }),
            ("irptl", |c| c.irq.irptl = 1),
            ("sdram", |c| {
                c.dm_write(super::super::sdram::BASE, 7).unwrap()
            }),
            ("iop", |c| c.dm_write(0x3_E018, 7).unwrap()),
            ("sram", |c| c.dm_write(0x9_0000, 7).unwrap()),
            ("device", |c| c.dm_write(0x3108_D004, 7).unwrap()),
        ];
        for (name, poke) in cases {
            let mut c = Core::new(&[]);
            poke(&mut c);
            assert_ne!(words(&c), base, "{name}");
        }
    }

    #[test]
    fn a_written_zero_and_an_unwritten_word_feed_the_same_words() {
        let mut c = Core::new(&[]);
        c.dm_write(super::super::sdram::BASE, 0).unwrap();
        c.dm_write(0x3108_D004, 0).unwrap();
        assert_eq!(words(&c), words(&Core::new(&[])));
    }
}

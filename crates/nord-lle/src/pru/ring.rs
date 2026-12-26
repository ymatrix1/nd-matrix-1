//! The PRU's address space: its data RAM, the delay ring in ARM SDRAM and the interrupt
//! controller word the program waits on.

use super::core::Memory;
use super::{DRAM_BYTES, EVENT, FRAME_BYTES, INTC, RING_BYTES};

/// The PRU's address space: its data RAM, the delay ring and the interrupt controller word.
pub(super) struct Ring {
    pub dram: Vec<u8>,
    pub ring: Vec<u8>,
    pub base: u32,
    /// Start of the two output buffers, and the one the program stored to last.
    pub out: u32,
    pub filled: u32,
}

impl Ring {
    pub fn new() -> Self {
        Self {
            dram: vec![0; DRAM_BYTES],
            ring: vec![0; RING_BYTES],
            base: 0,
            out: 0,
            filled: 0,
        }
    }

    fn slot(&mut self, address: u32) -> Option<&mut u8> {
        if (address as usize) < self.dram.len() {
            return self.dram.get_mut(address as usize);
        }
        let at = address.checked_sub(self.base)? as usize;
        self.ring.get_mut(at)
    }
}

impl Memory for Ring {
    fn load(&mut self, address: u32) -> Option<u8> {
        if address == INTC + 0x900 {
            return Some(EVENT as u8);
        }
        if (INTC..INTC + 0x1000).contains(&address) {
            return Some(0);
        }
        self.slot(address).map(|b| *b)
    }

    fn store(&mut self, address: u32, byte: u8) -> bool {
        if (INTC..INTC + 0x1000).contains(&address) {
            return true;
        }
        let frames = address.wrapping_sub(self.out);
        if frames < 2 * FRAME_BYTES as u32 {
            self.filled = frames / FRAME_BYTES as u32;
        }
        match self.slot(address) {
            Some(b) => {
                *b = byte;
                true
            }
            None => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_ram_the_ring_and_the_event_word_are_mapped_and_nothing_else() {
        let mut m = Ring::new();
        m.base = 0xC1C0_0000;
        m.out = 0xD0;
        assert!(m.store(0x10, 7) && m.store(m.base + 5, 9));
        assert_eq!((m.load(0x10), m.load(m.base + 5)), (Some(7), Some(9)));
        assert_eq!(m.load(INTC + 0x900), Some(EVENT as u8));
        assert_eq!(m.load(m.base + RING_BYTES as u32), None);
        assert!(!m.store(0x7000_0000, 1));
    }

    #[test]
    fn a_store_into_the_second_output_buffer_is_noted() {
        let mut m = Ring::new();
        m.out = 0xD0;
        m.store(0xD0 + FRAME_BYTES as u32 + 3, 1);
        assert_eq!(m.filled, 1);
        m.store(0xD0, 1);
        assert_eq!(m.filled, 0);
    }
}

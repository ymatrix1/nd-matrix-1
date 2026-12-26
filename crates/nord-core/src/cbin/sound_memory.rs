//! How much of the instrument's piano and sample memory a set of sounds takes
//! (`docs/specs/library-manager.md` section 7).

use super::sound_folder::SoundKind;

/// Piano memory in bytes.
/// ASSUMED: the advertised "2 GB" counts binary gigabytes and a piano takes its file size. The
/// v1.66 Factory Restore holds 38 `.npno` of 2,107,223,472 bytes, which is over `2e9` and under
/// `2^31`, so decimal gigabytes could not hold the factory set. Nord Sound Manager's own count
/// (its block size is unknown) would confirm it.
pub const PIANO_MEMORY_BYTES: u64 = 2 << 30;

/// Sample memory in bytes.
/// ASSUMED: "1 GB" counts binary gigabytes, as [`PIANO_MEMORY_BYTES`]: the same archive holds
/// 195 `.nsmp4` of 1,035,508,992 bytes, over `1e9` and under `2^30`.
pub const SAMPLE_MEMORY_BYTES: u64 = 1 << 30;

/// One memory: what it holds now and what a save would add.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemoryMeter {
    pub kind: SoundKind,
    /// Bytes the base backup holds.
    pub used: u64,
    /// Bytes waiting to be added.
    pub added: u64,
}

impl MemoryMeter {
    pub fn new(kind: SoundKind) -> Self {
        Self {
            kind,
            used: 0,
            added: 0,
        }
    }

    pub fn capacity(&self) -> u64 {
        match self.kind {
            SoundKind::Piano => PIANO_MEMORY_BYTES,
            SoundKind::Sample => SAMPLE_MEMORY_BYTES,
        }
    }

    pub fn total(&self) -> u64 {
        self.used.saturating_add(self.added)
    }

    /// Bytes still free (`0` when over).
    pub fn free(&self) -> u64 {
        self.capacity().saturating_sub(self.total())
    }

    /// Bytes past the capacity (`0` when it fits).
    pub fn over(&self) -> u64 {
        self.total().saturating_sub(self.capacity())
    }

    /// Filled share; above `1.0` when over.
    pub fn fraction(&self) -> f32 {
        (self.total() as f64 / self.capacity() as f64) as f32
    }
}

/// Both sound memories.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SoundMemory {
    pub piano: MemoryMeter,
    pub sample: MemoryMeter,
}

impl Default for SoundMemory {
    fn default() -> Self {
        Self {
            piano: MemoryMeter::new(SoundKind::Piano),
            sample: MemoryMeter::new(SoundKind::Sample),
        }
    }
}

impl SoundMemory {
    pub fn meter_mut(&mut self, kind: SoundKind) -> &mut MemoryMeter {
        match kind {
            SoundKind::Piano => &mut self.piano,
            SoundKind::Sample => &mut self.sample,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meters_report_free_and_over_against_their_own_capacity() {
        let mut m = SoundMemory::default();
        m.meter_mut(SoundKind::Piano).used = 2_107_223_472;
        m.meter_mut(SoundKind::Sample).used = 1_035_508_992;
        // The factory set fits.
        assert_eq!((m.piano.over(), m.sample.over()), (0, 0));
        assert_eq!(m.piano.free(), 40_260_176);
        assert_eq!(m.sample.free(), 38_232_832);
        m.meter_mut(SoundKind::Sample).added = 40_000_000;
        assert_eq!((m.sample.free(), m.sample.over()), (0, 1_767_168));
        assert!(m.sample.fraction() > 1.0 && m.piano.fraction() < 1.0);
    }
}

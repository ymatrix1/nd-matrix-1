//! The SMP chip's flash in the engine: the bound `.npno` files and the page refill (`ns4-pnoc`,
//! `ns4-s2pn`).

use crate::arm::ArmHost;
use crate::engine::{LleEngine, SMP_COMM};
use crate::smp_refill::{bind_flash, SmpRefill};
use nord_arm::machine::library::{dir_index, DIR_SLOTS};
use nord_sharc::core::Core;
use nord_sharc::runner::live_flash;

fn size_check(npno: &[u8]) -> Result<(), String> {
    if npno.len() as u64 > live_flash::MAX_BYTES {
        return Err(format!(
            "npno of {} bytes exceeds {}",
            npno.len(),
            live_flash::MAX_BYTES
        ));
    }
    Ok(())
}

impl<A: ArmHost> LleEngine<A> {
    /// Binds a user `.npno` to the SMP chip: its core gets the flash image and the descriptor
    /// watcher runs on every SMP message (`ns4-pnoc`).
    pub fn bind_smp(&mut self, npno: Vec<u8>) -> Result<(), String> {
        size_check(&npno)?;
        let node = self
            .router
            .owner(SMP_COMM, 0)
            .ok_or("no SMP node to bind a .npno to")?;
        let watcher = SmpRefill::new(&npno)?;
        bind_flash(self.smp_core(node)?, npno);
        self.refill = Some((node, watcher));
        Ok(())
    }

    /// Adds the file of the next piano the ARM loads (layer B after layer A) to the flash, at the
    /// directory index its load slot gives it. Needs [`LleEngine::bind_smp`] first.
    pub fn bind_smp_also(&mut self, npno: Vec<u8>) -> Result<(), String> {
        size_check(&npno)?;
        let (node, watcher) = self.refill.as_mut().ok_or("bind the first .npno first")?;
        let (node, slot) = (*node, watcher.files());
        if slot >= DIR_SLOTS {
            return Err(format!("more than {DIR_SLOTS} .npno files"));
        }
        watcher.add_file(&npno, u32::from(dir_index(slot)))?;
        let core = self.smp_core(node)?;
        let flash = core.epchain().and_then(|e| e.flash.as_mut());
        flash.ok_or("the SMP core lost its flash")?.add(npno);
        Ok(())
    }

    fn smp_core(&mut self, node: usize) -> Result<&mut Core, String> {
        let node = &mut self.bus.nodes_mut()[node];
        node.core_mut()
            .ok_or_else(|| "the SMP node has no core".into())
    }

    /// The SMP descriptor watcher, when a `.npno` is bound.
    pub fn smp_refill(&self) -> Option<&SmpRefill> {
        self.refill.as_ref().map(|(_, r)| r)
    }

    /// The refill step of one routed message: a new descriptor places its file.
    pub(crate) fn refill_on(
        &mut self,
        node: usize,
        comm: u8,
        word: u32,
        value: u32,
    ) -> Result<(), String> {
        let hit = match &mut self.refill {
            Some((n, r)) if *n == node && comm == SMP_COMM => {
                r.observe(word, value).map(|i| (r.file_of(i), i))
            }
            _ => None,
        };
        let Some((file, rec11)) = hit else {
            return Ok(());
        };
        // a descriptor is firmware data: a bad one is counted and skipped, not fatal, and is not
        // recorded as placed (it is offered again if the firmware repeats it)
        if live_flash::place_file(self.smp_core(node)?, file, rec11).is_err() {
            self.stats.bad_descriptors += 1;
        } else if let Some((_, r)) = &mut self.refill {
            r.confirm_placed(rec11);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_file_needs_the_first() {
        let mut e = LleEngine::new(
            crate::arm::FakeArm::default(),
            vec![],
            vec![],
            crate::engine::Precision::Exact,
        )
        .unwrap();
        assert!(e.bind_smp_also(vec![]).unwrap_err().contains("first"));
        assert!(e.bind_smp(vec![]).unwrap_err().contains("no SMP node"));
    }
}

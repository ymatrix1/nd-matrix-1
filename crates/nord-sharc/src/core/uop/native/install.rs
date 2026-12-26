//! Compiling the blocks of an armed engine to native code.
//!
//! OWNER: W4-NSVC. [`Core::uop_native_install`] runs after `enable_uop` (and again after
//! `uop_maintain` for the blocks it added): every live, reachable block that has no native slot
//! is emitted
//! (call-threaded plus the inline families `UopConfig::families` turns on), the module is
//! finalized once, and each function is entered into the `NativeTable` with the identity of its
//! block. A block the emitter refuses, or that finds the table full, keeps `native == NONE` and
//! runs in Tier 1: the engine is exact whatever the install did. The wiring into
//! `Core::enable_uop` is [`Core::enable_uop_native`] (one call, `drive/` is owned by another
//! package); `lean_pass_uop` and the pass scheduler arm through `arm_for`, which needs the same
//! one-line call to reach it.
//!
//! The decode of the instruction behind each `UF_FIN` uop (next pc, loop kind) is read here, once,
//! with `decode_at`, the call the dispatch loop makes on every execution: code that changes drops
//! the block (`code_hash`), so the two constants cannot go stale.
use super::block::BlockDesc;
use super::cache::{BlockInfo, Counters, NativeStats, NativeTable, UopMode};
use super::emit::EmitCfg;
use super::jit::{Defined, NativeModule};
use crate::core::uop::config::{UopBuildReport, UopConfig, UopError};
use crate::core::uop::hot::UopHot;
use crate::core::uop::lower::decode::decode_at;
use crate::core::uop::types::{NONE, UF_FIN};
use crate::core::Core;
use crate::visa::Kind;

/// What one install did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NativeReport {
    /// Live blocks without a native slot when the install started.
    pub candidates: u32,
    /// Blocks now running native code.
    pub installed: u32,
    /// Blocks the emitter refused (they stay in Tier 1).
    pub refused: u32,
    /// Blocks that found the table full.
    pub table_full: u32,
    /// Uops of the installed blocks emitted inline, and those emitted as calls.
    pub inline_uops: u32,
    pub call_uops: u32,
    /// The first reason a block was refused (an emitter or Cranelift error), for diagnostics.
    pub first_error: Option<String>,
}

impl Core {
    /// [`Core::enable_uop`] followed by [`Core::uop_native_install`]. `cfg.native` must be set.
    pub fn enable_uop_native(
        &mut self,
        cfg: UopConfig,
        ranges: &[(u32, u32)],
    ) -> Result<(UopBuildReport, NativeReport), UopError> {
        let r = self.enable_uop(cfg, ranges)?;
        Ok((r, self.uop_native_install()))
    }

    /// Emits native code for every block of the engine that has none. A no-op while the engine
    /// is off or `UopConfig::native` is not set.
    ///
    /// Allocates, frees and runs Cranelift: call it only from the thread that arms the engine,
    /// never from a real-time pass thread (`uop_maintain` runs on the pass thread, so it does
    /// not call this).
    pub fn uop_native_install(&mut self) -> NativeReport {
        let mut report = NativeReport::default();
        let cfg = self.uop_run.cfg.clone();
        if !cfg.native || !self.uop_run.active {
            return report;
        }
        let Some(mut hot) = self.uop.take() else {
            return report;
        };
        self.install_into(
            &mut hot,
            EmitCfg {
                families: cfg.families,
            },
            &mut report,
        );
        self.uop = Some(hot);
        report
    }

    /// The counters of the native tier (zero while nothing is installed).
    pub fn uop_native_stats(&self) -> NativeStats {
        self.uop
            .as_deref()
            .and_then(|h| h.native.as_deref())
            .map(NativeTable::stats)
            .unwrap_or_default()
    }

    /// Zeroes the counters of the native tier.
    pub fn uop_native_reset_stats(&mut self) {
        if let Some(t) = self.uop.as_deref().and_then(|h| h.native.as_deref()) {
            t.reset_stats();
        }
    }

    fn install_into(&mut self, hot: &mut UopHot, cfg: EmitCfg, report: &mut NativeReport) {
        let UopHot {
            blocks,
            arena,
            handlers,
            native,
            pcmaps,
            epoch,
            ..
        } = hot;
        let table = native.get_or_insert_with(|| Box::new(NativeTable::new()));
        if table.module.is_none() {
            table.module = NativeModule::new().ok();
        }
        // a block a later translation shadowed at its first pc gives its slot back and is not
        // compiled. A cached link may still lead to it (`UopHot::install` keeps the epoch and
        // `next_block` trusts a current link), so move the epoch: links resolve again through
        // the pc map and reach the replacement
        *epoch = epoch.wrapping_add(1);
        let mut reachable = vec![false; blocks.len()];
        for (k, b) in blocks.iter_mut().enumerate() {
            let at = pcmaps[usize::from(b.simd)].get(b.pc);
            reachable[k] = b.len != 0 && at == Some((k as u32, 0));
            if !reachable[k] {
                table.tombstone(std::mem::replace(&mut b.native, NONE));
            }
        }
        // Cranelift cannot free one function: drop the module and compile the live blocks again
        let defined_now = table.module.as_ref().map_or(0, NativeModule::functions);
        if defined_now.saturating_sub(table.len()) >= table.dead_limit {
            for b in blocks.iter_mut() {
                table.tombstone(std::mem::replace(&mut b.native, NONE));
            }
            table.module = NativeModule::new().ok();
        }
        let mut ids: Vec<usize> = (0..blocks.len())
            .filter(|&k| reachable[k] && blocks[k].native == NONE && !blocks[k].poisoned)
            .collect();
        report.candidates = ids.len() as u32;
        // nothing is compiled for a block that cannot get a slot
        let free = table.free_slots();
        report.table_full = ids.len().saturating_sub(free) as u32;
        Counters::add(&table.counters().table_full, u64::from(report.table_full));
        ids.truncate(free);
        let mut defined: Vec<(usize, Defined)> = Vec::new();
        for &k in &ids {
            let b = &blocks[k];
            let span = b.first as usize..(b.first + b.len) as usize;
            let uops = &arena[span];
            let fin: Vec<(u32, bool)> = uops
                .iter()
                .map(|u| {
                    if u.flags & UF_FIN == 0 {
                        return (0, false);
                    }
                    let c = decode_at(self, u.pc);
                    (c.next_pc, c.insn.kind == Kind::T12a)
                })
                .collect();
            let d = BlockDesc {
                uops,
                cum: &b.cum,
                need: b.steps,
                fin: &fin,
                handlers,
                cfg,
            };
            match table.module.as_mut().map(|m| m.define(&d)) {
                Some(Ok(def)) => defined.push((k, def)),
                other => {
                    report.refused += 1;
                    if let Some(Err(e)) = other {
                        report.first_error.get_or_insert(e);
                    }
                }
            }
        }
        let Some(module) = table.module.as_mut() else {
            report.refused = report.candidates;
            report
                .first_error
                .get_or_insert("no Cranelift module".into());
            return;
        };
        if let Err(e) = module.finalize() {
            report.refused += defined.len() as u32;
            report.first_error.get_or_insert(e);
            return;
        }
        let entries: Vec<(usize, usize, Defined)> = defined
            .into_iter()
            .map(|(k, def)| (k, module.address(&def), def))
            .collect();
        for (k, addr, def) in entries {
            let b = &blocks[k];
            let (mut inl, mut hel) = (
                vec![0u32; def.built.modes.len() + 1],
                vec![0u32; def.built.modes.len() + 1],
            );
            for (j, m) in def.built.modes.iter().enumerate() {
                inl[j + 1] = inl[j] + u32::from(*m != UopMode::Call);
                hel[j + 1] = hel[j] + def.built.helpers[j];
            }
            let (n_inline, n_call) = (
                inl[inl.len() - 1],
                def.built.modes.len() as u32 - inl[inl.len() - 1],
            );
            let info = BlockInfo {
                pc: b.pc,
                len: b.len,
                code_hash: b.code_hash,
                inline_prefix: inl.into(),
                helper_prefix: hel.into(),
                full_runs: Default::default(),
                image: def.image,
            };
            // `ids` was cut to the free slots, so this takes one
            if let Some(slot) = table.install_block(addr, info) {
                blocks[k].native = slot;
                report.installed += 1;
                report.inline_uops += n_inline;
                report.call_uops += n_call;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::support::{core_with, CODE};
    use crate::core::uop::verify::count_alloc::allocs_in;

    fn cfg(families: u32) -> UopConfig {
        UopConfig {
            native: true,
            families,
            ..UopConfig::default()
        }
    }

    #[test]
    fn install_without_the_native_flag_or_the_engine_does_nothing() {
        let mut c = core_with(&[0x0001; 4]);
        assert_eq!(c.uop_native_install(), NativeReport::default());
        c.enable_uop(UopConfig::default(), &[(CODE, CODE + 4)])
            .unwrap();
        assert_eq!(c.uop_native_install(), NativeReport::default());
        assert_eq!(c.uop_native_stats(), NativeStats::default());
    }

    #[test]
    fn every_block_of_a_nop_range_gets_a_slot_and_installing_twice_adds_none() {
        let mut c = core_with(&[0x0001; 6]);
        let (build, nat) = c.enable_uop_native(cfg(0), &[(CODE, CODE + 6)]).unwrap();
        assert!(build.blocks >= 1);
        assert_eq!(nat.candidates, build.blocks, "every block, both PEy modes");
        assert_eq!(
            (nat.installed, nat.refused, nat.table_full),
            (nat.candidates, 0, 0)
        );
        assert_eq!(nat.inline_uops, 0, "no family is on");
        assert_eq!(
            c.uop_native_install(),
            NativeReport::default(),
            "nothing left to install"
        );
    }

    #[test]
    fn a_retranslated_block_takes_the_slot_of_the_dropped_one_in_a_full_table() {
        let mut c = core_with(&[0x0001; 6]);
        c.enable_uop_native(cfg(0), &[(CODE, CODE + 6)]).unwrap();
        let table = c.uop.as_mut().unwrap().native.as_mut().unwrap();
        while table.install(1).is_some() {}
        // a valid one-parcel instruction that is not a NOP: both blocks are dropped
        c.dm_write(CODE + 2, 0xc8be).unwrap();
        assert!(c.uop_maintain() > 0);
        let nat = c.uop_native_install();
        assert!(nat.installed > 0, "{nat:?}");
        assert_eq!(nat.table_full, 0, "{nat:?}");
    }

    fn table(c: &mut Core) -> &mut NativeTable {
        c.uop.as_mut().unwrap().native.as_mut().unwrap()
    }

    #[test]
    fn a_full_table_is_counted_in_the_stats_and_nothing_is_compiled_for_it() {
        let mut c = core_with(&[0x0001; 6]);
        c.enable_uop(cfg(0), &[(CODE, CODE + 6)]).unwrap();
        c.uop.as_mut().unwrap().native = Some(Box::new(NativeTable::new()));
        while table(&mut c).install(1).is_some() {}
        let nat = c.uop_native_install();
        assert!(nat.table_full > 0);
        assert_eq!((nat.table_full, nat.installed), (nat.candidates, 0));
        assert_eq!(c.uop_native_stats().table_full, u64::from(nat.table_full));
        assert_eq!(table(&mut c).module.as_ref().unwrap().functions(), 0);
    }

    #[test]
    fn dropping_a_block_frees_its_slot_without_allocating() {
        let mut c = core_with(&[0x0001; 6]);
        c.enable_uop_native(cfg(0), &[(CODE, CODE + 6)]).unwrap();
        let hot = c.uop.as_mut().unwrap();
        let slot = hot.blocks[0].native;
        let before = hot.native.as_ref().unwrap().len();
        let (dropped, allocs) = allocs_in(|| hot.drop_block(0));
        assert!(dropped);
        assert_eq!(allocs, 0);
        assert_eq!(hot.blocks[0].native, NONE);
        let t = hot.native.as_ref().unwrap();
        assert_eq!((t.len(), t.get(slot)), (before - 1, None));
        assert!(t.info(slot).is_none());
    }

    #[test]
    fn a_shadowed_block_gives_its_slot_to_the_translation_that_replaced_it() {
        let mut c = core_with(&[0x0001; 6]);
        c.enable_uop_native(cfg(0), &[(CODE, CODE + 6)]).unwrap();
        let used = table(&mut c).len();
        let mut hot = c.uop.take().unwrap();
        let added = c.uop_translate_now(&mut hot, &cfg(0), CODE, CODE + 6);
        c.uop = Some(hot);
        assert_eq!(added, used);
        let nat = c.uop_native_install();
        assert_eq!(nat.installed as usize, used);
        assert_eq!(table(&mut c).len(), used, "the old blocks hold no slot");
    }

    #[test]
    fn dead_code_is_bounded_by_rebuilding_the_module() {
        let mut c = core_with(&[0x0001; 6]);
        c.enable_uop_native(cfg(0), &[(CODE, CODE + 6)]).unwrap();
        let live = table(&mut c).len();
        table(&mut c).dead_limit = 2 * live;
        let mut most = 0;
        for round in 0..6u32 {
            let parcel = if round % 2 == 0 { 0xc8be } else { 0x0001 };
            c.dm_write(CODE + 2, parcel).unwrap();
            assert!(c.uop_maintain() > 0);
            let nat = c.uop_native_install();
            assert_eq!(nat.refused, 0, "{nat:?}");
            let t = table(&mut c);
            most = most.max(t.module.as_ref().unwrap().functions());
        }
        // at most `dead_limit` dead functions before an install, plus what it compiles
        assert!(most < 2 * live + 2 * live, "{most} functions, {live} live");
        let mut want = core_with(&[0x0001; 6]);
        assert_eq!((want.run(4), c.run_uop(4)), (None, None));
        assert_eq!(want.pc, c.pc);
    }

    #[test]
    fn a_rebuild_leaves_no_survivor_pointing_into_the_freed_module() {
        const FAR: u32 = CODE + 0x800;
        let ranges = [(CODE, CODE + 4), (FAR, FAR + 4)];
        let mut c = core_with(&[0x0001; 4]);
        crate::core::support::load(&mut c, FAR, &[0x0001; 4]);
        c.irq.due = u64::MAX;
        c.enable_uop_native(cfg(0), &ranges).unwrap();
        table(&mut c).dead_limit = 1;
        // only the first range is retranslated: the blocks of the second one survive
        c.dm_write(CODE + 2, 0xc8be).unwrap();
        assert!(c.uop_maintain() > 0);
        assert!(c.uop_native_install().installed > 0);
        c.uop_native_reset_stats();
        c.pc = FAR;
        assert_eq!(c.run_uop(4), None);
        assert_eq!(c.pc, FAR + 4);
        assert!(c.uop_native_stats().entries > 0);
    }

    #[test]
    fn a_cached_link_to_a_shadowed_block_leads_to_its_replacement() {
        let mut c = core_with(&[0x0001; 6]);
        c.irq.due = u64::MAX;
        let ranges = [(CODE, CODE + 3), (CODE + 3, CODE + 6)];
        c.enable_uop_native(cfg(0), &ranges).unwrap();
        assert_eq!(c.run_uop(6), None);
        assert_eq!(c.uop_native_stats().entries, 2, "a chain of two blocks");
        let mut hot = c.uop.take().unwrap();
        c.uop_translate_now(&mut hot, &cfg(0), CODE + 3, CODE + 6);
        c.uop = Some(hot);
        assert!(c.uop_native_install().installed > 0);
        c.uop_native_reset_stats();
        c.pc = CODE;
        assert_eq!(c.run_uop(6), None);
        assert_eq!(c.uop_native_stats().entries, 2, "both native");
    }
}

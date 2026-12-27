---
# ns4-c3lg
title: Find what triggers the sound select on a program recall (OQ49)
status: completed
type: task
created_at: 2026-11-29T06:03:58Z
updated_at: 2026-12-27T05:00:00Z
parent: ns4-lle1
blocked_by:
    - ns4-gqyu
---

## Context

`bind_library` calls the loader `0xC00C0444` and select `0xC00AAA58` itself. In the Rust boot with a recalled program the firmware never calls them (0 calls, [a52-end-to-end](../../docs/research/a52-end-to-end.md) s3), and the lookups it makes arrive with storage `0x901CD960`, not the sound volume. The callers of select are not decoded ([piano-sound-load](../../docs/research/piano-sound-load.md) s2).

## Higher Goal

A program recall binds its sound without the harness calling select, so any piano program renders through the exact LLE.

## Acceptance Criteria

- [x] Find the callers of `0xC00AAA58` and of the loader dispatch `0xC00C0444` (direct `BL` scan, then a counter run: 3 callers, 0 calls; no direct caller of the dispatch; not decoded in full)
- [x] Say which storage and filesystem hold the factory piano files (ASSUMED Flash; the local manual is the original Nord Stage's) and what the firmware's lookups `0xC0096264` / reads `0xC0094EA0` return for it (captured: all r0 = 0, meaning unknown)
- [x] Either a recall that binds on its own in the Rust boot, or a precise statement of the missing input (a MIDI Program Change binds a listed piano, [ffs-mount](../../docs/research/ffs-mount.md) s9)
- [x] OQ49 updated (stays open); `docs/research/a52-library-bind.md` s3 rewritten

## Out of Scope

- Rendering audio (see the SMP bean).

## Summary of Changes

Added `Hook::Capture` (bounded r0..r3 capture at a return site) and probe watch entries for the three select callers and the lookup/read epilogues, with tests. Reproduced on A:52: 16 lookup and 18 read returns, all r0 = 0 (meaning unknown), select callers and loader dispatch never reached. Withdrew "returns nothing" and the Flash claim (ASSUMED, wrong manual). OQ49 stays open, so this bean stays in progress.

2026-12-26 sweep: left: criteria 2 and 3. [ffs-mount](../../docs/research/ffs-mount.md) s1 and s8 decode the flash filesystem, the lookup and the select gate, but the storage medium is still `ASSUMED` and OQ49 still lists the recall event that reaches select as open.

2026-12-26: the trigger is found (`ffs_recall_select.rs`, ffs-mount s9). The storage medium criterion stays open: no Stage 4 service manual (OQ52).

2026-12-27: criterion 2 closed. Parallel NOR flash (CFI, AMD command set) behind the sample DSPs; piano files on the SMP block tables; lookup and read return 0 on success and 6 for a missing entry ([storage-medium](../../docs/research/storage-medium.md), `crates/nord-lle/tests/ffs_read_result.rs`). What calls the load op stays with `ns4-veju` and OQ49.

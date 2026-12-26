---
# ns4-wy05
title: 'FFS: lay out and test the second SMP region (112 blocks, volume 1)'
status: completed
type: task
created_at: 2026-12-07T21:13:16Z
updated_at: 2026-12-26T12:00:00Z
---

**Context**
The second SMP block table (flash base 0x3F200000, 112 blocks) and the volume 1 manager were not exercised (ffs-mount.md follow-up 3).

**Higher Goal**
Complete library volumes for the exact LLE.

**Acceptance Criteria**
- [x] Region base and header geometry verified by test
- [x] Synthetic file mounts on volume 1

**Out of Scope**
Library list decode.

**Summary of Changes**
(fill on completion)

2026-12-26 sweep: left: both criteria; `tests/ffs_mount_smp.rs` only asserts that the 112 block region is empty.

## Summary of Changes

2026-12-26: base `0x3F200000`, 112 blocks, one and two block files and the piano list on volume 1 are tested on v1.66 and v1.68 ([ffs-mount](../../docs/research/ffs-mount.md) s10.4, `tests/ffs_mount_smp.rs`).

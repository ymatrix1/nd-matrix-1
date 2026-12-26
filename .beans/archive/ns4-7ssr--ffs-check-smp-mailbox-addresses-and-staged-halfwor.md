---
# ns4-7ssr
title: 'FFS: check SMP mailbox addresses and staged halfword order on v1.68 and a real read'
status: completed
type: task
created_at: 2026-12-07T21:13:15Z
updated_at: 2026-12-26T12:00:00Z
---

**Context**
flash_service.rs SMP addresses (0xB637B/C, 0x96000, 0x9409F) come from the v1.66 SMP image; staged halfword order is ASSUMED equal to the SY's.

**Higher Goal**
OS-version agnostic FFS (audit of PR 870).

**Acceptance Criteria**
- [x] Same listing check on the 1.68 SMP image; signatures still unique
- [x] Halfword order confirmed against a real piano read or marked ASSUMED with reason

**Out of Scope**
New models.

**Summary of Changes**
(fill on completion)

2026-12-26 sweep: left: listing check of the SMP mailbox addresses on the v1.68 SMP image ([ffs-mount](../docs/research/ffs-mount.md) still asks for it). Status set to in-progress.

## Summary of Changes

2026-12-26: the v1.68 SMP image is byte identical to v1.66, the ARM signatures are each found once, and the mount and select tests pass on both versions ([ffs-mount](../../docs/research/ffs-mount.md) s10.3). The staged halfword order stays ASSUMED (not checked against a recording).

---
# ns4-veju
title: 'FFS: give the synthetic piano a body the select accepts, find the pairs and the held note'
status: in-progress
type: task
created_at: 2026-12-07T21:23:49Z
updated_at: 2026-12-29T01:00:00Z
---

**Context**
ffs-mount.md s4: select is reached and gate A opens, but load 0xC00C0444 is not called and no (page, position) pair reaches the SMP with the synthetic body.

**Higher Goal**
Firmware-driven piano load in the LLE (OQ49).

**Acceptance Criteria**
- [x] Why the select did nothing: the slot state (validator verdict, 3 "Piano is broken") refused it, not an empty pool; load op is not the gate (s8, D313)
- [x] A synthetic file the validator accepts (`ffs_image::piano_file`); select reaches the activation `0xC00A3988`; a note sends voice start words to the SMP; event types logged ({2,3,4,5}, no event missing)
- [ ] Pairs DM(0x9240A..) and first SMP output reported (empty sample tables in the synthetic body); whole 148 MB npno does not mount (limit between 8 and 40 MB, cause open); gate behaviour after 906 ticks explained

**Out of Scope**
Default flips.

**Summary of Changes**
2026-12-16 hunt (negative, ffs-mount.md s6): eliminated name match, note/program-change triggers and 292 adjacent slot 0 call sites. Next: a data read watch on the manager list `[lib+0xA8]`.

Second pass (ffs-mount.md s7): opt-in `SysBus::watch_reads`; managers are never read after boot; select entry = list index. Next: log event types delivered at 0xC00CCFB8/0xC00CCFD8 and diff against the observer handlers.

2026-12-17 (ffs-mount.md s8, D313): the hunt for the load op was on the wrong gate. The select returned at once because the slot state was 3 (every earlier body failed the validator `0xC00B92E4`). `piano_file` gives state 0; select then tail-calls `0xC00A3988` and a MIDI note reaches the SMP with voice start words. No event delivery needed (types {2,3,4,5}). Next: pairs with real sample tables (size limit), diff against the bind path of golden-audio s17.

2026-12-26 sweep: left: the pairs and first SMP output, the 8 to 40 MB mount limit, the gate after 906 ticks ([ffs-mount](../docs/research/ffs-mount.md) s8, OQ49).

2026-12-26 (later): the 8 to 40 MB limit was our builder (`seq << 8`), and the SMP stream head is 16 bytes, not 12; a whole factory piano now mounts and a note starts a voice with no load op. A piano gets no `0x9240A..` pairs. The gate close after 906 ticks is the job of [smp-gate-job](../docs/research/smp-gate-job.md). Left: render the first SMP output, and explain why the firmware-select voice differs from the harness bind ([ffs-mount](../docs/research/ffs-mount.md) s10.5).

2026-12-26 (later): the difference is explained: without the load op the select's voice takes stroke 2 and counts pages in mono units, the bind takes stroke 513 ([ffs-mount](../docs/research/ffs-mount.md) s10.6). The gate close is the filter engaging ([smp-gate-job](../docs/research/smp-gate-job.md) s7). Still open: the first SMP audio of the firmware path (not rendered), and what runs the load op.

2026-12-26 sweep 2 (`main` @ `9cdbb32f`): **Actionable now.** Using a factory piano mounted in the FFS image, find what runs load op 0xC00C0444 or fills the stroke map and channel count (ffs-mount s10.6). Full remainder: First SMP audio and (page, position) pairs of the firmware path, and what runs the load op.

## Triage 2026-12-29

State at main `48c07c6b`: partial. First SMP audio from the firmware select path; caller of load op 0xC00C0444.

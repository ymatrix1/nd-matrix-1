---
# ns4-pk7d
title: 'Synth pluck follows the LLE: Filter Drive input in chip units'
status: in-progress
type: task
priority: normal
created_at: 2026-12-24T02:00:00Z
updated_at: 2026-12-29T02:30:00Z
parent: ns4-lle1
---

## Context
The largest measured gap: a PURE square pluck (LP24, envelope, Drive 1, Unison 1) decays 12 dB too fast natively at 200 ms and has no 2nd harmonic. Stage by stage findings in [synth-pluck-drive-units](../docs/research/synth-pluck-drive-units.md).

## Higher Goal
The native core matches the firmware (LLE as oracle), epic `ns4-lle1`.

## Acceptance Criteria
- [x] Cause found per stage against the LLE (amp envelope, filter envelope, cutoff, key tracking, drive, unison).
- [x] Port fixed behind a switch with a test (`--synth-filter-drive`, chip units).
- [x] Switch set that reaches the LLE listed.
- [ ] Hardware recording compared: not available.

## Out of Scope
Default flips; the Ladder24 output gain of PR 1417.

## Summary of Changes
`fw_voice_drive::chip_units`: the drive stage reads the chip level.

2026-12-26 sweep: left: comparison of the pluck with a hardware recording; none is recorded in [synth-pluck-drive-units](../docs/research/synth-pluck-drive-units.md). The owner may choose to drop this box or supply a clip. PR #1448 is merged.

2026-12-26 web hunt: amazona example 6 has Drive 1 lead plucks, but the Drive cannot be separated ([synth-recordings-web-hunt](../docs/research/synth-recordings-web-hunt.md) s3.2). Left: hardware comparison.

2026-12-26 sweep 2 (`main` @ `9cdbb32f`): **Blocked: hardware.** Comparison of the pluck with a hardware recording; none isolates Drive, owner may drop the box.

## Triage 2026-12-29

State at main `48c07c6b`: blocked: hardware or recording. Hardware comparison of the pluck.

2026-12-29: the chip unit of the Drive input for FM and WAVE, `ASSUMED` until now, matches the LLE Drive step by Drive step on one program each ([synth-pluck-drive-units](../docs/research/synth-pluck-drive-units.md) s7). Left: the hardware comparison.

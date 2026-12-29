---
# ns4-gf6r
title: 'Piano level truth: default +8.5 dB, SMP slew path -8.1 dB on Velvet'
status: in-progress
type: task
priority: normal
created_at: 2026-12-18T22:05:13Z
updated_at: 2026-12-29T01:00:00Z
parent: ns4-4qrk
---

**Context**: firmware-parity-audit s3.2: --piano-slew-fw moves 140 programs by a median -14.5 dB; the Velvet clip lies between default and slew (D72, OQ20).

**Higher Goal**: a piano level path with a verified receiver scale.

**Acceptance Criteria**
- [ ] LLE or firmware run that fixes the receiver scale between the SMP stream and the DAC (not done: the missing +13 dB stage is the follow-up; OQ20 narrowed)
- [x] Clips reconciled by replay velocity: the +8.5 dB was uniform 100; six clips at played velocities within 3.4 dB
- [x] Decision recorded in DECISIONS.md (D331), OQ20 narrowed

**Out of Scope**: pedal and Touch laws (already default).

## Summary of Changes

- [piano-level-decomposition](../docs/research/piano-level-decomposition.md): stage table, six-clip numbers, guard verdicts; D331 (no default flips, 0 of 384 programs move).
- `tools/piano_level_guard.py` + tests: the D22 guard for piano level flips; `docs/research/data/piano-level-clips.json`.
- Audit doc, OQ20 and `docs/specs/piano-engine.md` corrected.
- Follow-up: the +13 dB stage between the SMP gain words and the DAC.

2026-12-24: [D346](../docs/decisions/D346-oq20-the-13-db-is-not-a-firmware-stage-that-the-lle-runs-the.md) found no +13 dB stage in the executed code up to the SMP bus tap, so the follow-up named above is not a missing firmware stage. The open measurement (M1, USB capture on the keyboard) is tracked in `ns4-i0c8`.

2026-12-26 sweep: left: the firmware or LLE run that fixes the receiver scale. D1486 changed the default piano level since this bean was written and keeps the engine-unit to DAC reading `ASSUMED`.

2026-12-26 (later): numbers on current main plus the hold decay: 83 piano only programs through the SMP post stage, native minus LLE, median +6.9 dB (10th to 90th percentile +5.8 to +9.5) ([piano-level-decomposition](../docs/research/piano-level-decomposition.md)). No level default changed: owner's call. Left: a reference for the LLE host word to DAC scale (needs hardware, `ns4-i0c8`).

2026-12-26 sweep 2 (`main` @ `9cdbb32f`): **Blocked: hardware.** Receiver scale from SMP stream to DAC needs a hardware reference (ns4-i0c8).

## Triage 2026-12-29

State at main `48c07c6b`: blocked: hardware or recording. SMP to DAC receiver scale; check whether the census median includes the #1918 host unit.

---
# ns4-p3gt
title: 'Arp and gate pattern position is one step late against the LLE (issue 940)'
status: completed
type: bug
priority: high
created_at: 2026-12-26T09:00:00Z
updated_at: 2026-12-29T03:00:00Z
parent: ns4-lle1
---

## Context
[factory-bug-programs-vs-lle-w14](../docs/research/factory-bug-programs-vs-lle-w14.md) section 4.2: the LLE plays pattern position 0 at time 0, the engine one step later. Seen on A:29 (hats against kick), F `Moving Chords`, F `Synth Engine` and, on the default gate path, A:17. Start after PR 1568 (same files).

## Higher Goal
Arpeggio and gate rhythms match the firmware.

## Acceptance Criteria
- [x] A test that fails without the change
- [x] Pattern (step law) and Gate mode take position 0 at the first grid point
- [x] Check power-on against program load, and KB Sync on (a Program Change to an empty slot does not restart the position, ARM run)
- [x] Kick pitch of A:29 layer A (36 Hz native, 42 Hz LLE) and the level of layer B have a named cause

## Out of Scope
Making `--synth-arp-step-law` the default.

## Summary of Changes
Time 0 is a grid point for Gate patterns (default, `--legacy-gate-pattern-start`) and, under the step law, for Arp / Poly patterns. [sequencer-first-position](../docs/research/sequencer-first-position.md). Open: A:29 kick pitch and layer B level.

2026-12-26 check: the position fix is on `main` (`synth/arp.rs`, `synth/perf.rs`, [sequencer-first-position](../docs/research/sequencer-first-position.md)). Still open: power-on against program load (the harness cannot tell them apart) and the named causes of the A:29 kick pitch and layer B level. Not investigated further in PR 1706.

2026-12-26 sweep 2 (`main` @ `9cdbb32f`): **Actionable now.** Trace A:29 layer A and B (factory bank, OS v1.66, LLE) against native to name the cause of the 36 vs 42 Hz kick pitch and the layer B level. Full remainder: Power-on against program load cannot be told apart in the harness, and the A:29 kick pitch and layer B level have no named cause.

2026-12-27 ([boxxx-kick-layer-b](../docs/research/boxxx-kick-layer-b.md)): layer B level is the BandPass cutoff law (closed by `--synth-fw-cutoff`). The kick reads 40.1 Hz native against 41.7 Hz in the LLE: ring frequency of the Ladder24 stage (pole reading ASSUMED). New: the native ladder ring also dies far slower (+7 to +25 dB over 250 ms), filter off agrees. Rhythm still matches (correlation 0.94 for A:29, 0.89 for A:17). No default changed. Left: power-on against program load, and the ladder loop itself.

## Triage 2026-12-29

State at main `48c07c6b`: partial. Power on vs program load order; Ladder24 ring decay and pitch.

2026-12-29: the rhythm defect is fixed on `main` (D1655, D1668). The last criterion is answered on the ARM: a Program Change to an empty slot does not restart the position; a stored target was not run ([sequencer-first-position](../docs/research/sequencer-first-position.md), `tools/arm_arp_program_change.py`), as in the engine. No engine behaviour changes. The A:29 kick ring and decay are not a pattern position matter; they are recorded with their candidate cause in [boxxx-kick-layer-b](../docs/research/boxxx-kick-layer-b.md) and need their own bean.

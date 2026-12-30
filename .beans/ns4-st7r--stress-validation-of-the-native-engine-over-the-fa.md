---
# ns4-st7r
title: Stress validation of the native engine over the factory programs
status: in-progress
type: task
priority: high
created_at: 2026-12-26T23:30:00Z
updated_at: 2026-12-29T01:00:00Z
---

**Context**: no tool ran all factory programs under busy, seeded MIDI at several host rates and block sizes.

**Higher Goal**: find crashes and audible defects a player would hit.

**Acceptance Criteria**
- [x] `stress_sweep` with tests, rerunnable from the factory backup
- [x] All 384 programs at 44.1, 48 and 96 kHz; blocks 32, 64, 512 and irregular
- [x] Research note ranked by audible impact
- [ ] Draft PR per clear bug, with a regression test

**Out of Scope**: changing a default for tone reasons (D22); LLE engine.

## Summary of Changes

`stress_sweep` (`crates/nord-tools/src/stress/`), `tools/stress_report.py`, [stress-sweep](../docs/research/stress-sweep.md). No crash, NaN, block size dependence, stuck note or audio path allocation in 384 programs.

Left: the program change cuts and clicks (stress-sweep s2.1) needs a design decision before a fix, so no bug PR was opened for it.

2026-12-28 rerun on `7398e4a6` (`docs/research/flip-integration-check-2026-12-28.md` s5): 3 programs with stuck gates (bean `ns4-stv2`), program change steps still open. No bug PR: DSP sources were out of scope for this session.

## Triage 2026-12-29

State at main `48c07c6b`: open PR #1999. Stress rerun and ns4-stv2 filed; program change clicks still unfixed, 96 kHz desktop time unmeasured.
